//! `mif-retrieval search`.

use std::fmt::Write;
use std::path::PathBuf;

use clap::Args;
use mif_retrieval_core::{Instant, Principal, Scope};
use mif_retrieval_pipeline::{DEPTH, Found, Query, Reranked, Reranking, Searcher};
use mif_retrieval_store::Index;
use serde::Serialize;

use crate::settings::{CommandError, Config, Folders, RerankCandidates, bundle};

#[derive(Debug, Args)]
pub struct SearchArgs {
    /// The folder of the bundle.
    root: PathBuf,
    /// The question.
    question: String,
    /// The index file [default: the one that `index` writes].
    #[arg(long, value_name = "FILE")]
    index: Option<PathBuf>,
    /// The configuration file [default:
    /// $XDG_CONFIG_HOME/mif-retrieval/config.toml, if there is one].
    #[arg(long, value_name = "FILE")]
    config: Option<PathBuf>,
    /// The search models [default: the built-in ones].
    #[arg(long, value_name = "FILE")]
    models: Option<PathBuf>,
    /// Search as one who may read this scope, such as local/_shared. May be
    /// repeated [default: the configuration file's `principal.scopes`, or else
    /// local/_local and local/_shared].
    #[arg(long, value_name = "SCOPE")]
    scope: Vec<Scope>,
    /// Search what held at this date or time [default: the first date in the
    /// question, or else now].
    #[arg(long, value_name = "DATE")]
    as_of: Option<Instant>,
    /// Find documents that do not hold at that time too.
    #[arg(long)]
    include_expired: bool,
    /// Search this namespace and those below it. May be repeated.
    #[arg(long, value_name = "NAMESPACE")]
    namespace: Vec<String>,
    /// Search this entity type. May be repeated.
    #[arg(long, value_name = "TYPE")]
    entity_type: Vec<String>,
    /// Search this concept type. May be repeated.
    #[arg(long, value_name = "TYPE")]
    concept_type: Vec<String>,
    /// Rerank this many of the best documents: 0, 10 or 20 [default: the
    /// configuration file's `rerank_candidates`, or else 0].
    #[arg(long, value_name = "COUNT")]
    rerank_candidates: Option<RerankCandidates>,
    /// The reranker, by its name in the search models [default: the
    /// configuration file's `reranker`, or else the one those select].
    #[arg(long, value_name = "NAME")]
    reranker: Option<String>,
    /// The most documents to show, up to 50.
    #[arg(long, default_value_t = 10)]
    limit: usize,
    /// Write the result as JSON.
    #[arg(long)]
    json: bool,
}

/// What the search found.
#[derive(Debug, Serialize)]
struct Answer {
    /// The instant it is for.
    as_of: Instant,
    /// Whether the best are in the order of a reranker.
    reranked: bool,
    /// Why they are not, when they should be.
    #[serde(skip_serializing_if = "Option::is_none")]
    rerank_problem: Option<String>,
    documents: Vec<Document>,
}

/// A document, with its best passage.
#[derive(Debug, Serialize)]
struct Document {
    id: String,
    path: String,
    title: Option<String>,
    score: f64,
    heading: Option<String>,
    text: String,
}

impl SearchArgs {
    pub fn run(self) -> Result<String, CommandError> {
        if !(1..=DEPTH).contains(&self.limit) {
            return Err(CommandError::Settings(format!(
                "--limit must be from 1 to {DEPTH}"
            )));
        }
        let folders = Folders::of_environment()?;
        let config = Config::load(self.config.as_deref(), &folders)?;
        let root = bundle(&self.root)?;
        let file = config.index_file(self.index, &folders, &root);
        if !file.is_file() {
            return Err(CommandError::Settings(format!(
                "there is no index '{}'; make it with `mif-retrieval index`",
                file.display()
            )));
        }
        let who = config.principal.with(self.scope);
        let query = Query {
            text: self.question,
            as_of: self.as_of,
            include_expired: self.include_expired,
            namespaces: self.namespace,
            entity_types: self.entity_type,
            concept_types: self.concept_type,
        };
        let mut models = config.search_models(self.models.as_ref())?;
        let candidates = self.rerank_candidates.unwrap_or(config.rerank_candidates).0;
        if let Some(name) = self.reranker.or(config.reranker).filter(|_| candidates > 0) {
            models = models.with_reranker(&name)?;
        }
        let embedder = models.load_embedder()?;
        let index = Index::open_read_only(&file)?;
        let (reranking, problem) = match candidates {
            0 => (None, None),
            _ => match models.load_reranker() {
                Ok(reranker) => (Some(Reranking::new(reranker, candidates)), None),
                // The answer is worth more than its order.
                Err(error) => (None, Some(error.to_string())),
            },
        };
        let searcher = Searcher::new(&index, embedder.as_ref())?.with_reranking(reranking.as_ref());
        let mut found = searcher.search(&query, &who, Instant::now())?;
        if let Some(problem) = problem {
            found.reranked = Reranked::Failed(problem);
        }
        let answer = answer(&index, found, &who, self.limit)?;
        if self.json {
            let text = serde_json::to_string_pretty(&answer);
            return text
                .map(|text| text + "\n")
                .map_err(|e| CommandError::Settings(e.to_string()));
        }
        Ok(describe(&answer))
    }
}

fn answer(
    index: &Index,
    found: Found,
    who: &Principal,
    limit: usize,
) -> Result<Answer, CommandError> {
    let mut documents = Vec::new();
    for candidate in found.documents.into_iter().take(limit) {
        // One that the index has lost since the search is left out.
        let meta = index.doc(&candidate.doc, who)?;
        let passage = index.passage(candidate.passage, who)?;
        let (Some(meta), Some(passage)) = (meta, passage) else {
            continue;
        };
        documents.push(Document {
            id: meta.id.to_string(),
            path: meta.source,
            title: meta.title,
            score: candidate.score,
            heading: passage.heading,
            text: passage.body,
        });
    }
    Ok(Answer {
        as_of: found.as_of,
        reranked: found.reranked == Reranked::Yes,
        rerank_problem: match found.reranked {
            Reranked::Failed(problem) => Some(problem),
            Reranked::Yes | Reranked::Off => None,
        },
        documents,
    })
}

/// The answer, for a person.
fn describe(answer: &Answer) -> String {
    let mut out = format!(
        "{} documents as of {}\n",
        answer.documents.len(),
        answer.as_of
    );
    if let Some(problem) = &answer.rerank_problem {
        let _ = writeln!(out, "Not reranked: {problem}");
    }
    for (place, document) in (1..).zip(&answer.documents) {
        let title = document.title.as_deref().unwrap_or(&document.id);
        let _ = write!(out, "{place:>3}. {title}\n     {}", document.path);
        if let Some(heading) = &document.heading {
            let _ = write!(out, ", {heading}");
        }
        out.push('\n');
    }
    out
}
