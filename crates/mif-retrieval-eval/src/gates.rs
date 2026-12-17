//! The gates that hold a run to a fixed threshold (design, "Gates"). The one
//! that holds it to its baseline is [`crate::Baseline::check`].

use serde::Serialize;

use crate::gold::{GoldItem, QuestionType};
use crate::report::{ArmScores, BuildCost, Comparison, Latency};
use crate::stats::{count, mean};

/// The arm that answers by default, which the gates hold.
const ARM: &str = "pipeline";
/// The arm of phase 0 that it replaces.
const BEFORE: &str = "hybrid";
/// The most a question type may lose to [`BEFORE`] on the fixture.
const MOST_LOST: f64 = 0.01;
/// The least evidence recall over the assembled context.
const EVIDENCE: f64 = 0.8;
/// The most milliseconds of the 95th percentile of warm latency.
const LATENCY: f64 = 800.0;
/// The most seconds to index 1,000 documents: 20 minutes for 10,000.
const BUILD: f64 = 120.0;
/// What the new index must add to single-hop recall@10, and how surely.
const UPGRADE: (f64, f64) = (0.02, 0.05);

/// Which gates to hold a run to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum GateSet {
    /// Those of `just check`, on the fixture.
    Fast,
    /// Those of every full run.
    Full,
    /// Those of a full run and the upgrade to the new index.
    Phase1,
}

/// What a run measured.
pub struct Measured<'a> {
    /// The questions.
    pub items: &'a [GoldItem],
    /// The scores.
    pub scores: &'a ArmScores,
    /// The comparisons.
    pub comparisons: &'a [Comparison],
    /// The latencies, when measured.
    pub latency: &'a [Latency],
    /// What building the index took, when measured.
    pub build: Option<&'a BuildCost>,
}

impl GateSet {
    /// The gates that passed and those that failed, each with what was
    /// measured. One whose measurement is missing has failed.
    pub fn check(self, run: &Measured<'_>) -> (Vec<String>, Vec<String>) {
        let mut gates = vec![run.leakage()];
        match self {
            Self::Fast => gates.extend(run.losses()),
            Self::Full | Self::Phase1 => gates.extend([run.evidence(), run.warm(), run.built()]),
        }
        if self == Self::Phase1 {
            gates.push(run.upgrade());
        }
        let (passed, failed): (Vec<_>, Vec<_>) = gates.into_iter().partition(|(ok, _)| *ok);
        let lines = |gates: Vec<(bool, String)>| gates.into_iter().map(|(_, line)| line).collect();
        (lines(passed), lines(failed))
    }
}

impl Measured<'_> {
    /// The metric of every question that has it.
    fn values(&self, metric: &str) -> Vec<f64> {
        let by_item = self
            .scores
            .get(ARM)
            .into_iter()
            .flat_map(|arm| arm.values());
        by_item
            .filter_map(|scores| scores.get(metric).copied())
            .collect()
    }

    fn leakage(&self) -> (bool, String) {
        let values = self.values("leakage@50");
        let leaked = values.iter().filter(|value| **value > 0.0).count();
        (
            !values.is_empty() && leaked == 0,
            format!(
                "forbidden documents returned for {leaked} of {} questions (0)",
                values.len()
            ),
        )
    }

    fn evidence(&self) -> (bool, String) {
        let values = self.values("evidence-recall");
        let recall = mean(&values);
        (
            !values.is_empty() && recall >= EVIDENCE,
            format!(
                "evidence recall {recall:.3} over {} questions (at least {EVIDENCE})",
                values.len()
            ),
        )
    }

    fn warm(&self) -> (bool, String) {
        let latency = self.latency.iter().find(|latency| latency.arm == ARM);
        latency.map_or_else(
            || (false, "warm latency was not measured".to_string()),
            |l| {
                let line = format!("warm p95 {:.0} ms (at most {LATENCY:.0} ms)", l.warm_p95);
                (l.warm_p95 <= LATENCY, line)
            },
        )
    }

    fn built(&self) -> (bool, String) {
        self.build.map_or_else(
            || (false, "building the index was not measured".to_string()),
            |build| {
                let seconds = build.seconds_per_1000;
                let line = format!(
                    "index built in {seconds:.0} s per 1,000 documents (at most {BUILD:.0} s)"
                );
                (seconds <= BUILD, line)
            },
        )
    }

    fn against_before(&self) -> impl Iterator<Item = &Comparison> {
        let comparisons = self.comparisons.iter();
        comparisons.filter(|c| c.arm == ARM && c.against == BEFORE && c.split.is_none())
    }

    /// No question type loses more than a point to the arm of phase 0.
    fn losses(&self) -> Vec<(bool, String)> {
        let types: std::collections::BTreeSet<QuestionType> =
            self.items.iter().map(|item| item.question_type).collect();
        let change = |question_type: QuestionType| {
            let found = self
                .against_before()
                .find(|c| c.question_type == question_type);
            found.map_or_else(
                || {
                    (
                        false,
                        format!("{question_type:?}: not compared with {BEFORE}"),
                    )
                },
                |c| {
                    let line = format!(
                        "{question_type:?} {} {:+.3} from {BEFORE} (at least -{MOST_LOST})",
                        c.metric, c.difference.mean
                    );
                    (c.difference.mean >= -MOST_LOST, line)
                },
            )
        };
        types.into_iter().map(change).collect()
    }

    fn upgrade(&self) -> (bool, String) {
        let (least, alpha) = UPGRADE;
        let mut found = self.against_before();
        found.find(|c| c.question_type == QuestionType::SingleHop).map_or_else(
            || (false, format!("single-hop: not compared with {BEFORE}")),
            |c| {
                let line = format!(
                    "single-hop {} {:+.3} from {BEFORE}, {} better and {} worse of {}, p = {:.3} \
                     (at least +{least}, p < {alpha})",
                    c.metric,
                    c.difference.mean,
                    c.wins,
                    c.losses,
                    count(self.items.iter().filter(|i| i.question_type == QuestionType::SingleHop).count()),
                    c.p
                );
                (c.difference.mean >= least && c.p < alpha, line)
            },
        )
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::stats::Interval;

    fn comparison(question_type: QuestionType, mean: f64, p: f64) -> Comparison {
        Comparison {
            arm: ARM.to_string(),
            against: BEFORE.to_string(),
            question_type,
            split: None,
            metric: question_type.primary_metric().to_string(),
            difference: Interval {
                mean,
                low: mean,
                high: mean,
            },
            wins: 9,
            losses: 1,
            p,
            p_adjusted: 1.0,
        }
    }

    fn scores(leakage: f64, evidence: f64) -> ArmScores {
        let scores = [("leakage@50", leakage), ("evidence-recall", evidence)];
        let scores = scores.map(|(name, value)| (name.to_string(), value)).into();
        [(ARM.to_string(), BTreeMap::from([("q".to_string(), scores)]))].into()
    }

    fn latency(warm_p95: f64) -> Latency {
        Latency {
            arm: ARM.to_string(),
            questions: 1,
            warm_p50: 1.0,
            warm_p95,
            cold_p50: 1.0,
            cold_p95: 1.0,
            stages: BTreeMap::new(),
        }
    }

    const fn build(seconds_per_1000: f64) -> BuildCost {
        BuildCost {
            documents: 1,
            passages: 1,
            seconds_per_1000,
            mebibytes_per_1000: 1.0,
        }
    }

    #[test]
    fn every_threshold_fails_just_past_it() {
        let failed = |scores: ArmScores, change: (f64, f64), p95: f64, seconds: f64| {
            let run = Measured {
                items: &[],
                scores: &scores,
                comparisons: &[comparison(QuestionType::SingleHop, change.0, change.1)],
                latency: &[latency(p95)],
                build: Some(&build(seconds)),
            };
            GateSet::Phase1.check(&run).1.len()
        };
        let good = (0.02, 0.049);
        assert_eq!(failed(scores(0.0, 0.8), good, 800.0, 120.0), 0);
        assert_eq!(failed(scores(1.0, 0.8), good, 800.0, 120.0), 1);
        assert_eq!(failed(scores(0.0, 0.79), good, 800.0, 120.0), 1);
        assert_eq!(failed(scores(0.0, 0.8), (0.019, 0.01), 800.0, 120.0), 1);
        assert_eq!(failed(scores(0.0, 0.8), (0.03, 0.05), 800.0, 120.0), 1);
        assert_eq!(failed(scores(0.0, 0.8), good, 801.0, 120.0), 1);
        assert_eq!(failed(scores(0.0, 0.8), good, 800.0, 121.0), 1);
    }

    #[test]
    fn a_question_type_may_not_lose_more_than_a_point() {
        let line = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../eval/gold/fixture.jsonl"),
        );
        let item: GoldItem = serde_json::from_str(line.unwrap().lines().next().unwrap()).unwrap();
        let lost = |mean: f64, question_type: QuestionType| {
            let run = Measured {
                items: std::slice::from_ref(&item),
                scores: &scores(0.0, 0.0),
                comparisons: &[comparison(question_type, mean, 1.0)],
                latency: &[],
                build: None,
            };
            GateSet::Fast.check(&run).1.len()
        };
        assert_eq!(lost(-0.01, item.question_type), 0);
        assert_eq!(lost(-0.011, item.question_type), 1);
        // Its own type was not compared.
        assert_eq!(lost(0.0, QuestionType::Abstain), 1);
    }

    #[test]
    fn what_was_not_measured_has_failed() {
        let run = Measured {
            items: &[],
            scores: &ArmScores::new(),
            comparisons: &[],
            latency: &[],
            build: None,
        };
        let (passed, failed) = GateSet::Phase1.check(&run);
        assert_eq!((passed.len(), failed.len()), (0, 5));
    }
}
