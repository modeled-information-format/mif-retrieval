//! Finding personal data in a document (Requirement 16.2).

use std::ops::Range;
use std::sync::LazyLock;

use regex::Regex;
use serde::Serialize;

/// The kinds of personal data that are looked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum FindingKind {
    /// An email address.
    Email,
    /// A North American or international telephone number.
    Telephone,
    /// A United States Social Security number.
    SocialSecurityNumber,
    /// A payment card number that passes the Luhn check.
    PaymentCard,
}

/// Personal data found in a document. It does not hold the text itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct Finding {
    /// The line of the file, from 1.
    pub line: usize,
    /// What was found.
    pub kind: FindingKind,
}

/// A pattern, and what its match must meet besides.
type Detector = (FindingKind, LazyLock<Option<Regex>>, fn(&str) -> bool);

/// The detectors. Text that one has matched is not given to the next, so a
/// card number is not reported again as a telephone number.
static DETECTORS: [Detector; 5] = [
    (
        FindingKind::PaymentCard,
        LazyLock::new(|| {
            // Unbroken, or in the groups that cards are printed with.
            Regex::new(
                r"\d{13,19}|\d{4}(?: \d{4}){3}(?: \d{1,3})?|\d{4}(?:-\d{4}){3}(?:-\d{1,3})?|\d{4} \d{6} \d{4,5}|\d{4}-\d{6}-\d{4,5}",
            )
            .ok()
        }),
        passes_luhn,
    ),
    (
        FindingKind::SocialSecurityNumber,
        LazyLock::new(|| Regex::new(r"\d{3}-\d{2}-\d{4}").ok()),
        is_social_security_number,
    ),
    (
        FindingKind::Telephone,
        LazyLock::new(|| Regex::new(r"\+[1-9]\d{0,14}(?:[ .-]?\(?\d{1,4}\)?){0,7}").ok()),
        |text| (8..=15).contains(&digits(text).count()),
    ),
    (
        FindingKind::Telephone,
        LazyLock::new(|| {
            Regex::new(r"(?:1[ .-])?(?:\([2-9]\d{2}\) ?|[2-9]\d{2}[ .-])\d{3}[ .-]\d{4}").ok()
        }),
        |_| true,
    ),
    (
        FindingKind::Email,
        LazyLock::new(|| {
            Regex::new(
                r"[A-Za-z0-9._%+-]{1,64}@[A-Za-z0-9-]{1,63}(?:\.[A-Za-z0-9-]{1,63}){0,8}\.[A-Za-z]{2,}",
            )
            .ok()
        }),
        is_email,
    ),
];

/// The personal data in `text`, in line order.
///
/// Ten digits with no separator are not taken for a telephone number, because
/// identifiers and timestamps look the same.
pub fn scan_personal_data(text: &str) -> Vec<Finding> {
    let mut taken: Vec<(Range<usize>, FindingKind)> = Vec::new();
    for (kind, pattern, accepts) in &DETECTORS {
        let Some(pattern) = LazyLock::force(pattern) else {
            continue;
        };
        for range in matches(text, pattern, *accepts) {
            if taken
                .iter()
                .all(|(t, _)| range.end <= t.start || t.end <= range.start)
            {
                taken.push((range, *kind));
            }
        }
    }
    taken.sort_by_key(|(range, _)| range.start);
    let (mut line, mut seen) = (1, 0);
    taken
        .into_iter()
        .map(|(range, kind)| {
            line += text[seen..range.start].matches('\n').count();
            seen = range.start;
            Finding { line, kind }
        })
        .collect()
}

/// The matches of `pattern` that stand alone and that `accepts` takes.
fn matches(text: &str, pattern: &Regex, accepts: fn(&str) -> bool) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    let mut at = 0;
    while let Some(m) = pattern.find_at(text, at) {
        if stands_alone(text, &m.range()) && accepts(m.as_str()) {
            found.push(m.range());
            at = m.end();
        } else {
            // Every match starts with an ASCII character.
            at = m.start() + 1;
        }
    }
    found
}

/// Whether the match is not part of a longer word, number, or identifier.
fn stands_alone(text: &str, range: &Range<usize>) -> bool {
    let word = |c: char| c.is_alphanumeric() || c == '_';
    let before = text[..range.start].chars().next_back();
    let mut after = text[range.end..].chars();
    let (next, second) = (after.next(), after.next());
    let joined = next.is_some_and(|c| matches!(c, '-' | '.')) && second.is_some_and(word);
    !before.is_some_and(|c| word(c) || matches!(c, '-' | '.' | '+'))
        && !next.is_some_and(word)
        && !joined
}

fn digits(text: &str) -> impl DoubleEndedIterator<Item = u32> {
    text.chars().filter_map(|c| c.to_digit(10))
}

/// The check that payment card numbers meet.
fn passes_luhn(text: &str) -> bool {
    let sum: u32 = digits(text)
        .rev()
        .enumerate()
        .map(|(i, digit)| match (i % 2, digit) {
            (0, _) => digit,
            (_, 0..=4) => digit * 2,
            _ => digit * 2 - 9,
        })
        .sum();
    sum > 0 && sum.is_multiple_of(10)
}

/// Area numbers 000, 666, and 900 to 999 are never issued.
fn is_social_security_number(text: &str) -> bool {
    !text.starts_with("000") && !text.starts_with("666") && !text.starts_with('9')
}

/// Leaves out the `git` user of a repository address, and the names of images
/// for dense screens, such as `logo@2x.png`.
fn is_email(text: &str) -> bool {
    let Some((user, domain)) = text.split_once('@') else {
        return false;
    };
    let density = domain
        .split_once('.')
        .and_then(|(label, _)| label.strip_suffix('x'))
        .is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()));
    user != "git" && !density
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(text: &str) -> Vec<FindingKind> {
        scan_personal_data(text).iter().map(|f| f.kind).collect()
    }

    #[test]
    fn every_pattern_compiles() {
        assert!(DETECTORS.iter().all(|(_, pattern, _)| pattern.is_some()));
    }

    #[test]
    fn finds_each_kind_once() {
        for (text, kind) in [
            ("write to ana.lee+x@mail.example.org.", FindingKind::Email),
            ("<mailto:ana@example.com>", FindingKind::Email),
            ("call 212-555-0143.", FindingKind::Telephone),
            ("call (212) 555-0143", FindingKind::Telephone),
            // Never issued, but written as a telephone number.
            ("call (555) 010-0142", FindingKind::Telephone),
            ("call 1 212 555 0143", FindingKind::Telephone),
            ("call +1 212 555 0143", FindingKind::Telephone),
            ("[call](tel:+442079460958)", FindingKind::Telephone),
            ("call +44 20 7946 0958,", FindingKind::Telephone),
            ("SSN 123-45-6789", FindingKind::SocialSecurityNumber),
            ("card 4111111111111111", FindingKind::PaymentCard),
            ("card 4111 1111 1111 1111", FindingKind::PaymentCard),
            ("card 4111-1111-1111-1111", FindingKind::PaymentCard),
            ("card 3782 822463 10005", FindingKind::PaymentCard),
        ] {
            assert_eq!(kinds(text), [kind], "{text}");
        }
    }

    #[test]
    fn leaves_other_numbers_and_names_alone() {
        for text in [
            "000-12-3456 666-12-3456 912-34-5678",
            "4111 1111 1111 1112",
            "0000000000000000",
            "id: 12345678-1234-4234-8234-123456789012",
            "created: 2025-02-01T09:00:00+05:30",
            "2025-02-01 to 2025-03-04, 1,234,567,890",
            "build 2125550143 took 1738400400000 ms",
            "git@github.com:org/repo.git and logo@2x.png",
            "version 3.212.555.0143",
            "a-123-45-6789-b",
        ] {
            assert_eq!(kinds(text), [], "{text}");
        }
    }

    #[test]
    fn reports_the_line_and_never_the_text() {
        let found = scan_personal_data("a\n\nana@example.com\n212-555-0143 and 123-45-6789\n");
        let at: Vec<_> = found.iter().map(|f| (f.line, f.kind)).collect();
        assert_eq!(
            at,
            [
                (3, FindingKind::Email),
                (4, FindingKind::Telephone),
                (4, FindingKind::SocialSecurityNumber),
            ]
        );
    }
}
