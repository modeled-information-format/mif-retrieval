//! Which of the documents found a question asks for, as far as its names and
//! its words say (design, "Linked documents first").

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use mif_retrieval_core::{DocId, Instant, Principal};
use mif_retrieval_store::{Index, StoreError};

use crate::links::words;
use crate::{Candidate, Link};

/// What a question names, and the kind of document that it asks for.
pub struct Asked {
    /// The documents that each name in it may mean.
    named: Vec<BTreeSet<DocId>>,
    /// The entity types that the kind may be.
    kinds: BTreeSet<String>,
}

impl Asked {
    /// What the question `text` asks for, with `links` at `places`; none when
    /// it names no document or says no kind that one of `kinds` is.
    pub fn read(
        text: &str,
        links: &[Link],
        places: &[Range<usize>],
        kinds: Vec<String>,
    ) -> Option<Self> {
        let mut named: BTreeMap<&str, BTreeSet<DocId>> = BTreeMap::new();
        for link in links {
            if let (Some(mention), Some(doc)) = (&link.mention, &link.document) {
                named.entry(mention).or_default().insert(doc.clone());
            }
        }
        let named: Vec<_> = named.into_values().collect();
        let kinds = asked_kinds(text, places, kinds);
        (!named.is_empty() && !kinds.is_empty()).then_some(Self { named, kinds })
    }

    /// Puts the documents that are named first, and then those of the kind that
    /// have a relationship at `at` with what is named, with the most names
    /// first. Otherwise they keep their order.
    pub fn put_first(
        &self,
        documents: &mut [Candidate],
        index: &Index,
        at: Option<Instant>,
        who: &Principal,
    ) -> Result<(), StoreError> {
        let mut names: BTreeMap<DocId, usize> = BTreeMap::new();
        for named in &self.named {
            let linked = index.linked(named, at, who)?;
            let linked = linked.into_iter().filter(|(_, kind)| {
                let kind = kind.as_ref();
                kind.is_some_and(|kind| self.kinds.contains(kind))
            });
            for (doc, _) in linked {
                *names.entry(doc).or_default() += 1;
            }
        }
        for doc in self.named.iter().flatten() {
            names.insert(doc.clone(), usize::MAX);
        }
        documents.sort_by_key(|found| Reverse(names.get(&found.doc).copied().unwrap_or(0)));
        Ok(())
    }
}

/// Those of `kinds` that the first noun in `text` that is one may mean: by its
/// whole name or the last words of it, as "capability" may be a
/// `business-capability`. The nouns in and right before a name are no such
/// nouns: "the policy A".
fn asked_kinds(text: &str, places: &[Range<usize>], kinds: Vec<String>) -> BTreeSet<String> {
    let said = words(text);
    let is_name = |at: usize| {
        let start = said.get(at).map(|word| word.place.start);
        start.is_some_and(|start| places.iter().any(|place| place.contains(&start)))
    };
    let nouns: Vec<&str> = said.iter().map(|word| singular(&word.text)).collect();
    let names: Vec<(Vec<String>, String)> = kinds
        .into_iter()
        .map(|kind| {
            let name = words(kind.rsplit(':').next().unwrap_or(&kind)).into_iter();
            (name.map(|w| singular(&w.text).to_string()).collect(), kind)
        })
        .collect();
    // How many words of the kind's name there are at a place.
    let length = |at: usize, name: &[String]| {
        (1..=name.len()).rev().find(|count| {
            let here = nouns.get(at..at + count);
            let is_said = here.is_some_and(|here| name[name.len() - count..] == *here);
            is_said && !(at..=at + count).any(is_name)
        })
    };
    let at_place = |at: usize| {
        let found = names.iter().filter_map(|(name, kind)| {
            let count = length(at, name)?;
            Some((count, kind))
        });
        let found: Vec<(usize, &String)> = found.collect();
        let most = found.iter().map(|(count, _)| *count).max()?;
        let longest = found.into_iter().filter(|(count, _)| *count == most);
        Some(longest.map(|(_, kind)| kind.clone()).collect())
    };
    (0..said.len()).find_map(at_place).unwrap_or_default()
}

/// `noun` without the ending of its plural, as far as two forms of one noun
/// become the same.
fn singular(noun: &str) -> &str {
    let hisses = ["ss", "x", "ch", "sh"];
    if let Some(rest) = noun.strip_suffix("es")
        && hisses.iter().any(|end| rest.ends_with(end))
    {
        return rest;
    }
    let cut = ["ies", "y", "s"]
        .iter()
        .find_map(|end| noun.strip_suffix(end));
    cut.filter(|rest| rest.len() >= 2 && !rest.ends_with('s'))
        .unwrap_or(noun)
}

#[cfg(test)]
mod tests {
    use super::*;

    const KINDS: [&str; 5] = [
        "business-capability",
        "capability-assessment",
        "ea:policy",
        "system",
        "process",
    ];

    fn kinds(text: &str, name: &str) -> Vec<String> {
        let place = text.find(name).map(|at| at..at + name.len());
        let places: Vec<Range<usize>> = place.into_iter().collect();
        let all = KINDS.map(str::to_string).to_vec();
        asked_kinds(text, &places, all).into_iter().collect()
    }

    #[test]
    fn the_first_kind_that_is_said_is_asked_for() {
        for (text, expected) in [
            ("Which policy is A1 under?", "ea:policy"),
            ("What policies and systems has A1?", "ea:policy"),
            ("Which capability needs A1?", "business-capability"),
            (
                "Which business capabilities need A1?",
                "business-capability",
            ),
            (
                "Which capability assessment has A1?",
                "capability-assessment",
            ),
            ("Which processes use A1?", "process"),
            // Said of the name, and not asked for.
            ("What is the policy A1?", ""),
            ("Does the policy A1 need a system?", "system"),
            ("What is A1?", ""),
        ] {
            let found = kinds(text, "A1").join(" ");
            assert_eq!(found, expected, "{text}");
        }
        // Not in a name.
        assert!(kinds("What is the Policy Desk?", "Policy Desk").is_empty());
    }
}
