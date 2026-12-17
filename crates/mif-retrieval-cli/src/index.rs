//! `mif-retrieval index`.

use std::fmt::Write;
use std::path::{Path, PathBuf};

use clap::{Args, ValueEnum};
use globset::{GlobBuilder, GlobSet, GlobSetBuilder};
use mif_retrieval_core::Instant;
use mif_retrieval_ingest::{
    Build, Extractor, Indexer, NoticeKind, Ontologies, PersonalDataCheck, Reader, ScopeRules,
    content_hash,
};
use mif_retrieval_models::Models;
use mif_retrieval_store::Index;

use crate::settings::{CommandError, Config, Folders, must_exist};

#[derive(Debug, Args)]
pub struct IndexArgs {
    /// The folder of the bundle.
    root: PathBuf,
    /// The index file [default: one per bundle in the
    /// configuration file's `index_dir`, or else in
    /// $XDG_DATA_HOME/mif-retrieval].
    #[arg(long, value_name = "FILE")]
    index: Option<PathBuf>,
    /// The configuration file [default:
    /// $XDG_CONFIG_HOME/mif-retrieval/config.toml, if there is one].
    #[arg(long, value_name = "FILE")]
    config: Option<PathBuf>,
    /// The scope rules [default: $XDG_CONFIG_HOME/mif-retrieval/scopes.toml,
    /// if there is one].
    #[arg(long, value_name = "FILE")]
    scopes: Option<PathBuf>,
    /// The search models [default: the built-in ones].
    #[arg(long, value_name = "FILE")]
    models: Option<PathBuf>,
    /// Leave out the bundle paths that match, as well as those that the
    /// configuration file leaves out. May be repeated.
    #[arg(long, value_name = "GLOB")]
    ignore: Vec<String>,
    /// What to do about personal data [default: the
    /// configuration file's `pii.check`, or else off].
    #[arg(long, value_name = "WHAT")]
    pii_check: Option<PiiCheck>,
    /// Write the report as JSON.
    #[arg(long)]
    json: bool,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum PiiCheck {
    /// Do not look for it.
    Off,
    /// List where it is, and index it.
    Report,
    /// List where it is, and leave out the documents that hold it.
    Block,
}

impl From<PiiCheck> for PersonalDataCheck {
    fn from(check: PiiCheck) -> Self {
        match check {
            PiiCheck::Off => Self::Off,
            PiiCheck::Report => Self::Report,
            PiiCheck::Block => Self::Block,
        }
    }
}

impl IndexArgs {
    pub fn run(self) -> Result<String, CommandError> {
        let folders = Folders::of_environment()?;
        let config = Config::load(self.config.as_deref(), &folders)?;
        let root = self.root.canonicalize().map_err(|e| {
            CommandError::Settings(format!("the bundle '{}': {e}", self.root.display()))
        })?;

        let scopes = match self.scopes.or(config.scopes) {
            Some(named) => must_exist(named)?,
            None => folders.config.join("scopes.toml"),
        };
        let models = match self.models.or(config.models) {
            Some(named) => {
                let text = std::fs::read_to_string(&named)
                    .map_err(|e| CommandError::Settings(format!("'{}': {e}", named.display())))?;
                Models::parse(&text)?
            },
            None => Models::built_in()?,
        };
        let globs: Vec<String> = config.ignore.into_iter().chain(self.ignore).collect();
        let check = self.pii_check.map_or(config.pii.check, Into::into);
        let extractor = Extractor {
            scopes: ScopeRules::load(&scopes)?,
            ontologies: Ontologies::of_bundle(&root)?,
            release: None,
            indexed_at: Instant::now(),
        };
        let ignore = ignored(&globs)?;
        let file = self.index.unwrap_or_else(|| {
            let folder = config.index_dir.unwrap_or(folders.data);
            folder.join(file_name(&root))
        });
        let embedder = models.load_embedder()?;
        if let Some(folder) = file.parent() {
            create_private(folder).map_err(|e| {
                CommandError::Settings(format!("cannot create '{}': {e}", folder.display()))
            })?;
        }
        if !file.exists() {
            create_private_file(&file).map_err(|e| {
                CommandError::Settings(format!("cannot create '{}': {e}", file.display()))
            })?;
        }
        let indexer = Indexer {
            reader: Reader {
                personal_data: check,
            },
            extractor,
            embedder: embedder.as_ref(),
            ignore,
        };
        let build = indexer.run(&root, &mut Index::open(&file)?)?;
        if self.json {
            let text = serde_json::to_string_pretty(&build);
            return text
                .map(|text| text + "\n")
                .map_err(|e| CommandError::Settings(e.to_string()));
        }
        Ok(describe(&build, &file))
    }
}

/// The name of the index of the bundle at `root`: its folder's name, and what
/// tells it from another folder of that name.
fn file_name(root: &Path) -> String {
    let name = root.file_name().unwrap_or_default().to_string_lossy();
    let digest = content_hash(&root.to_string_lossy());
    format!("{name}-{}.db", &digest[..12])
}

/// Creates `folder` unless it is there, for the user alone: an index
/// holds the text of the documents.
fn create_private(folder: &Path) -> std::io::Result<()> {
    let mut builder = std::fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(folder)
}

/// Creates the index file unless it is there, for the user alone. The files
/// that SQLite puts beside it get the same permissions.
fn create_private_file(file: &Path) -> std::io::Result<()> {
    let mut options = std::fs::OpenOptions::new();
    options.append(true).create(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(file).map(|_| ())
}

fn ignored(globs: &[String]) -> Result<GlobSet, CommandError> {
    let mut set = GlobSetBuilder::new();
    let refuse = |e: globset::Error| CommandError::Settings(e.to_string());
    for glob in globs {
        let glob = GlobBuilder::new(glob).literal_separator(true).build();
        set.add(glob.map_err(refuse)?);
    }
    set.build().map_err(refuse)
}

/// What the run did, for a person.
fn describe(build: &Build, file: &Path) -> String {
    let mut out = format!(
        "{} documents in {}\n{} added, {} updated, {} unchanged, {} removed; {} passages embedded\n",
        build.documents,
        file.display(),
        build.added,
        build.updated,
        build.unchanged,
        build.removed,
        build.embedded,
    );
    let report = &build.report;
    let mut list = |title: &str, lines: Vec<String>| {
        if !lines.is_empty() {
            let _ = writeln!(out, "\n{title} ({}):", lines.len());
            for line in lines {
                let _ = writeln!(out, "  {line}");
            }
        }
    };
    let skipped = report.skipped.iter();
    list(
        "Not indexed as they are",
        skipped
            .map(|s| format!("{}: {}", s.path, shortened(&s.problem.detail)))
            .collect(),
    );
    let flagged = report.personal_data.iter().flat_map(|flagged| {
        let line =
            |f: &mif_retrieval_ingest::Finding| format!("{}:{}: {}", flagged.path, f.line, f.kind);
        flagged.findings.iter().map(line).collect::<Vec<_>>()
    });
    list("Personal data", flagged.collect());
    let cleaned = report.cleaned.iter();
    list(
        "Hidden text removed",
        cleaned
            .map(|c| format!("{}: {} bytes", c.path, c.removed_bytes))
            .collect(),
    );
    let notices = report.notices.iter();
    list(
        "Notices",
        notices
            .map(|notice| format!("{}: {}", notice.path, notice_text(&notice.kind)))
            .collect(),
    );
    let dangling = build.dangling.iter();
    list(
        "Relationships that lead to no document in the index",
        dangling
            .map(|d| format!("{}: {} {}", d.path, d.edge_type, d.target))
            .collect(),
    );
    out
}

/// The start of `text`: what the validator says holds the whole document.
fn shortened(text: &str) -> String {
    const MOST: usize = 240;
    text.char_indices()
        .nth(MOST)
        .map_or_else(|| text.to_string(), |(end, _)| format!("{}…", &text[..end]))
}

fn notice_text(kind: &NoticeKind) -> String {
    match kind {
        NoticeKind::UnusableValue { field } => format!("{field} cannot be read"),
        NoticeKind::OntologyVersion {
            id,
            declared,
            loaded,
        } => format!("declares {id} {declared}, but {loaded} was loaded"),
        NoticeKind::OntologyNotLoaded { id } => {
            format!("the definition of its ontology {id} was not found")
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders_of_one_name_have_their_own_index() {
        let (one, other) = (file_name(Path::new("/a/kb")), file_name(Path::new("/b/kb")));
        assert!(one.starts_with("kb-"), "{one}");
        assert_ne!(one, other);
    }

    #[test]
    fn a_long_problem_is_shortened_between_characters() {
        assert_eq!(shortened("é"), "é");
        assert_eq!(shortened(&"é".repeat(500)).chars().count(), 241);
    }

    #[test]
    fn an_ignore_glob_matches_whole_paths() {
        let set = ignored(&["drafts/**".to_string(), "*.tmp.md".to_string()]).unwrap();
        assert!(set.is_match("drafts/a/b.md") && set.is_match("a.tmp.md"));
        assert!(!set.is_match("notes/drafts/a.md") && !set.is_match("notes/a.tmp.md"));
        ignored(&["[".to_string()]).unwrap_err();
    }
}
