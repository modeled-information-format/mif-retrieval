//! Reading one document: parse, validate, scan, and sanitize.

use mif_problem::ToProblem;
use mif_retrieval_core::{ReadDocument, read_document, read_edges};
use serde_json::Value;

use crate::{
    BuildReport, Cleaned, Flagged, IngestError, Skipped, sanitize, scan_personal_data,
    strip_invisible,
};

/// Reads documents for the index.
#[derive(Debug, Clone, Copy, Default)]
pub struct Reader {
    /// `pii.block`: leave a document that holds personal data out of the
    /// index (Requirement 16.3).
    pub block_personal_data: bool,
}

impl Reader {
    /// Reads the Markdown document at bundle path `path`.
    ///
    /// Returns it with its hidden text removed from the body, the metadata,
    /// and the edges. Returns `None`, with the reason in `report`, for a
    /// document that is not to be indexed (Requirement 1.8). What was removed
    /// and what personal data was found go to `report` either way.
    pub fn read(
        &self,
        path: &str,
        markdown: &str,
        report: &mut BuildReport,
    ) -> Option<ReadDocument> {
        let visible = strip_invisible(markdown);
        // Hidden comments are scanned too: they are in the source all the same.
        let findings = scan_personal_data(&visible);
        let count = findings.len();
        if count > 0 {
            report.personal_data.push(Flagged {
                path: path.to_string(),
                findings,
            });
        }
        let result = if self.block_personal_data && count > 0 {
            Err(IngestError::PersonalData {
                path: path.to_string(),
                count,
            })
        } else {
            read_valid(path, &visible)
        };
        match result {
            Ok((document, in_comments)) => {
                let removed_bytes = markdown.len() - visible.len() + in_comments;
                if removed_bytes > 0 {
                    report.cleaned.push(Cleaned {
                        path: path.to_string(),
                        removed_bytes,
                    });
                }
                Some(document)
            },
            Err(error) => {
                report.skipped.push(Skipped {
                    path: path.to_string(),
                    problem: error.to_problem(),
                });
                None
            },
        }
    }
}

/// The document at `path`, valid and without comments, and how many bytes of
/// comments were removed.
fn read_valid(path: &str, markdown: &str) -> Result<(ReadDocument, usize), IngestError> {
    let invalid = |reason: String| IngestError::Invalid {
        path: path.to_string(),
        reason,
    };
    let mut document = read_document(path, markdown)?;
    // A MIF document does not say which level it means to meet, so it is held
    // to Level 1, which every document must meet.
    mif_schema::validate_document(&document.projection).map_err(|e| invalid(e.to_string()))?;
    if document.id.is_none() {
        return Err(invalid("its identifier is not a UUID".to_string()));
    }

    let body = sanitize(&document.body);
    let mut removed = document.body.len() - body.len();
    document.body = body;
    if let Value::Object(fields) = &mut document.projection {
        // The projection repeats the body as `content` and the summary as
        // `description`.
        let mirrored = fields.get("description") == fields.get("summary");
        for (key, value) in fields.iter_mut() {
            if key == "content" {
                *value = Value::from(document.body.trim());
                continue;
            }
            let here = sanitize_strings(value);
            if !(mirrored && key == "description") {
                removed += here;
            }
        }
    }
    document.title = document
        .projection
        .get("title")
        .and_then(Value::as_str)
        .map(str::to_string);
    document.edges = read_edges(path, &document.projection, &document.body);
    Ok((document, removed))
}

/// Sanitizes every string inside `value`, and returns how many bytes went.
fn sanitize_strings(value: &mut Value) -> usize {
    match value {
        Value::String(text) => {
            let clean = sanitize(text);
            let removed = text.len() - clean.len();
            *text = clean;
            removed
        },
        Value::Array(items) => items.iter_mut().map(sanitize_strings).sum(),
        Value::Object(fields) => fields.values_mut().map(sanitize_strings).sum(),
        Value::Null | Value::Bool(_) | Value::Number(_) => 0,
    }
}
