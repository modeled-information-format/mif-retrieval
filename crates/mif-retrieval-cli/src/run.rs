//! `mif-retrieval eval run`.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

use clap::Args;
use mif_retrieval_eval::{
    AllowList, Arm, ArmScores, Baseline, Bm25Arm, BuildCost, Corpus, Embedded, EvalError, GoldItem,
    GoldLock, Latency, PluginLock, RerankArm, Reranking, RunReport, RunSource, SearchMode,
    StoreIndex, count, embed_corpus, read_gold, read_reviews, require_checkout, run_arm, summarize,
    write_file,
};

use mif_retrieval_models::{Embedder, ModelError, Models, Reranker};

use crate::eval::{gold_file, review_file};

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
    /// Read the vectors from this cache file if it is current; otherwise
    /// compute them and write it.
    #[arg(long, conflicts_with_all = ["vectors", "write_vectors", "time"])]
    reuse_vectors: Option<PathBuf>,
    /// Record this run as the baseline, citing the owner decision behind it.
    #[arg(long, value_name = "DECISION")]
    record_baseline: Option<String>,
    /// Report the scores without a baseline to hold them to.
    #[arg(long, conflicts_with = "record_baseline")]
    no_baseline: bool,
    /// Time this many questions on each arm; needs the model.
    #[arg(long, default_value_t = 0, conflicts_with = "vectors")]
    time: usize,
    /// The embedding model, by its name in `models.toml`.
    #[arg(long, default_value = BASELINE_EMBEDDER)]
    embedder: String,
    /// The reranking model, by its name in `models.toml`.
    #[arg(long, requires = "rerank", default_value = "ms-marco-MiniLM-L-6-v2")]
    reranker: String,
    /// Add an arm that reranks this many documents of the hybrid arm.
    #[arg(long, value_name = "CANDIDATES", conflicts_with = "time")]
    rerank: Option<usize>,
    /// Write the report here, as JSON and, beside it, as Markdown.
    #[arg(long)]
    report: Option<PathBuf>,
    /// The folder holding the gold sets and `baselines/`.
    #[arg(long, default_value = "eval")]
    eval_dir: PathBuf,
}

/// The model the phase 0 baselines were made with.
const BASELINE_EMBEDDER: &str = "all-MiniLM-L6-v2";

/// The arms and what each is compared with.
const PAIRS: [(&str, &str); 3] = [
    ("hybrid", "bm25"),
    ("hybrid", "dense"),
    ("reranked", "hybrid"),
];

/// The built-in models with `name` as the embedder.
fn models(name: &str) -> Result<Models, ModelError> {
    Models::built_in()?.with_embedder(name)
}

/// The vectors, the model when it was loaded, and the milliseconds that
/// embedding the corpus took.
type Vectors = (Embedded, Option<Box<dyn Embedder>>, f64);

impl RunArgs {
    pub fn run(self) -> Result<String, EvalError> {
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

        let (embedded, model, embedding) = self.embed(&corpus, &items)?;
        let scratch = Scratch::new()?;
        let start = Instant::now();
        let index = StoreIndex::build(&scratch.0.join(STORE), &corpus, &embedded.passages)?;
        let indexing = millis(start);
        let reranker = self.load_reranker()?;
        let mut arms: Vec<Box<dyn Arm + '_>> = vec![
            Box::new(Bm25Arm::build(&scratch.0.join(BM25), &embedded)?),
            Box::new(index.arm(SearchMode::Semantic)),
            Box::new(index.arm(SearchMode::Hybrid)),
        ];
        if let (Some(candidates), Some(reranker)) = (self.rerank, &reranker) {
            let hybrid = index.arm(SearchMode::Hybrid);
            arms.push(Box::new(RerankArm::new(
                hybrid,
                reranker.as_ref(),
                candidates,
                &embedded.passages,
            )));
        }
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
        let mut source = RunSource::new(
            &self.name,
            locked.commit.clone(),
            &corpus,
            &items,
            &reviews,
            &embedded,
        )?;
        source.reranking = self
            .rerank
            .zip(reranker.as_ref())
            .map(|(candidates, model)| Reranking {
                model: model.id().to_string(),
                candidates,
            });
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
                latency.push(self.time(arm.as_ref(), model.as_ref(), &items, &scratch.0)?);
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
        self.finish(&report)
    }

    /// Writes the report, and fails when a gate did.
    fn finish(&self, report: &RunReport) -> Result<String, EvalError> {
        let text = report.to_markdown();
        if let Some(path) = &self.report {
            let json =
                serde_json::to_vec_pretty(report).map_err(|e| EvalError::Config(e.to_string()))?;
            write_file(path, &json)?;
            write_file(&path.with_extension("md"), text.as_bytes())?;
        }
        if report.failed.is_empty() {
            return Ok(text);
        }
        Err(EvalError::Gate(report.failed.join("; ")))
    }

    /// The reranker, when an arm uses one.
    fn load_reranker(&self) -> Result<Option<Box<dyn Reranker>>, ModelError> {
        if self.rerank.is_none() {
            return Ok(None);
        }
        let models = Models::built_in()?.with_reranker(&self.reranker)?;
        models.load_reranker().map(Some)
    }

    /// The vectors, read from a cache or computed.
    fn embed(&self, corpus: &Corpus, items: &[GoldItem]) -> Result<Vectors, EvalError> {
        let models = models(&self.embedder)?;
        let id = models.selected_embedder()?.id();
        let cached = match (&self.vectors, &self.reuse_vectors) {
            (Some(path), _) => Some(Embedded::read(path, corpus, items, id)?),
            (None, Some(path)) => Embedded::read(path, corpus, items, id).ok(),
            (None, None) => None,
        };
        let model = cached
            .is_none()
            .then(|| models.load_embedder())
            .transpose()?;
        let start = Instant::now();
        let passages = match &model {
            Some(model) => embed_corpus(corpus, model.as_ref())?,
            None => Vec::new(),
        };
        let embedding = millis(start);
        let embedded = match (cached, &model) {
            (Some(embedded), _) => embedded,
            (None, Some(model)) => Embedded::compute(corpus, items, passages, model.as_ref())?,
            (None, None) => return Err(EvalError::Config("no vectors and no model".to_string())),
        };
        let write = self.write_vectors.as_ref().or(self.reuse_vectors.as_ref());
        if let Some(path) = write.filter(|_| model.is_some()) {
            embedded.write(path)?;
        }
        Ok((embedded, model, embedding))
    }

    /// Times `arm` on `self.time` questions spread over the gold set. A question's
    /// time includes embedding it when the arm needs that, as a caller would wait
    /// for that too.
    fn time(
        &self,
        arm: &dyn Arm,
        embedder: &dyn Embedder,
        items: &[GoldItem],
        indexes: &Path,
    ) -> Result<Latency, EvalError> {
        let step = (items.len() / self.time).max(1);
        let once = |question: &str| -> Result<f64, EvalError> {
            let start = Instant::now();
            let vector = if arm.uses_vector() {
                embedder.embed_query(question)?
            } else {
                Vec::new()
            };
            arm.rank(question, &vector)?;
            Ok(millis(start))
        };
        let (mut warm, mut cold) = (Vec::new(), Vec::new());
        for item in items.iter().step_by(step).take(self.time) {
            cold.push(cold_start(
                arm.name(),
                &self.embedder,
                &item.question,
                indexes,
            )?);
            once(&item.question)?;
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
            cold_p50: percentile(&mut cold, 50),
            cold_p95: percentile(&mut cold, 95),
        })
    }
}

/// Times a new process that answers `question` with `arm` from the files in
/// `indexes`. The system's file cache is warm, so this is the cost of starting
/// the program, not of reading a cold disk.
fn cold_start(arm: &str, embedder: &str, question: &str, indexes: &Path) -> Result<f64, EvalError> {
    let failed = |source| EvalError::Io {
        path: "the process that times a cold start".to_string(),
        source,
    };
    let program = std::env::current_exe().map_err(failed)?;
    let start = Instant::now();
    let output = Command::new(program)
        .args(["eval", "cold", "--arm", arm, "--embedder", embedder])
        .args(["--question", question])
        .arg("--indexes")
        .arg(indexes)
        .output()
        .map_err(failed)?;
    let elapsed = millis(start);
    if output.status.success() {
        return Ok(elapsed);
    }
    let text = String::from_utf8_lossy(&output.stderr);
    Err(EvalError::Config(format!("timing a cold start: {text}")))
}

/// The index files in the scratch folder.
const STORE: &str = "index.db";
const BM25: &str = "bm25.db";

#[derive(Debug, Args)]
pub struct ColdArgs {
    /// The arm.
    #[arg(long)]
    arm: String,
    /// The embedding model.
    #[arg(long)]
    embedder: String,
    /// The question.
    #[arg(long)]
    question: String,
    /// The folder of index files a run wrote.
    #[arg(long)]
    indexes: PathBuf,
}

impl ColdArgs {
    pub fn run(self) -> Result<String, EvalError> {
        let mode = match self.arm.as_str() {
            "bm25" => {
                Bm25Arm::open(&self.indexes.join(BM25))?.rank(&self.question, &[])?;
                return Ok(String::new());
            },
            "dense" => SearchMode::Semantic,
            "hybrid" => SearchMode::Hybrid,
            other => return Err(EvalError::Config(format!("no arm '{other}'"))),
        };
        let vector = models(&self.embedder)?
            .load_embedder()?
            .embed_query(&self.question)?;
        let index = StoreIndex::open(&self.indexes.join(STORE))?;
        index.arm(mode).rank(&self.question, &vector)?;
        Ok(String::new())
    }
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
