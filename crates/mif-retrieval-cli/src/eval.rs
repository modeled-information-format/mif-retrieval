//! `mif-retrieval eval`.

use std::collections::BTreeMap;
use std::fmt::Write;
use std::path::{Path, PathBuf};

use clap::{Args, Subcommand};
use mif_retrieval_eval::{
    AllowList, Corpus, EvalError, Generated, GoldLock, Split, generate, to_jsonl,
};

#[derive(Debug, Subcommand)]
pub enum EvalCommand {
    /// Generate a corpus's gold set from its typed edges.
    Generate(GenerateArgs),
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
        let (corpus, file) = if let Some(commit) = &locked.commit {
            let short = commit.get(..12).unwrap_or(commit);
            let corpus = Corpus::from_git(&self.corpus, commit)?;
            (corpus, format!("{name}-{short}.jsonl"))
        } else {
            (Corpus::from_dir(&self.corpus)?, format!("{name}.jsonl"))
        };
        let made = generate(&name, &corpus, allow_list.rules(&name)?, locked.now)?;
        let out = self.eval_dir.join("gold").join(file);
        std::fs::write(&out, to_jsonl(&made.items)?).map_err(|source| EvalError::Io {
            path: out.display().to_string(),
            source,
        })?;
        Ok(summary(&corpus, &made, &out))
    }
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
