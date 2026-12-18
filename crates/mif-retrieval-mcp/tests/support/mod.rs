//! An index of the fixture corpus, and engines for it.

use std::error::Error;
use std::path::{Path, PathBuf};

use globset::GlobSet;
use mif_ontology::CalibrationConfig;
use mif_retrieval_core::{Event, Instant, Principal};
use mif_retrieval_ingest::{Extractor, Indexer, Ontologies, PersonalDataCheck, Reader, ScopeRules};
use mif_retrieval_mcp::{Engine, Settings};
use mif_retrieval_models::{Embedder, ModelError, ModelId};
use mif_retrieval_pipeline::Routing;
use mif_retrieval_store::Index;
use serde_json::{Value, json};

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
    let file = folder.join("index.db");
    build(&file, &fixtures().join("corpus"))?;
    Ok(file)
}

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures")
}

/// The documents of a small bundle whose text disagrees with itself, by path:
/// number, more frontmatter, and text. All of it is invented. The fixture
/// corpus has no line of prose that links a document, so it has no conflict.
/// Three of the documents cite the ledger and link it nowhere, one of them
/// the board's.
const CONFLICTED: [(&str, usize, &str, &str); 4] = [
    (
        "_shared/notes/store-costs.md",
        301,
        "relationships:\n  - type: \"supports\"\n    target: \"/_shared/notes/shelf-rule.md\"\n\
         citations:\n  - \"@type\": \"Citation\"\n    citationType: \"documentation\"\n    \
         citationRole: \"supports\"\n    title: \"Price list\"\n    \
         url: \"https://example.test/prices\"\n  - \"@type\": \"Citation\"\n    \
         citationType: \"documentation\"\n    citationRole: \"supports\"\n    \
         title: \"Ledger\"\n    url: \"https://example.test/ledger\"\n",
        "The cold store holds 40 jars a shelf ([[jar-count]]).\n\
         The cold store holds 55 jars a shelf, counted on 2026-03-09 ([[jar-count]]).\n\
         A shelf costs 12 pounds a season (S1), says [[jar-count]].\n\
         It feeds [[jar-count]]. It also uses [[shelf-rule]].\n\
         The board set 90 jars ([[board-count]], [[jar-count]]).\n\
         - [[shelf-rule]]: the rule. Feeds [[jar-count]].\n\
         The [[shelf-rule]] is old. It uses [[jar-count]].\n\n\
         See https://example.test/shelves for the shelves.\n\n\
         ## Sources\n\n1. S1. Price list. https://example.test/prices\n",
    ),
    (
        "_shared/notes/jar-count.md",
        302,
        "relationships:\n  - type: \"feeds\"\n    target: \"/_shared/notes/shelf-rule.md\"\n  \
         - type: \"uses\"\n    target: \"/_shared/notes/shelf-rule.md\"\n  \
         - type: \"feed\"\n    target: \"/_shared/notes/store-costs.md\"\n\
         citations:\n  - \"@type\": \"Citation\"\n    citationType: \"documentation\"\n    \
         citationRole: \"supports\"\n    title: \"Ledger\"\n    \
         url: \"https://example.test/ledger\"\n",
        "The cold store holds 40 jars a shelf.\n",
    ),
    (
        "_shared/notes/shelf-rule.md",
        303,
        "relationships:\n  - type: \"supports\"\n    target: \"/_shared/notes/jar-count.md\"\n",
        "A shelf is filled from the back.\n",
    ),
    (
        "board/notes/board-count.md",
        304,
        "citations:\n  - \"@type\": \"Citation\"\n    citationType: \"documentation\"\n    \
         citationRole: \"supports\"\n    title: \"Ledger\"\n    \
         url: \"https://example.test/ledger\"\n",
        "The board set 90 jars for the cold store.\n",
    ),
];

/// A new index of the conflicted bundle, for the test `name`.
pub fn conflicted(name: &str) -> Result<PathBuf, Box<dyn Error>> {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("mcp-{name}"));
    let _ = std::fs::remove_dir_all(&folder);
    let root = folder.join("bundle");
    for (path, n, extra, text) in CONFLICTED {
        let path = root.join(path);
        std::fs::create_dir_all(path.parent().ok_or("no folder")?)?;
        let title = path.file_stem().and_then(|name| name.to_str());
        let title = title.ok_or("no name")?.replace('-', " ");
        let text = format!(
            "---\nid: \"00000000-0000-4000-8000-{n:012}\"\ntype: semantic\n\
             created: \"2025-01-01T00:00:00Z\"\nnamespace: store/notes\ntitle: \"{title}\"\n\
             {extra}---\n\n# {title}\n\n{text}"
        );
        std::fs::write(path, text)?;
    }
    let file = folder.join("index.db");
    build(&file, &root)?;
    Ok(file)
}

/// Brings the index `file` up to date with the bundle at `root`, by the scope
/// rules of the fixture corpus.
pub fn build(file: &Path, root: &Path) -> Result<(), Box<dyn Error>> {
    let scopes = std::fs::read_to_string(fixtures().join("scopes.toml"))?;
    let embedder = Words::new();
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
    indexer.run(root, &mut Index::open(file)?)?;
    Ok(())
}

/// One who may read `scopes`.
pub fn principal(scopes: &[&str]) -> Result<Principal, Box<dyn Error>> {
    Ok(Principal {
        subject: "test".to_string(),
        scopes: scopes
            .iter()
            .map(|scope| scope.parse())
            .collect::<Result<_, _>>()?,
    })
}

/// An engine for `file`, asked by one who may read `scopes`.
pub fn engine(
    file: &Path,
    scopes: &[&str],
    log: impl Fn(&Event) + Send + Sync + 'static,
) -> Result<Engine, Box<dyn Error>> {
    Ok(Engine::new(Settings {
        file: file.to_path_buf(),
        who: principal(scopes)?,
        embedder: Box::new(Words::new()),
        reranking: Ok(None),
        routing: Routing::built_in()?,
        calibration: CalibrationConfig::default(),
        now: None,
        log: Box::new(log),
    })?)
}

/// Calls of every tool about the document `id`.
pub fn calls(id: &str, other: &str) -> Vec<(&'static str, Value)> {
    vec![
        (
            "search",
            json!({"query": "seed water soil policy", "limit": 50, "include_expired": true}),
        ),
        ("search", json!({"similar_to": id, "limit": 50})),
        (
            "get_concept",
            json!({"concept": id, "include": ["citations", "provenance", "entities"]}),
        ),
        (
            "read_concepts",
            json!({"concepts": [id, other], "about": other}),
        ),
        (
            "list_relationships",
            json!({"concept": id, "depth": 3, "limit": 100, "neighbor_counts": true, "include_expired": true}),
        ),
        (
            "list_relationships",
            json!({"concept": [id, other], "combine": "union"}),
        ),
        (
            "list_relationships",
            json!({"concept": id, "path_to": other}),
        ),
        (
            "expand_neighborhood",
            json!({"id": id, "depth": 2, "limit": 60, "include_text": true, "include_expired": true}),
        ),
        (
            "find_path",
            json!({"from": id, "to": other, "max_hops": 6, "include_expired": true}),
        ),
        (
            "list_dependents",
            json!({"concept": id, "old_lines": ["Water 12 litres a day."], "include_expired": true}),
        ),
        (
            "check_claims",
            json!({"answer": "It was 12 litres on 2025-02-01.", "cited": [id, other]}),
        ),
        // Every sentence supported: nothing is missing, and the answer must
        // still have the shape its schema gives.
        (
            "check_claims",
            json!({"answer": "It was a mild day. Nobody counted.", "cited": [id]}),
        ),
        ("list_changes", json!({"since": "2000-01-01", "limit": 200})),
        (
            "trace_impact",
            json!({"concept": id, "limit": 100, "include_expired": true}),
        ),
        ("find_gaps", json!({"limit": 100, "include_expired": true})),
        (
            "find_conflicts",
            json!({"limit": 100, "include_expired": true}),
        ),
        (
            "find_conflicts",
            json!({"ids": [id, other], "kinds": ["figure", "citation-not-linked"]}),
        ),
    ]
}
