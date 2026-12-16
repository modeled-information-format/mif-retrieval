//! `mif-retrieval eval`.

use std::collections::BTreeMap;
use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::time::Instant;

use clap::{Args, Subcommand};
use mif_retrieval_eval::{
    AllowList, Arm, ArmScores, Baseline, Bm25Arm, BuildCost, Corpus, Embedded, Embedder, EvalError,
    Generated, GoldItem, GoldLock, Latency, LockedCorpus, PluginLock, Review, ReviewRecord,
    ReviewStatus, RunReport, RunSource, SearchMode, Split, StoreIndex, apply_reviews, count,
    embed_corpus, generate, mark_stale, read_gold, read_reviews, require_checkout,
    reviews_to_jsonl, run_arm, summarize, to_jsonl, write_file,
};

#[derive(Debug, Subcommand)]
pub enum EvalCommand {
    /// Generate a corpus's gold set from its typed edges.
    Generate(GenerateArgs),
    /// Record the owner's verdicts on gold items, and show whether the set is accepted.
    Review(ReviewArgs),
    /// Run the retrieval arms over a gold set, report, and check the baseline.
    Run(RunArgs),
}

#[derive(Debug, Args)]
pub struct GenerateArgs {
    /// The corpus: a folder, or a Git checkout when a commit is pinned.
    #[arg(long, env = "MIF_RETRIEVAL_GOLD_CORPUS")]
    corpus: PathBuf,
    /// The corpus's name in the allow-list and the lock; the folder's name by default.
    #[arg(long)]
    name: Option<String>,
    /// The commit to read; the one in the lock by default. It must be the locked one.
    #[arg(long)]
    commit: Option<String>,
    /// The folder holding `allow-list.toml`, `gold.lock`, and `gold/`.
    #[arg(long, default_value = "eval")]
    eval_dir: PathBuf,
}

impl EvalCommand {
    pub fn run(self) -> Result<String, EvalError> {
        match self {
            Self::Generate(args) => args.run(),
            Self::Review(args) => args.run(),
            Self::Run(args) => args.run(),
        }
    }
}

impl GenerateArgs {
    fn run(self) -> Result<String, EvalError> {
        let name = self.name.clone().unwrap_or_else(|| {
            self.corpus
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default()
        });
        let allow_list = AllowList::load(&self.eval_dir.join("allow-list.toml"))?;
        let lock = GoldLock::load(&self.eval_dir.join("gold.lock"))?;
        let locked = lock.corpus(&name)?;
        if let Some(commit) = &self.commit
            && Some(commit) != locked.commit.as_ref()
        {
            return Err(EvalError::Config(format!(
                "commit {commit} is not the one gold.lock pins for '{name}' ({})",
                locked.commit.as_deref().unwrap_or("none")
            )));
        }
        let corpus = if let Some(commit) = &locked.commit {
            Corpus::from_git(&self.corpus, commit)?
        } else {
            Corpus::from_dir(&self.corpus)?
        };
        let mut made = generate(&name, &corpus, allow_list.rules(&name)?, locked.now)?;
        let file = review_file(&self.eval_dir, &name);
        let mut reviews = read_reviews(&file)?;
        if !reviews.is_empty() {
            mark_stale(&mut reviews, &made.items);
            apply_reviews(&mut made.items, &reviews);
            write_file(&file, reviews_to_jsonl(&reviews)?.as_bytes())?;
        }
        let out = gold_file(&self.eval_dir, &name, locked);
        write_file(&out, to_jsonl(&made.items)?.as_bytes())?;
        Ok(summary(&corpus, &made, &out))
    }
}

#[derive(Debug, Args)]
pub struct ReviewArgs {
    /// The corpus's name in the lock.
    #[arg(long)]
    name: String,
    /// Items that are good as generated, with their entity links.
    #[arg(long, num_args = 1.., value_name = "ID")]
    accept: Vec<String>,
    /// Items that are not usable; they leave the set.
    #[arg(long, num_args = 1.., value_name = "ID")]
    reject: Vec<String>,
    /// Items that are usable once corrected.
    #[arg(long, num_args = 1.., value_name = "ID")]
    fix: Vec<String>,
    /// An entity link that is wrong although its item is accepted.
    #[arg(long, num_args = 1.., value_name = "ID=MENTION")]
    reject_link: Vec<String>,
    /// A note kept with each verdict given now.
    #[arg(long)]
    note: Option<String>,
    /// The folder holding `gold.lock`, `gold/`, and `reviews/`.
    #[arg(long, default_value = "eval")]
    eval_dir: PathBuf,
}

impl ReviewArgs {
    fn run(self) -> Result<String, EvalError> {
        let lock = GoldLock::load(&self.eval_dir.join("gold.lock"))?;
        let gold = gold_file(&self.eval_dir, &self.name, lock.corpus(&self.name)?);
        let mut items = read_gold(&gold)?;
        let file = review_file(&self.eval_dir, &self.name);
        let mut records = read_reviews(&file)?;
        // A rejected item has left the set, but its verdict can still change.
        let mut known = items.clone();
        known.extend(
            records
                .iter()
                .filter(|r| !r.stale && r.verdict == Review::Reject)
                .map(|r| r.item.clone()),
        );
        let given = self.verdicts(&known)?;
        if !given.is_empty() {
            records.retain(|r| given.iter().all(|g| g.item.id != r.item.id));
            records.extend(given);
            apply_reviews(&mut items, &records);
            write_file(&file, reviews_to_jsonl(&records)?.as_bytes())?;
            write_file(&gold, to_jsonl(&items)?.as_bytes())?;
        }
        Ok(review_summary(&ReviewStatus::new(&records)))
    }

    /// The verdicts given on the command line, one for each item.
    fn verdicts(&self, items: &[GoldItem]) -> Result<Vec<ReviewRecord>, EvalError> {
        let items: BTreeMap<&str, &GoldItem> = items.iter().map(|i| (i.id.as_str(), i)).collect();
        let mut wrong = Vec::new();
        for link in &self.reject_link {
            let pair = link.split_once('=').filter(|(id, mention)| {
                let item = items
                    .get(id)
                    .filter(|_| self.accept.iter().any(|a| a == id));
                item.is_some_and(|i| i.entities.iter().any(|e| e.mention == *mention))
            });
            wrong.push(pair.ok_or_else(|| {
                EvalError::Config(format!("'{link}' names no entity link of an accepted item"))
            })?);
        }
        let given = [
            (&self.accept, Review::Accept),
            (&self.reject, Review::Reject),
            (&self.fix, Review::Fix),
        ];
        let mut records: BTreeMap<&str, ReviewRecord> = BTreeMap::new();
        for (id, verdict) in given
            .iter()
            .flat_map(|(ids, v)| ids.iter().map(|id| (id, *v)))
        {
            let item = items
                .get(id.as_str())
                .ok_or_else(|| EvalError::Config(format!("the gold set has no item '{id}'")))?;
            let mut accepted_links = item.entities.clone();
            accepted_links.retain(|e| {
                verdict == Review::Accept && !wrong.contains(&(id.as_str(), e.mention.as_str()))
            });
            let record = ReviewRecord {
                item: GoldItem {
                    review: None,
                    ..(*item).clone()
                },
                verdict,
                accepted_links,
                note: self.note.clone(),
                stale: false,
            };
            if records.insert(id, record).is_some() {
                return Err(EvalError::Config(format!("'{id}' is given twice")));
            }
        }
        Ok(records.into_values().collect())
    }
}

#[derive(Debug, Args)]
pub struct RunArgs {
    /// The corpus: a folder, or a Git checkout when a commit is pinned.
    #[arg(long, env = "MIF_RETRIEVAL_GOLD_CORPUS")]
    corpus: PathBuf,
    /// The corpus's name in the allow-list and the lock.
    #[arg(long)]
    name: String,
    /// A clone of the Obsidian plugin, which must be at the commit in
    /// `plugin.lock`.
    #[arg(long)]
    plugin_repo: Option<PathBuf>,
    /// Read the vectors from this cache file instead of running the model.
    #[arg(long, conflicts_with = "write_vectors")]
    vectors: Option<PathBuf>,
    /// Write the computed vectors to this cache file.
    #[arg(long)]
    write_vectors: Option<PathBuf>,
    /// Record this run as the baseline, citing the owner decision behind it.
    #[arg(long, value_name = "DECISION")]
    record_baseline: Option<String>,
    /// Report the scores without a baseline to hold them to.
    #[arg(long, conflicts_with = "record_baseline")]
    no_baseline: bool,
    /// Time this many questions on each arm; needs the model.
    #[arg(long, default_value_t = 0, conflicts_with = "vectors")]
    time: usize,
    /// Write the report here, as JSON and, beside it, as Markdown.
    #[arg(long)]
    report: Option<PathBuf>,
    /// The folder holding the gold sets and `baselines/`.
    #[arg(long, default_value = "eval")]
    eval_dir: PathBuf,
}

/// The arms and what each is compared with.
const PAIRS: [(&str, &str); 2] = [("hybrid", "bm25"), ("hybrid", "dense")];

impl RunArgs {
    fn run(self) -> Result<String, EvalError> {
        let lock = GoldLock::load(&self.eval_dir.join("gold.lock"))?;
        let locked = lock.corpus(&self.name)?;
        let allow_list = AllowList::load(&self.eval_dir.join("allow-list.toml"))?;
        let rules = allow_list.rules(&self.name)?;
        let corpus = match &locked.commit {
            Some(commit) => Corpus::from_git(&self.corpus, commit)?,
            None => Corpus::from_dir(&self.corpus)?,
        };
        let items = read_gold(&gold_file(&self.eval_dir, &self.name, locked))?;
        let reviews = read_reviews(&review_file(&self.eval_dir, &self.name))?;
        let plugin = match &self.plugin_repo {
            Some(repo) => {
                let pinned = PluginLock::load(&self.eval_dir.join("plugin.lock"))?;
                Some(require_checkout(repo, &pinned.commit)?)
            },
            None => None,
        };

        let start = Instant::now();
        let model = self.vectors.is_none().then(Embedder::load).transpose()?;
        let load = millis(start);
        let start = Instant::now();
        let passages = match &model {
            Some(model) => embed_corpus(&corpus, model)?,
            None => Vec::new(),
        };
        let embedding = millis(start);
        let embedded = match (&self.vectors, &model) {
            (Some(path), _) => Embedded::read(path, &corpus, &items)?,
            (None, Some(model)) => Embedded::compute(&corpus, &items, passages, model)?,
            (None, None) => return Err(EvalError::Config("no vectors and no model".to_string())),
        };
        if let Some(path) = &self.write_vectors {
            embedded.write(path)?;
        }
        let start = Instant::now();
        let scratch = Scratch::new()?;
        let index = StoreIndex::build(&scratch.0.join("index.db"), &corpus, &embedded.passages)?;
        let indexing = millis(start);
        let arms: [Box<dyn Arm + '_>; 3] = [
            Box::new(Bm25Arm::build(&embedded)?),
            Box::new(index.arm(SearchMode::Semantic)),
            Box::new(index.arm(SearchMode::Hybrid)),
        ];
        let thousands = count(corpus.docs().len().max(1)) / 1_000.0;
        let build = model.as_ref().map(|_| BuildCost {
            documents: corpus.docs().len(),
            passages: embedded.passages.len(),
            seconds_per_1000: (embedding + indexing) / 1_000.0 / thousands,
            mebibytes_per_1000: mebibytes(index.bytes()) / thousands,
        });

        let mut scores = ArmScores::new();
        for arm in &arms {
            let by_item = run_arm(arm.as_ref(), &corpus, rules, &items, &reviews, &embedded)?;
            scores.insert(arm.name().to_string(), by_item);
        }
        let source = RunSource::new(&self.name, locked.commit.clone(), &items, &embedded)?;
        let file = self
            .eval_dir
            .join("baselines")
            .join(format!("{}.json", self.name));
        let (passed, failed) = if let Some(decision) = &self.record_baseline {
            Baseline::new(source.clone(), decision, &items, &scores)?.write(&file)?;
            (Vec::new(), Vec::new())
        } else if self.no_baseline {
            (Vec::new(), Vec::new())
        } else {
            Baseline::read(&file)?.check(&source, &items, &scores)?
        };
        let (groups, comparisons) = summarize(&items, &scores, &PAIRS);
        let mut latency = Vec::new();
        if let Some(model) = model.as_ref().filter(|_| self.time > 0) {
            for arm in &arms {
                latency.push(time(arm.as_ref(), model, &items, self.time, load)?);
            }
        }
        let report = RunReport {
            source,
            plugin,
            machine: (!latency.is_empty())
                .then(|| format!("{} {}", std::env::consts::OS, std::env::consts::ARCH)),
            groups,
            comparisons,
            latency,
            build,
            passed,
            failed,
        };
        let text = report.to_markdown();
        if let Some(path) = &self.report {
            let json =
                serde_json::to_vec_pretty(&report).map_err(|e| EvalError::Config(e.to_string()))?;
            write_file(path, &json)?;
            write_file(&path.with_extension("md"), text.as_bytes())?;
        }
        if report.failed.is_empty() {
            return Ok(text);
        }
        Err(EvalError::Gate(report.failed.join("; ")))
    }
}

/// Times `arm` on `questions` questions spread over the gold set. A question's
/// time includes embedding it when the arm needs that, as a caller would wait
/// for that too.
fn time(
    arm: &dyn Arm,
    embedder: &Embedder,
    items: &[GoldItem],
    questions: usize,
    load: f64,
) -> Result<Latency, EvalError> {
    let step = (items.len() / questions).max(1);
    let once = |question: &str| -> Result<f64, EvalError> {
        let start = Instant::now();
        let vector = if arm.uses_vector() {
            embedder.embed(question)?
        } else {
            Vec::new()
        };
        arm.rank(question, &vector)?;
        Ok(millis(start))
    };
    let mut first = None;
    let mut warm = Vec::new();
    for item in items.iter().step_by(step).take(questions) {
        let discarded = once(&item.question)?;
        first.get_or_insert(discarded);
        let mut runs = (0..5)
            .map(|_| once(&item.question))
            .collect::<Result<Vec<_>, _>>()?;
        warm.push(percentile(&mut runs, 50));
    }
    Ok(Latency {
        arm: arm.name().to_string(),
        questions: warm.len(),
        warm_p50: percentile(&mut warm, 50),
        warm_p95: percentile(&mut warm, 95),
        cold: first.unwrap_or(0.0) + if arm.uses_vector() { load } else { 0.0 },
    })
}

/// The value at `percent` of the sorted `values`, by nearest rank.
fn percentile(values: &mut [f64], percent: usize) -> f64 {
    values.sort_by(f64::total_cmp);
    let rank = (values.len() * percent).div_ceil(100).max(1);
    values.get(rank - 1).copied().unwrap_or(0.0)
}

fn mebibytes(bytes: u64) -> f64 {
    count(usize::try_from(bytes / 1_024).unwrap_or(usize::MAX)) / 1_024.0
}

/// A folder of this process's own, removed when dropped.
struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Result<Self, EvalError> {
        let path = std::env::temp_dir().join(format!("mif-retrieval-eval-{}", std::process::id()));
        std::fs::create_dir(&path).map_err(|source| EvalError::Io {
            path: path.display().to_string(),
            source,
        })?;
        Ok(Self(path))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        // A leftover temporary folder is harmless, and drop cannot report it.
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn millis(start: Instant) -> f64 {
    start.elapsed().as_secs_f64() * 1_000.0
}

/// The gold file of the corpus `name`.
fn gold_file(eval_dir: &Path, name: &str, locked: &LockedCorpus) -> PathBuf {
    let file = locked.commit.as_ref().map_or_else(
        || format!("{name}.jsonl"),
        |commit| format!("{name}-{}.jsonl", commit.get(..12).unwrap_or(commit)),
    );
    eval_dir.join("gold").join(file)
}

fn review_file(eval_dir: &Path, name: &str) -> PathBuf {
    eval_dir.join("reviews").join(format!("{name}.jsonl"))
}

fn review_summary(status: &ReviewStatus) -> String {
    let mut text = String::new();
    let _ = writeln!(
        text,
        "{:<12} {:>8} {:>8} {:>8} {:>6}",
        "template", "reviewed", "accepted", "rejected", "to fix"
    );
    let rows = status.tallies.iter().map(|(t, tally)| (t.as_str(), *tally));
    for (name, tally) in rows.chain([("all", status.total())]) {
        let _ = writeln!(
            text,
            "{name:<12} {:>8} {:>8} {:>8} {:>6}",
            tally.reviewed(),
            tally.accepted,
            tally.rejected,
            tally.to_fix
        );
    }
    for id in &status.stale {
        let _ = writeln!(
            text,
            "not counted: {id} is no longer generated as it was reviewed"
        );
    }
    let open = status.open();
    if open.is_empty() {
        text.push_str("\nThe set is accepted.\n");
    }
    for reason in open {
        let _ = writeln!(text, "\nNot accepted: {reason}.");
    }
    text
}

fn summary(corpus: &Corpus, made: &Generated, out: &Path) -> String {
    let mut text = format!(
        "{} documents, {} files skipped, {} items written to {}\n\n",
        corpus.docs().len(),
        corpus.skipped.len(),
        made.items.len(),
        out.display()
    );
    let mut held = BTreeMap::new();
    for item in made.items.iter().filter(|i| i.split == Split::HeldOut) {
        *held.entry(item.template).or_insert(0_usize) += 1;
    }
    let _ = writeln!(
        text,
        "{:<12} {:>10} {:>8} {:>8} {:>6} {:>8}",
        "template", "candidates", "by BM25", "over cap", "kept", "held out"
    );
    for (template, count) in &made.counts {
        let _ = writeln!(
            text,
            "{:<12} {:>10} {:>8} {:>8} {:>6} {:>8}",
            template.as_str(),
            count.candidates,
            count.answered_by_bm25,
            count.over_cap,
            count.kept,
            held.get(template).unwrap_or(&0)
        );
    }
    text
}
