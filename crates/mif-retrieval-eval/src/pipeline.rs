//! Arm 4: the search of this repository, on the index of this repository.

use std::path::Path;

use globset::GlobSet;
use mif_ontology::CalibrationConfig;
use mif_retrieval_core::Instant;
use mif_retrieval_ingest::{Extractor, Indexer, Ontologies, PersonalDataCheck, Reader, ScopeRules};
use mif_retrieval_models::Embedder;
use mif_retrieval_pipeline::{Query, Reranked, Reranking, Searcher};
use mif_retrieval_store::Index;

use crate::arms::{Arm, Asked, Found, Ranking};
use crate::config::CorpusRules;
use crate::{Corpus, EvalError, write_file};

/// The index that arm 4 searches.
pub struct PipelineIndex {
    index: Index,
    now: Instant,
    bytes: u64,
    passages: usize,
    documents: usize,
}

impl PipelineIndex {
    /// Writes the files of `corpus` to `folder` and indexes them into a new
    /// index at `path`. The documents get the scopes that `rules` gives them,
    /// and questions are asked at `now`.
    pub fn build(
        path: &Path,
        folder: &Path,
        corpus: &Corpus,
        rules: &CorpusRules,
        embedder: &dyn Embedder,
        now: Instant,
    ) -> Result<Self, EvalError> {
        for (name, text) in &corpus.files {
            write_file(&folder.join(name), text.as_bytes())?;
        }
        let indexer = Indexer {
            reader: Reader {
                personal_data: PersonalDataCheck::Off,
            },
            extractor: Extractor {
                scopes: ScopeRules::parse(&rules.scopes_toml(), "the allow-list's scopes")?,
                ontologies: Ontologies::default(),
                release: None,
                indexed_at: now,
            },
            embedder,
            ignore: GlobSet::empty(),
            calibration: CalibrationConfig::default(),
        };
        let mut index = Index::open(path)?;
        let build = indexer.run(folder, &mut index)?;
        // Closing folds the write-ahead log into the file, so its size is whole.
        drop(index);
        let opened = Self::open(path, now)?;
        // All of them, since the index was new.
        Ok(Self {
            passages: build.embedded,
            documents: build.documents,
            ..opened
        })
    }

    /// Opens the index at `path`.
    pub fn open(path: &Path, now: Instant) -> Result<Self, EvalError> {
        let file = std::fs::metadata(path).map_err(|source| EvalError::Io {
            path: path.display().to_string(),
            source,
        })?;
        Ok(Self {
            index: Index::open_read_only(path)?,
            now,
            bytes: file.len(),
            passages: 0,
            documents: 0,
        })
    }

    /// How many documents were indexed, which leaves out those that are not
    /// valid; 0 for an index that was only opened.
    pub const fn documents(&self) -> usize {
        self.documents
    }

    /// How many passages were indexed; 0 for an index that was only opened.
    pub const fn passages(&self) -> usize {
        self.passages
    }

    /// The index file's size.
    pub const fn bytes(&self) -> u64 {
        self.bytes
    }

    /// Arm 4: the search as it is by default, or with its best documents
    /// reranked.
    pub fn arm<'a>(
        &'a self,
        embedder: &'a dyn Embedder,
        reranking: Option<&'a Reranking>,
    ) -> Result<PipelineArm<'a>, EvalError> {
        Ok(PipelineArm {
            index: self,
            embedder,
            searcher: Searcher::new(&self.index, embedder)?.with_reranking(reranking),
            name: if reranking.is_some() {
                "reranked"
            } else {
                "pipeline"
            },
        })
    }
}

/// Arm 4.
pub struct PipelineArm<'a> {
    index: &'a PipelineIndex,
    embedder: &'a dyn Embedder,
    searcher: Searcher<'a>,
    name: &'static str,
}

impl Arm for PipelineArm<'_> {
    fn name(&self) -> &'static str {
        self.name
    }

    fn rank(&self, asked: &Asked<'_>) -> Result<Ranking, EvalError> {
        let query = Query {
            text: asked.question.to_string(),
            ..Query::default()
        };
        let who = asked.principal;
        let result = self
            .searcher
            .search_with(&query, asked.vector, who, self.index.now)?;
        // Falling back would score the search without a reranker in its name.
        if let Reranked::Failed(reason) = result.reranked {
            return Err(EvalError::Config(format!("reranking failed: {reason}")));
        }
        let mut found = Vec::with_capacity(result.documents.len());
        for candidate in result.documents {
            let passage = self.index.index.passage(candidate.passage, who)?;
            let passage = passage.ok_or_else(|| {
                EvalError::InvalidCorpus(format!("{} has no passage", candidate.doc))
            })?;
            let text = passage.text();
            found.push(Found {
                doc: candidate.doc,
                tokens: self.embedder.count_tokens(&text),
                heading: passage.heading,
                text,
            });
        }
        Ok(Ranking {
            found,
            stages: result.stages,
            ..Ranking::default()
        })
    }
}
