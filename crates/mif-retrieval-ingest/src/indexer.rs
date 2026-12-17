//! Bringing an index up to date with a bundle (Requirement 2).
//!
//! Every run works out all that the index should hold, compares it document by
//! document with what it holds, and writes where they differ, in one
//! transaction. So it does not matter why they differ: an edit, a move, a
//! removal, another scope rule, or a new title of a related document.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs::FileType;
use std::path::Path;

use globset::GlobSet;
use mif_ontology::{CalibrationConfig, OntologyDefinition};
use mif_retrieval_core::{
    DocId, DocMeta, Edge, EdgeOrigin, IndexMeta, Instant, Merge, MergeStatus, Passage, Scope,
    Target, TypeText, resolve_edges, resolve_target, without_repeats,
};
use mif_retrieval_models::Embedder;
use mif_retrieval_store::{DocRows, Index, Writer};
use serde::Serialize;

use crate::merges::{Similar, called, compare, proposals};
use crate::names::{names, types};
use crate::ontologies::definitions;
use crate::passages::with_headers;
use crate::{
    BuildReport, Context, EdgeTypes, Extractor, IngestError, PersonalDataCheck, Reader, Reading,
    content_hash, related, sections, source_commit, split,
};

/// How many passages are embedded at once, over as many documents as it takes.
const EMBED_AT_ONCE: usize = 256;

/// Indexes a bundle.
pub struct Indexer<'a> {
    /// Reads the documents.
    pub reader: Reader,
    /// Gives them their scope and metadata.
    pub extractor: Extractor,
    /// Embeds their passages.
    pub embedder: &'a dyn Embedder,
    /// Bundle paths to leave out.
    pub ignore: GlobSet,
    /// How alike two entities must be to propose that they are one.
    pub calibration: CalibrationConfig,
}

/// What a run did.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Build {
    /// Documents in the index now.
    pub documents: usize,
    /// Documents that were not in it before.
    pub added: usize,
    /// Documents that were, and of which something was written.
    pub updated: usize,
    /// Documents of which nothing was written.
    pub unchanged: usize,
    /// Documents that are no longer in it.
    pub removed: usize,
    /// When the index was built, which is its version.
    pub built_at: Option<Instant>,
    /// Passages that went through the embedding model.
    pub embedded: usize,
    /// Edges that lead to no document.
    pub dangling: Vec<Dangling>,
    /// Entities that may be one, for a maintainer to decide.
    pub merges: Vec<Merge>,
    /// Entities that are alike, but not enough to propose it.
    pub similar: Vec<Similar>,
    /// The names of those entities, by URN.
    pub names: BTreeMap<String, String>,
    /// What there is to know about the documents that were read.
    #[serde(flatten)]
    pub report: BuildReport,
}

/// An edge whose target is not in the index.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Dangling {
    /// Bundle-relative path of the document that has the edge.
    pub path: String,
    /// The type of the edge.
    #[serde(rename = "type")]
    pub edge_type: String,
    /// The target as written.
    pub target: String,
}

/// A document that is to be in the index, before its edges are resolved.
struct Draft {
    meta: DocMeta,
    from: From,
}

enum From {
    /// Its file, as it was just read.
    File(Box<Reading>),
    /// What the index holds, because the file is not valid now.
    Index(Box<DocRows>),
}

/// The documents that are to be in the index, by what names them.
struct Known {
    ids: BTreeMap<DocId, (Scope, Option<String>)>,
    paths: BTreeMap<String, DocId>,
}

impl Known {
    fn of(drafts: &[Draft]) -> Self {
        let metas = || drafts.iter().map(|draft| &draft.meta);
        Self {
            ids: metas()
                .map(|m| (m.id.clone(), (m.acl_scope.clone(), m.title.clone())))
                .collect(),
            paths: metas().map(|m| (m.source.clone(), m.id.clone())).collect(),
        }
    }

    fn find(&self, target: &Target) -> Option<DocId> {
        match target {
            Target::Path(path) => self.paths.get(path).cloned(),
            Target::ConceptUrn(urn) => {
                let id = urn.parse().ok()?;
                self.ids.contains_key(&id).then_some(id)
            },
            Target::OtherUrn(_) | Target::External(_) | Target::Empty => None,
        }
    }
}

impl Indexer<'_> {
    /// Brings `index` up to date with the bundle at `root`.
    ///
    /// When this fails, the index is as it was.
    pub fn run(&self, root: &Path, index: &mut Index) -> Result<Build, IngestError> {
        let mut build = Build::default();
        let paths = self.walk(root, &mut build.report)?;
        if paths.is_empty() {
            return Err(IngestError::NoDocuments {
                root: root.display().to_string(),
            });
        }
        let writer = index.writer()?;
        let before = writer.index_meta()?;
        let recorded = writer.documents()?;
        let drafts = self.drafts(root, &paths, &writer, &recorded, &mut build.report)?;
        let known = Known::of(&drafts);
        let ontologies = definitions(root)?;
        let types = EdgeTypes::of_bundle(root, &ontologies)?;

        let mut update = Update {
            writer: &writer,
            embedder: self.embedder,
            comparable: self.made_with_this_model(&before),
            moved: BTreeMap::new(),
            pending: Vec::new(),
            missing: 0,
        };
        // First, since it unties edges that the documents after it tie again.
        for (path, id) in &recorded {
            if known.paths.get(path) == Some(id) {
                continue;
            }
            if known.ids.contains_key(id) {
                let rows = writer.rows(id)?.map(|rows| (id.clone(), rows));
                update.moved.extend(rows);
            } else {
                build.removed += 1;
            }
            writer.remove_doc(id)?;
        }
        for draft in drafts {
            let rows = self.finish(draft, &known, &types);
            let to_document = |edge: &&Edge| edge.origin != EdgeOrigin::EntityReference;
            let edges = rows.edges.iter().filter(to_document);
            let dangling = edges.filter(|edge| edge.dst.is_none());
            build.dangling.extend(dangling.map(|edge| Dangling {
                path: rows.meta.source.clone(),
                edge_type: edge.edge_type.clone(),
                target: edge.dst_raw.clone(),
            }));
            update.put(rows, &mut build)?;
        }
        update.flush()?;
        update.entity_types(&ontologies)?;
        self.merges(&writer, &mut build)?;
        build.documents = known.ids.len();
        let meta = self.index_meta(root, before, &known, &types);
        build.built_at = meta.built_at;
        writer.put_index_meta(&meta)?;
        writer.commit()?;
        Ok(build)
    }

    /// Compares the entities, and proposes which two may be one.
    fn merges(&self, writer: &Writer<'_>, build: &mut Build) -> Result<(), IngestError> {
        let entities = writer.entities()?;
        let found = compare(
            &entities,
            &writer.aliases()?,
            &writer.references()?,
            &self.calibration,
        );
        let recorded = writer.merges()?;
        let merges = proposals(&found.proposals, recorded, self.extractor.indexed_at);
        writer.put_merges(&merges)?;
        build.similar = found.similar;
        build.merges = merges;
        let proposed = |merge: &Merge| merge.status == MergeStatus::Proposed;
        build.merges.retain(proposed);
        build.names = called(&entities);
        let merges = build.merges.iter().flat_map(|m| [&m.kept, &m.merged]);
        let similar = build.similar.iter().flat_map(|s| &s.entities);
        let listed: BTreeSet<&String> = merges.chain(similar).collect();
        build.names.retain(|urn, _| listed.contains(urn));
        Ok(())
    }

    fn made_with_this_model(&self, before: &IndexMeta) -> bool {
        let id = self.embedder.id();
        before.embedder.as_ref() == Some(&id.repository)
            && before.embedder_revision.as_ref() == Some(&id.revision)
            && before.dims == Some(self.embedder.dims())
    }

    fn index_meta(
        &self,
        root: &Path,
        before: IndexMeta,
        known: &Known,
        types: &EdgeTypes,
    ) -> IndexMeta {
        let scopes: BTreeSet<&Scope> = known.ids.values().map(|(scope, _)| scope).collect();
        let only = (scopes.len() == 1).then(|| scopes.first().copied().cloned());
        let id = self.embedder.id();
        IndexMeta {
            embedder: Some(id.repository.clone()),
            embedder_revision: Some(id.revision.clone()),
            dims: Some(self.embedder.dims()),
            ontologies: self.extractor.ontologies.versions(),
            type_weights: types.weights().clone(),
            source_commit: source_commit(root),
            release_version: self.extractor.release.clone(),
            scope: only.flatten(),
            pii_check: Some(self.reader.personal_data.as_str().to_string()),
            built_at: Some(self.extractor.indexed_at),
            ..before
        }
    }

    /// The bundle paths of the Markdown files under `root`, in order. Hidden
    /// files and folders are left out, and so are links.
    ///
    /// A folder that cannot be read fails the run: its documents would seem to
    /// have been removed.
    fn walk(&self, root: &Path, report: &mut BuildReport) -> Result<Vec<String>, IngestError> {
        let mut paths = Vec::new();
        let mut folders = vec![String::new()];
        while let Some(folder) = folders.pop() {
            let entries = entries(root, &folder).map_err(|source| IngestError::Io {
                path: root.join(&folder).display().to_string(),
                source,
            })?;
            let wanted = entries.into_iter().filter(|(path, kind)| {
                let markdown = Path::new(path).extension().is_some_and(|e| e == "md");
                let readable = kind.is_dir() || kind.is_symlink() || (kind.is_file() && markdown);
                readable && !self.ignore.is_match(path)
            });
            for (path, kind) in wanted {
                match (kind.is_symlink(), kind.is_dir()) {
                    (true, _) => report.skip(&path, &IngestError::Link { path: path.clone() }),
                    (_, true) => folders.push(path),
                    _ => paths.push(path),
                }
            }
        }
        paths.sort_unstable();
        Ok(paths)
    }

    /// The documents that are to be in the index, each identifier once.
    fn drafts(
        &self,
        root: &Path,
        paths: &[String],
        writer: &Writer<'_>,
        recorded: &[(String, DocId)],
        report: &mut BuildReport,
    ) -> Result<Vec<Draft>, IngestError> {
        let by_path: BTreeMap<&str, &DocId> =
            recorded.iter().map(|(p, id)| (p.as_str(), id)).collect();
        let checked = writer.index_meta()?.pii_check;
        let blocked = PersonalDataCheck::Block;
        // What was let in before the check was on may be what it keeps out.
        let trusted =
            self.reader.personal_data != blocked || checked.as_deref() == Some(blocked.as_str());
        let mut drafts = Vec::new();
        for path in paths {
            match self.read(root, path, report) {
                Ok(draft) => drafts.extend(draft),
                Err(error) => {
                    report.skip(path, &error);
                    let keep = trusted && !matches!(error, IngestError::PersonalData { .. });
                    let id = by_path.get(path.as_str()).filter(|_| keep);
                    let rows = id.map(|id| writer.rows(id)).transpose()?.flatten();
                    drafts.extend(rows.and_then(|rows| self.keep(rows, report)));
                },
            }
        }
        // Earlier rows are kept only until a valid file has the identifier.
        let in_files: BTreeSet<DocId> = drafts
            .iter()
            .filter(|draft| matches!(draft.from, From::File(_)))
            .map(|draft| draft.meta.id.clone())
            .collect();
        drafts.retain(|draft| {
            matches!(draft.from, From::File(_)) || !in_files.contains(&draft.meta.id)
        });
        // Of documents with one identifier, the one that had it keeps it, so
        // that a copy cannot take the place of the original.
        let had: BTreeMap<&DocId, &str> = recorded.iter().map(|(p, id)| (id, p.as_str())).collect();
        let mut holders: BTreeMap<DocId, String> = BTreeMap::new();
        for DocMeta { id, source, .. } in drafts.iter().map(|draft| &draft.meta) {
            if !holders.contains_key(id) || had.get(id) == Some(&source.as_str()) {
                holders.insert(id.clone(), source.clone());
            }
        }
        drafts.retain(|Draft { meta, .. }| {
            let holder = holders.get(&meta.id).filter(|path| **path != meta.source);
            if let Some(other) = holder {
                let error = IngestError::DuplicateId {
                    path: meta.source.clone(),
                    id: meta.id.to_string(),
                    other: other.clone(),
                };
                report.skip(&meta.source, &error);
            }
            holder.is_none()
        });
        Ok(drafts)
    }

    /// The document in the file at `path`; `None` when no scope covers it.
    fn read(
        &self,
        root: &Path,
        path: &str,
        report: &mut BuildReport,
    ) -> Result<Option<Draft>, IngestError> {
        let text = std::fs::read_to_string(root.join(path)).map_err(|source| IngestError::Io {
            path: path.to_string(),
            source,
        })?;
        let reading = self.reader.try_read(path, &text, report)?;
        let meta = self
            .extractor
            .extract(&reading, content_hash(&text), report);
        Ok(meta.map(|meta| Draft {
            meta,
            from: From::File(Box::new(reading)),
        }))
    }

    /// What the index holds of a document whose file is not valid now, with
    /// the scope that the rules give it now.
    fn keep(&self, rows: DocRows, report: &mut BuildReport) -> Option<Draft> {
        let mut meta = rows.meta.clone();
        let scopes = &self.extractor.scopes;
        let Some(scope) = scopes.scope(&meta.source, meta.namespace.as_deref()) else {
            let path = meta.source.clone();
            report.skip(&meta.source, &IngestError::NoScope { path });
            return None;
        };
        meta.acl_scope = scope.clone();
        Some(Draft {
            meta,
            from: From::Index(Box::new(rows)),
        })
    }

    /// The rows of a document, without vectors.
    fn finish(&self, draft: Draft, known: &Known, types: &EdgeTypes) -> DocRows {
        let Draft { meta, from } = draft;
        let edges = match &from {
            From::File(reading) => {
                let authored = reading.document.edges.clone();
                resolve_edges(&meta.id, authored, |target| known.find(target))
            },
            From::Index(rows) => {
                let mut edges = rows.edges.clone();
                edges.retain(|edge| !edge.derived);
                for edge in &mut edges {
                    edge.dst = known.find(&resolve_target(&edge.dst_raw, &meta.source));
                }
                without_repeats(edges)
            },
        };
        let context = Context {
            title: meta.title.clone(),
            entity_type: meta.entity_type.clone(),
            namespace: meta.namespace.clone(),
            related: related(&edges, &meta.acl_scope, |id| {
                let (scope, title) = known.ids.get(id)?;
                Some((scope, title.as_deref()?))
            }),
        };
        let count = |text: &str| self.embedder.count_tokens(text);
        let (sections, passages, names) = match from {
            From::File(reading) => (
                sections(&reading),
                split(&reading, &context, &count),
                names(&meta, &reading.document.projection),
            ),
            From::Index(rows) => {
                let passages = with_headers(rows.passages, &context, &count);
                (rows.sections, passages, rows.names)
            },
        };
        DocRows {
            meta,
            edges: types.with_inverses(edges),
            sections,
            passages,
            vectors: Vec::new(),
            names,
            entity_vectors: Vec::new(),
        }
    }
}

/// The bundle paths in `folder`, without hidden ones.
fn entries(root: &Path, folder: &str) -> std::io::Result<Vec<(String, FileType)>> {
    let mut entries = Vec::new();
    for entry in std::fs::read_dir(root.join(folder))? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') {
            continue;
        }
        let path = if folder.is_empty() {
            name
        } else {
            format!("{folder}/{name}")
        };
        entries.push((path, entry.file_type()?));
    }
    Ok(entries)
}

/// The writing half of a run.
struct Update<'a> {
    writer: &'a Writer<'a>,
    embedder: &'a dyn Embedder,
    /// Whether the vectors in the index are of this embedder.
    comparable: bool,
    /// What the index held of documents that are now at another path.
    moved: BTreeMap<DocId, DocRows>,
    /// Rows to write, with the vectors that are known of their passages and
    /// then of their entities.
    pending: Vec<(DocRows, Vec<Option<Vec<f32>>>)>,
    /// How many of those are not.
    missing: usize,
}

impl Update<'_> {
    /// Writes `rows` unless the index holds the same.
    fn put(&mut self, rows: DocRows, build: &mut Build) -> Result<(), IngestError> {
        let moved = self.moved.remove(&rows.meta.id);
        let in_place = moved.is_none();
        let old = match moved {
            Some(old) => Some(old),
            None => self.writer.rows(&rows.meta.id)?,
        };
        if let Some(old) = &old {
            if in_place && self.comparable && old.same(&rows) {
                build.unchanged += 1;
                return Ok(());
            }
            build.updated += 1;
        } else {
            build.added += 1;
        }
        // A text that is the same has the same vector.
        let mut vectors: HashMap<String, Vec<f32>> = HashMap::new();
        if let Some(old) = old.filter(|_| self.comparable) {
            let texts = old.passages.iter().map(Passage::text);
            vectors.extend(texts.zip(old.vectors));
            let texts = old.names.entities.into_iter().map(|entity| entity.text);
            vectors.extend(texts.zip(old.entity_vectors));
        }
        let known: Vec<_> = texts(&rows)
            .map(|text| vectors.get(&text).cloned())
            .collect();
        let missing = |known: &[Option<Vec<f32>>]| known.iter().filter(|v| v.is_none()).count();
        self.missing += missing(&known);
        build.embedded += missing(&known[..rows.passages.len()]);
        self.pending.push((rows, known));
        if self.missing >= EMBED_AT_ONCE {
            self.flush()?;
        }
        Ok(())
    }

    /// Embeds what is missing and writes everything pending.
    fn flush(&mut self) -> Result<(), IngestError> {
        let texts: Vec<String> = self
            .pending
            .iter()
            .flat_map(|(rows, known)| texts(rows).zip(known))
            .filter(|(_, vector)| vector.is_none())
            .map(|(text, _)| text)
            .collect();
        let texts: Vec<&str> = texts.iter().map(String::as_str).collect();
        let mut new = self.embedder.embed_passages(&texts)?.into_iter();
        for (mut rows, known) in self.pending.drain(..) {
            // One too few is refused when the rows are written.
            let mut vectors = known
                .into_iter()
                .filter_map(|vector| vector.or_else(|| new.next()));
            rows.vectors = vectors.by_ref().take(rows.passages.len()).collect();
            rows.entity_vectors = vectors.collect();
            self.writer.put_rows(&rows)?;
        }
        self.missing = 0;
        Ok(())
    }

    /// Writes the entity types of `ontologies`, if they are not the same.
    fn entity_types(
        &self,
        ontologies: &HashMap<String, OntologyDefinition>,
    ) -> Result<(), IngestError> {
        let (types, aliases) = types(ontologies);
        let mut old = self.writer.entity_types()?;
        old.retain(|_| self.comparable);
        let missing: Vec<&TypeText> = types
            .iter()
            .filter(|t| old.iter().all(|(old, _)| old != *t))
            .collect();
        let texts: Vec<&str> = missing.iter().map(|t| t.text.as_str()).collect();
        let vectors = self.embedder.embed_passages(&texts)?;
        let mut all: Vec<_> = missing.into_iter().cloned().zip(vectors).collect();
        old.retain(|(old, _)| types.contains(old));
        all.extend(old);
        all.sort_by(|(a, _), (b, _)| a.cmp(b));
        Ok(self.writer.put_entity_types(&all, &aliases)?)
    }
}

/// The texts of a document that have a vector: passages, and then entities.
fn texts(rows: &DocRows) -> impl Iterator<Item = String> {
    let passages = rows.passages.iter().map(Passage::text);
    passages.chain(rows.names.entities.iter().map(|entity| entity.text.clone()))
}
