//! The SQLite index of mif-retrieval: schema, migrations, full-text and vector search.
//!
//! Every search and read takes the principal it is for. The graph is added by
//! later tasks of the concept plan (`docs/specs/graph-rag/tasks.md`).

mod entities;
mod error;
mod index;
mod meta;
mod rows;
mod schema;
mod search;
mod text;

pub use entities::EntityRow;
pub use error::StoreError;
pub use index::Index;
pub use meta::Writer;
pub use rows::DocRows;
pub use schema::{MIGRATE_V1_SQL, SCHEMA_VERSION};
pub use search::{Filter, Hit, PassageKey};
