//! The SQLite index of mif-retrieval: schema, migrations, full-text and vector search.
//!
//! Search and the `RetrievalStore` implementation are added by later tasks of
//! the concept plan (`docs/specs/graph-rag/tasks.md`).

mod error;
mod index;
mod meta;
mod rows;
mod schema;
mod text;

pub use error::StoreError;
pub use index::Index;
pub use meta::Writer;
pub use rows::DocRows;
pub use schema::{MIGRATE_V1_SQL, SCHEMA_VERSION};
