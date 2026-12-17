//! The mif-retrieval Model Context Protocol (MCP) server over standard input
//! and output.
//!
//! An [`Engine`] answers the eight tools for one principal, from one index,
//! and [`serve_stdio`] lets an MCP client call them. Everything that comes from
//! a document is under the `untrusted` key of an answer.

mod answer;
mod args;
mod claims;
mod concept;
mod engine;
mod envelope;
mod error;
mod relations;
mod search;
mod server;
mod tool;

pub use engine::{Engine, Settings};
pub use error::{Refusal, ServeError, ToolError};
pub use server::serve_stdio;
