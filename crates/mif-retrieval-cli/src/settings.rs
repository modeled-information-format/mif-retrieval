//! Where things are and how to index: the defaults, which follow the XDG Base
//! Directory Specification, then the configuration file, then the arguments.

use std::path::{Path, PathBuf};

use mif_problem::{ProblemDetails, ProblemMeta, ToProblem};
use mif_retrieval_ingest::{IngestError, PersonalDataCheck};
use mif_retrieval_models::ModelError;
use mif_retrieval_store::StoreError;
use serde::Deserialize;

/// The folder of this program in each base folder.
const FOLDER: &str = "mif-retrieval";

/// Why a command failed.
#[derive(Debug, thiserror::Error)]
pub enum CommandError {
    /// The settings cannot be used.
    #[error("invalid configuration: {0}")]
    Settings(String),
    /// Indexing failed.
    #[error(transparent)]
    Ingest(#[from] IngestError),
    /// The index failed.
    #[error(transparent)]
    Store(#[from] StoreError),
    /// The embedding model failed.
    #[error(transparent)]
    Model(#[from] ModelError),
}

impl ToProblem for CommandError {
    fn to_problem(&self) -> ProblemDetails {
        match self {
            Self::Ingest(error) => error.to_problem(),
            Self::Store(error) => error.to_problem(),
            Self::Model(error) => error.to_problem(),
            Self::Settings(_) => ProblemMeta {
                slug: "invalid-config",
                version: "v1",
                title: "Invalid configuration",
                status: 400,
                exit_code: 2,
            }
            .into_details(env!("CARGO_PKG_NAME"), self.to_string()),
        }
    }
}

/// The XDG base folders.
#[derive(Debug, Clone)]
pub struct Folders {
    /// Holds the configuration file and the scope rules.
    pub config: PathBuf,
    /// Holds the indexes.
    pub data: PathBuf,
}

impl Folders {
    /// The folders that the environment names, or their defaults under the
    /// home folder.
    pub fn of_environment() -> Result<Self, CommandError> {
        Self::of(
            |name| std::env::var_os(name).map(PathBuf::from),
            std::env::home_dir().as_deref(),
        )
    }

    fn of(
        variable: impl Fn(&str) -> Option<PathBuf>,
        home: Option<&Path>,
    ) -> Result<Self, CommandError> {
        let base = |name: &str, default: &str| {
            variable(name)
                // The specification has a relative path ignored.
                .filter(|path| path.is_absolute())
                .or_else(|| Some(home?.join(default)))
                .map(|base| base.join(FOLDER))
                .ok_or_else(|| {
                    CommandError::Settings(format!("there is no home folder; set {name}"))
                })
        };
        Ok(Self {
            config: base("XDG_CONFIG_HOME", ".config")?,
            data: base("XDG_DATA_HOME", ".local/share")?,
        })
    }
}

/// The contents of a configuration file. Every setting may be left out, and a
/// relative path is relative to the folder of the file.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    /// The folder that holds the index of each bundle.
    pub index_dir: Option<PathBuf>,
    /// The scope rules.
    pub scopes: Option<PathBuf>,
    /// The search models.
    pub models: Option<PathBuf>,
    /// Globs of bundle paths to leave out.
    #[serde(default)]
    pub ignore: Vec<String>,
    /// Personal data.
    #[serde(default)]
    pub pii: Pii,
}

/// The `[pii]` table.
#[derive(Debug, Clone, Copy, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pii {
    /// What to do about personal data.
    #[serde(default)]
    pub check: PersonalDataCheck,
}

impl Config {
    /// Reads `file`, or else the one in the configuration folder if there is
    /// one.
    pub fn load(file: Option<&Path>, folders: &Folders) -> Result<Self, CommandError> {
        let default = folders.config.join("config.toml");
        let path = file.unwrap_or(&default);
        let refuse =
            |reason: String| CommandError::Settings(format!("'{}': {reason}", path.display()));
        let text = match std::fs::read_to_string(path) {
            Ok(text) => text,
            Err(e) if file.is_none() && e.kind() == std::io::ErrorKind::NotFound => {
                return Ok(Self::default());
            },
            Err(e) => return Err(refuse(e.to_string())),
        };
        let mut config: Self = toml::from_str(&text).map_err(|e| refuse(e.to_string()))?;
        let folder = path.parent().unwrap_or_else(|| Path::new(""));
        for path in [
            &mut config.index_dir,
            &mut config.scopes,
            &mut config.models,
        ] {
            *path = path.take().map(|path| folder.join(path));
        }
        Ok(config)
    }
}

/// Fails unless the file `path`, which the user named, is there: one that is
/// mistyped must not count as one that was left out.
pub fn must_exist(path: PathBuf) -> Result<PathBuf, CommandError> {
    if path.is_file() {
        return Ok(path);
    }
    let reason = format!("there is no file '{}'", path.display());
    Err(CommandError::Settings(reason))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders_follow_the_xdg_specification() {
        let home = Some(Path::new("/home/a"));
        let defaults = Folders::of(|_| None, home).unwrap();
        assert_eq!(defaults.config, Path::new("/home/a/.config/mif-retrieval"));
        assert_eq!(
            defaults.data,
            Path::new("/home/a/.local/share/mif-retrieval")
        );

        let set = Folders::of(|name| Some(Path::new("/x").join(name)), None).unwrap();
        assert_eq!(set.config, Path::new("/x/XDG_CONFIG_HOME/mif-retrieval"));
        assert_eq!(set.data, Path::new("/x/XDG_DATA_HOME/mif-retrieval"));

        let relative = Folders::of(|_| Some(PathBuf::from("x")), home).unwrap();
        assert_eq!(relative.data, defaults.data);
        Folders::of(|_| None, None).unwrap_err();
    }

    #[test]
    fn a_configuration_file_is_read_from_its_own_folder() {
        let folder = std::env::temp_dir().join(format!("mif-retrieval-{}", std::process::id()));
        let folders = Folders {
            config: folder.clone(),
            data: folder.clone(),
        };
        std::fs::create_dir_all(&folder).unwrap();
        assert!(Config::load(None, &folders).unwrap().index_dir.is_none());
        let file = folder.join("config.toml");
        Config::load(Some(&file), &folders).unwrap_err();

        let text = "index_dir = 'here'\nscopes = '/there'\n[pii]\ncheck = 'block'";
        std::fs::write(&file, text).unwrap();
        let config = Config::load(None, &folders).unwrap();
        assert_eq!(config.index_dir, Some(folder.join("here")));
        assert_eq!(config.scopes, Some(PathBuf::from("/there")));
        assert_eq!(config.pii.check, PersonalDataCheck::Block);

        std::fs::write(&file, "scope = 'mistyped'").unwrap();
        Config::load(None, &folders).unwrap_err();
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
