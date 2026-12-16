//! The BM25 check that removes questions plain keyword search answers.

use mif_retrieval_core::DocId;
use rusqlite::{Connection, OptionalExtension, params};

use crate::{Corpus, EvalError};

/// An in-memory SQLite FTS5 table over the `mif_embed` passages of a corpus.
#[derive(Debug)]
pub struct Bm25 {
    db: Connection,
}

/// The best passage for a query.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    /// The document the passage is from.
    pub doc: DocId,
    /// The passage text.
    pub text: String,
}

/// Estimates model tokens as four thirds of the words, rounded up.
///
/// The generator splits passages with this instead of a model's tokenizer, so
/// a gold set can be regenerated without downloading a model.
pub fn estimate_tokens(text: &str) -> usize {
    (text.split_whitespace().count() * 4).div_ceil(3)
}

impl Bm25 {
    /// Indexes every passage of `corpus`.
    pub fn build(corpus: &Corpus) -> Result<Self, EvalError> {
        let mut db = Connection::open_in_memory()?;
        db.execute_batch(
            "CREATE VIRTUAL TABLE passages USING fts5(doc UNINDEXED, text, tokenize = 'unicode61')",
        )?;
        let tx = db.transaction()?;
        {
            let mut insert = tx.prepare("INSERT INTO passages (doc, text) VALUES (?1, ?2)")?;
            let passages = corpus.docs().iter().flat_map(|doc| {
                mif_embed::passages::passages(&doc.projection, &estimate_tokens)
                    .into_iter()
                    .map(|passage| (doc.id.as_str(), passage.text))
            });
            for (doc, text) in passages {
                insert.execute(params![doc, text])?;
            }
        }
        tx.commit()?;
        Ok(Self { db })
    }

    /// The top passage for `question`, matching any of its words.
    pub fn top(&self, question: &str) -> Result<Option<Hit>, EvalError> {
        let query: Vec<String> = question
            .split(|c: char| !c.is_alphanumeric())
            .filter(|word| !word.is_empty())
            .map(|word| format!("\"{word}\""))
            .collect();
        if query.is_empty() {
            return Ok(None);
        }
        let row: Option<(String, String)> = self
            .db
            .query_row(
                "SELECT doc, text FROM passages WHERE passages MATCH ?1 \
                 ORDER BY bm25(passages), rowid LIMIT 1",
                params![query.join(" OR ")],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?;
        row.map(|(doc, text)| {
            DocId::parse(&doc)
                .map(|doc| Hit { doc, text })
                .map_err(|e| EvalError::InvalidCorpus(e.to_string()))
        })
        .transpose()
    }
}
