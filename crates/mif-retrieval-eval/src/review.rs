//! The owner's review of a gold set (design, "Owner review").

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::EvalError;
use crate::gold::{EntityLink, GoldItem, Review, Template};

/// How many items a sample must hold.
pub const SAMPLE_SIZE: usize = 150;
/// The least share of the sample that must be accepted, in percent.
pub const ACCEPTED_PERCENT: usize = 90;
/// The largest share of a template's sample that may be rejected, in percent.
pub const REJECTED_PERCENT: usize = 20;

/// The owner's verdict on one item, kept apart from the gold set so that
/// regenerating the set does not lose it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReviewRecord {
    /// The item.
    pub id: String,
    /// The item's template.
    pub template: Template,
    /// The item's question, so that the record can be read on its own.
    pub question: String,
    /// The verdict on the item.
    pub verdict: Review,
    /// The entity links the owner accepts.
    pub accepted_links: Vec<EntityLink>,
    /// Why, when the owner said.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// One template's part of the reviewed sample.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Tally {
    /// Items accepted.
    pub accepted: usize,
    /// Items rejected.
    pub rejected: usize,
    /// Items to be corrected.
    pub to_fix: usize,
}

impl Tally {
    /// Items reviewed.
    pub const fn reviewed(&self) -> usize {
        self.accepted + self.rejected + self.to_fix
    }

    /// Whether too many items were rejected, so that the template must be
    /// corrected and its sample reviewed again.
    pub const fn fails(&self) -> bool {
        self.rejected * 100 > self.reviewed() * REJECTED_PERCENT
    }
}

/// Where the review of a gold set stands.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReviewStatus {
    /// The sample by template.
    pub tallies: BTreeMap<Template, Tally>,
    /// Items accepted or to be fixed that the set no longer holds. They are
    /// not in `tallies`.
    pub stale: Vec<String>,
}

impl ReviewStatus {
    /// The status of `records` for the gold set `items`.
    pub fn new(records: &[ReviewRecord], items: &[GoldItem]) -> Self {
        let held: BTreeSet<&str> = items.iter().map(|i| i.id.as_str()).collect();
        let mut status = Self::default();
        for record in records {
            if record.verdict != Review::Reject && !held.contains(record.id.as_str()) {
                status.stale.push(record.id.clone());
                continue;
            }
            let tally = status.tallies.entry(record.template).or_default();
            match record.verdict {
                Review::Accept => tally.accepted += 1,
                Review::Reject => tally.rejected += 1,
                Review::Fix => tally.to_fix += 1,
            }
        }
        status
    }

    /// The whole sample.
    pub fn total(&self) -> Tally {
        let mut total = Tally::default();
        for tally in self.tallies.values() {
            total.accepted += tally.accepted;
            total.rejected += tally.rejected;
            total.to_fix += tally.to_fix;
        }
        total
    }

    /// Why the set is not accepted; empty when it is.
    pub fn open(&self) -> Vec<String> {
        let total = self.total();
        let reviewed = total.reviewed();
        let mut open = Vec::new();
        if reviewed < SAMPLE_SIZE {
            open.push(format!("{reviewed} of {SAMPLE_SIZE} items reviewed"));
        }
        if total.accepted * 100 < reviewed * ACCEPTED_PERCENT {
            open.push(format!(
                "{} of {reviewed} accepted, below {ACCEPTED_PERCENT}%",
                total.accepted
            ));
        }
        for (template, tally) in self.tallies.iter().filter(|(_, t)| t.fails()) {
            open.push(format!(
                "{} {} of {} rejected, above {REJECTED_PERCENT}%: correct the template and review it again",
                tally.rejected,
                template.as_str(),
                tally.reviewed()
            ));
        }
        open
    }
}

/// Marks the reviewed `items` and removes the rejected ones.
pub fn apply_reviews(items: &mut Vec<GoldItem>, records: &[ReviewRecord]) {
    let verdicts: BTreeMap<&str, Review> =
        records.iter().map(|r| (r.id.as_str(), r.verdict)).collect();
    for item in items.iter_mut() {
        item.review = verdicts.get(item.id.as_str()).copied();
    }
    items.retain(|i| i.review != Some(Review::Reject));
}

/// Reads a review file; one that does not exist holds no records.
pub fn read_reviews(path: &Path) -> Result<Vec<ReviewRecord>, EvalError> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(source) => {
            return Err(EvalError::Io {
                path: path.display().to_string(),
                source,
            });
        },
    };
    text.lines()
        .enumerate()
        .map(|(n, line)| {
            serde_json::from_str(line)
                .map_err(|e| EvalError::Config(format!("{}:{}: {e}", path.display(), n + 1)))
        })
        .collect()
}

/// The records as JSON Lines, by template and identifier.
pub fn reviews_to_jsonl(records: &[ReviewRecord]) -> Result<String, EvalError> {
    let mut records: Vec<&ReviewRecord> = records.iter().collect();
    records.sort_by(|a, b| (a.template, &a.id).cmp(&(b.template, &b.id)));
    let mut out = String::new();
    for record in records {
        let line = serde_json::to_string(record).map_err(|e| EvalError::Config(e.to_string()))?;
        out.push_str(&line);
        out.push('\n');
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(n: usize, template: Template, verdict: Review) -> ReviewRecord {
        ReviewRecord {
            id: format!("i{n}"),
            template,
            question: "Which?".to_string(),
            verdict,
            accepted_links: Vec::new(),
            note: None,
        }
    }

    /// `verdicts` as `(template, accepted, rejected)`, with every accepted
    /// item still in the set.
    fn status(verdicts: &[(Template, usize, usize)]) -> ReviewStatus {
        let tallies = verdicts.iter().map(|&(template, accepted, rejected)| {
            let tally = Tally {
                accepted,
                rejected,
                to_fix: 0,
            };
            (template, tally)
        });
        ReviewStatus {
            tallies: tallies.collect(),
            stale: Vec::new(),
        }
    }

    #[test]
    fn a_set_is_accepted_at_ninety_percent_of_a_full_sample() {
        let ok = status(&[(Template::Bridge, 60, 15), (Template::Negative, 75, 0)]);
        assert_eq!(ok.open(), Vec::<String>::new());
        let few = status(&[(Template::Bridge, 149, 0)]);
        assert_eq!(few.open(), ["149 of 150 items reviewed"]);
        let low = status(&[(Template::Bridge, 60, 15), (Template::Negative, 74, 1)]);
        assert_eq!(low.open(), ["134 of 150 accepted, below 90%"]);
    }

    #[test]
    fn a_template_fails_above_twenty_percent_rejected() {
        let one = status(&[(Template::Bridge, 11, 3), (Template::Negative, 136, 0)]);
        assert_eq!(one.open().len(), 1);
        assert!(one.open()[0].starts_with("3 bridge of 14 rejected"));
    }

    #[test]
    fn an_accepted_item_that_is_gone_does_not_count() {
        let records = [
            record(1, Template::Bridge, Review::Accept),
            record(2, Template::Bridge, Review::Reject),
        ];
        let status = ReviewStatus::new(&records, &[]);
        assert_eq!(status.stale, ["i1"]);
        assert_eq!((status.total().accepted, status.total().rejected), (0, 1));
    }

    #[test]
    fn records_read_back_as_written() {
        let records = vec![
            record(2, Template::Negative, Review::Fix),
            record(1, Template::Bridge, Review::Accept),
        ];
        let file = std::env::temp_dir().join(format!("reviews-{}.jsonl", std::process::id()));
        std::fs::write(&file, reviews_to_jsonl(&records).unwrap()).unwrap();
        let read = read_reviews(&file).unwrap();
        std::fs::remove_file(&file).unwrap();
        assert_eq!(read, [records[1].clone(), records[0].clone()]);
        assert_eq!(read_reviews(Path::new("/nowhere.jsonl")).unwrap(), []);
    }
}
