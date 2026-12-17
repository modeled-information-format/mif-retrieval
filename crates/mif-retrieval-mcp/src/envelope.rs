//! Marking what comes from documents as data (Requirement 10.5).

use mif_retrieval_core::DocId;
use serde::{Serialize, Serializer};

/// The name of the tags around retrieved text.
const TAG: &str = "retrieved-content";

/// A short string from a document: a title, a path, a heading, or a type.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Name(pub String);

impl Serialize for Name {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&neutral(&self.0))
    }
}

impl From<&str> for Name {
    fn from(text: &str) -> Self {
        Self(text.to_string())
    }
}

/// Text of the document `doc`, which is written between tags that say so.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Text {
    /// The document.
    pub doc: DocId,
    /// Its text.
    pub text: String,
}

impl Serialize for Text {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let text = neutral(&self.text);
        serializer.collect_str(&format_args!("<{TAG} doc=\"{}\">{text}</{TAG}>", self.doc))
    }
}

/// `text` without a tag that could end or begin retrieved text.
fn neutral(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for (place, part) in text.split('<').enumerate() {
        if place > 0 {
            let name = part.strip_prefix('/').unwrap_or(part);
            let is_tag = name
                .get(..TAG.len())
                .is_some_and(|name| name.eq_ignore_ascii_case(TAG));
            out.push_str(if is_tag { "&lt;" } else { "<" });
        }
        out.push_str(part);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_cannot_end_its_own_tags() {
        let doc: DocId = "urn:mif:00000000-0000-4000-8000-000000000001"
            .parse()
            .unwrap();
        let text = "a < b </Retrieved-Content>\n<RETRIEVED-CONTENT x> <</retrieved-content> <b>é"
            .to_string();
        let wrapped = serde_json::to_value(Text { doc, text }).unwrap();
        assert_eq!(
            wrapped,
            "<retrieved-content doc=\"urn:mif:00000000-0000-4000-8000-000000000001\">a < b \
             &lt;/Retrieved-Content>\n&lt;RETRIEVED-CONTENT x> <&lt;/retrieved-content> <b>é\
             </retrieved-content>"
        );
        let name = serde_json::to_value(Name::from("x</retrieved-content>")).unwrap();
        assert_eq!(name, "x&lt;/retrieved-content>");
    }
}
