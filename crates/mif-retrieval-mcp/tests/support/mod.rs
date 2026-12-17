//! An index of the fixture corpus, and engines for it.

use std::error::Error;
use std::path::{Path, PathBuf};

use globset::GlobSet;
use mif_ontology::CalibrationConfig;
use mif_retrieval_core::{Event, Instant, Principal};
use mif_retrieval_ingest::{Extractor, Indexer, Ontologies, PersonalDataCheck, Reader, ScopeRules};
use mif_retrieval_mcp::{Engine, Settings};
use mif_retrieval_models::{Embedder, ModelError, ModelId};
use mif_retrieval_store::Index;

/// Every scope of the corpus.
pub const SCOPES: [&str; 3] = ["local/_shared", "local/board", "local/_local"];

/// Adds up the words of a text, each as one of 64 directions.
pub struct Words(ModelId);

impl Words {
    pub fn new() -> Self {
        Self(ModelId {
            repository: "test/words".to_string(),
            revision: "1".to_string(),
        })
    }
}

impl Embedder for Words {
    fn id(&self) -> &ModelId {
        &self.0
    }
    fn dims(&self) -> usize {
        64
    }
    fn count_tokens(&self, text: &str) -> usize {
        text.split_whitespace().count()
    }
    fn embed_passages(&self, texts: &[&str]) -> Result<Vec<Vec<f32>>, ModelError> {
        texts.iter().map(|text| self.embed_query(text)).collect()
    }
    fn embed_query(&self, text: &str) -> Result<Vec<f32>, ModelError> {
        let mut vector = vec![0.01; 64];
        for word in text.to_lowercase().split(|c: char| !c.is_alphanumeric()) {
            let sum = word
                .bytes()
                .fold(7_usize, |sum, b| (sum * 31 + usize::from(b)) % 8191);
            vector[sum % 64] += 1.0;
        }
        Ok(vector)
    }
}

/// A new index of the fixture corpus, for the test `name`.
pub fn index(name: &str) -> Result<PathBuf, Box<dyn Error>> {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("mcp-{name}"));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder)?;
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    let scopes = std::fs::read_to_string(fixtures.join("scopes.toml"))?;
    let embedder = Words::new();
    let file = folder.join("index.db");
    let indexer = Indexer {
        reader: Reader {
            personal_data: PersonalDataCheck::Off,
        },
        extractor: Extractor {
            scopes: ScopeRules::parse(&scopes, "test")?,
            ontologies: Ontologies::default(),
            release: None,
            indexed_at: Instant::now(),
        },
        embedder: &embedder,
        ignore: GlobSet::empty(),
        calibration: CalibrationConfig::default(),
    };
    let mut index = Index::open(&file)?;
    indexer.run(&fixtures.join("corpus"), &mut index)?;
    Ok(file)
}

/// An engine for `file`, asked by one who may read `scopes`.
pub fn engine(
    file: &Path,
    scopes: &[&str],
    log: impl Fn(&Event) + Send + Sync + 'static,
) -> Result<Engine, Box<dyn Error>> {
    Ok(Engine::new(Settings {
        file: file.to_path_buf(),
        who: Principal {
            subject: "test".to_string(),
            scopes: scopes
                .iter()
                .map(|scope| scope.parse())
                .collect::<Result<_, _>>()?,
        },
        embedder: Box::new(Words::new()),
        reranking: Ok(None),
        log: Box::new(log),
    })?)
}
