//! What the index keeps about a document, and about itself.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{DocId, Instant, Scope, Window};

/// A document's metadata: one row of `doc_meta`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DocMeta {
    /// The document's identifier.
    pub id: DocId,
    /// The scope a principal must hold to see the document.
    pub acl_scope: Scope,
    /// Bundle-relative path.
    pub source: String,
    /// The title.
    pub title: Option<String>,
    /// The namespace.
    pub namespace: Option<String>,
    /// The concept type: semantic, episodic, or procedural.
    pub concept_type: Option<String>,
    /// The entity type, as the ontology names it.
    pub entity_type: Option<String>,
    /// The identifier of the ontology the document conforms to.
    pub ontology_id: Option<String>,
    /// The version of the ontology definition that was loaded; as declared
    /// when none was.
    pub ontology_version: Option<String>,
    /// The summary.
    pub summary: Option<String>,
    /// When the document was created.
    pub created: Option<Instant>,
    /// When the document was last modified.
    pub modified: Option<Instant>,
    /// When what the document says starts to hold.
    pub valid_from: Option<Instant>,
    /// When what the document says stops holding.
    pub valid_until: Option<Instant>,
    /// When the document was recorded.
    pub recorded_at: Option<Instant>,
    /// How long the document holds after it was recorded, as authored.
    pub ttl: Option<String>,
    /// When `ttl` runs out.
    pub lapses_at: Option<Instant>,
    /// The decay model.
    pub decay_model: Option<String>,
    /// The half-life of the decay, as authored.
    pub half_life: Option<String>,
    /// The strength the document had when last reinforced.
    pub decay_strength: Option<f64>,
    /// When the document was last reinforced.
    pub last_reinforced: Option<Instant>,
    /// When the document was last accessed, as authored.
    pub last_accessed: Option<Instant>,
    /// How often the document was accessed, as authored.
    pub access_count: Option<i64>,
    /// The reinforcement events, as authored.
    pub reinforcement_history: Option<Value>,
    /// The trust level.
    pub trust_level: Option<String>,
    /// The confidence, from 0 to 1.
    pub confidence: Option<f64>,
    /// The kind of source.
    pub source_type: Option<String>,
    /// The release the document was last loaded from.
    pub release: Option<String>,
    /// The digest of the document's source text.
    pub content_hash: String,
    /// The number of personal-data findings; 0 also when it was not looked
    /// for, which [`IndexMeta::pii_check`] tells.
    pub pii_findings: usize,
    /// When the document was indexed.
    pub indexed_at: Instant,
}

impl DocMeta {
    /// When the document holds.
    pub fn window(&self) -> Window {
        let bound = |until| Window { from: None, until };
        Window {
            from: self.valid_from,
            until: self.valid_until,
        }
        .intersect(&bound(self.lapses_at))
    }
}

/// What an index says about how it was built (Requirement 1.7).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct IndexMeta {
    /// The embedding model.
    pub embedder: Option<String>,
    /// The revision of the embedding model.
    pub embedder_revision: Option<String>,
    /// The length of a vector.
    pub dims: Option<usize>,
    /// The reranking model.
    pub reranker: Option<String>,
    /// The revision of the reranking model.
    pub reranker_revision: Option<String>,
    /// The version of each ontology definition that was loaded, by identifier.
    pub ontologies: BTreeMap<String, String>,
    /// The commit of the corpus, when it is a Git checkout.
    pub source_commit: Option<String>,
    /// The release version, when the corpus is a release.
    pub release_version: Option<String>,
    /// The scope of an index that holds only one.
    pub scope: Option<Scope>,
    /// The `pii.check` setting.
    pub pii_check: Option<String>,
    /// When the build finished.
    pub built_at: Option<Instant>,
}

/// A section of a document as it is written: one row of `sections`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Section {
    /// The heading; none for text before the first one.
    pub heading: Option<String>,
    /// The Markdown, heading line included.
    pub text: String,
    /// The first line in the document's file, from 1.
    pub start_line: usize,
    /// The last line.
    pub end_line: usize,
}

/// A unit of text to search: one row of `passages`, without its vector.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Passage {
    /// The position of its section in the document; none for the summary.
    pub section: Option<usize>,
    /// The heading of its section.
    pub heading: Option<String>,
    /// What the document and section are about.
    pub header: String,
    /// The passage's own text.
    pub body: String,
}

impl Passage {
    /// The text that is embedded and reranked: the header, then the body.
    pub fn text(&self) -> String {
        if self.header.is_empty() {
            return self.body.clone();
        }
        format!("{}\n{}", self.header, self.body)
    }
}
