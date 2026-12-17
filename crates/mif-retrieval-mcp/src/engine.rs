//! Answering a call.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::time::Instant as Clock;

use mif_problem::ToProblem;
use mif_retrieval_core::{
    DocId, Event, EventId, Instant, Outcome, Principal, ProblemType, Stage, StageResult,
    StageTimes, kebab, milliseconds,
};
use mif_retrieval_graph::Graph;
use mif_retrieval_models::Embedder;
use mif_retrieval_pipeline::{Reranking, Searcher};
use mif_retrieval_store::{DocRows, Index};
use serde_json::{Map, Value, json};

use crate::answer::Answer;
use crate::envelope::Name;
use crate::error::not_reranked;
use crate::tool::Tool;
use crate::{Refusal, ToolError};

/// Writes an event to the log.
type Log = Box<dyn Fn(&Event) + Send + Sync>;

/// What a server needs.
pub struct Settings {
    /// The index file.
    pub file: PathBuf,
    /// Who asks.
    pub who: Principal,
    /// The model that the index was built with.
    pub embedder: Box<dyn Embedder>,
    /// The reranking, if any, or why it cannot be had; the answers then come
    /// without it.
    pub reranking: Result<Option<Reranking>, String>,
    /// Where events go.
    pub log: Log,
}

/// Answers the tools from an index.
pub struct Engine {
    pub(crate) settings: Settings,
}

/// The work on one call.
pub struct Work {
    /// The index, as it was when the call came.
    pub index: Index,
    /// How long each stage took.
    pub stages: StageTimes,
    /// Whether the answer is without the reranker that it should have.
    pub not_reranked: bool,
    /// The stage that failed.
    failed: Option<Stage>,
}

impl Work {
    /// Runs `work` as a part of `stage`.
    pub fn step<T, E: Into<ToolError>>(
        &mut self,
        stage: Stage,
        work: impl FnOnce(&Index) -> Result<T, E>,
    ) -> Result<T, ToolError> {
        let Self { index, stages, .. } = self;
        let done = stages.time(stage, || work(index));
        done.map_err(|error| {
            self.failed = Some(stage);
            error.into()
        })
    }
}

impl Engine {
    /// An engine for the index that `settings` names.
    ///
    /// # Errors
    ///
    /// Fails when the index cannot be read or was built with another model.
    pub fn new(settings: Settings) -> Result<Self, ToolError> {
        let index = Index::open_read_only(&settings.file)?;
        Searcher::new(&index, settings.embedder.as_ref())?;
        Ok(Self { settings })
    }

    /// When the index was built.
    pub(crate) fn version(&self) -> Option<Instant> {
        let index = Index::open_read_only(&self.settings.file).ok()?;
        index.index_meta().ok()?.built_at
    }

    pub(crate) fn log(&self, event: &Event) {
        (self.settings.log)(event);
    }

    /// Answers a call of the tool that clients call `tool`, and logs it.
    ///
    /// # Errors
    ///
    /// Returns the problem to show to the client.
    pub fn call(&self, tool: &str, arguments: Map<String, Value>) -> Result<Value, Refusal> {
        let request_id = EventId::new();
        let started = Clock::now();
        let mut report = Report::default();
        let known = Tool::named(tool);
        let answer = known
            .ok_or_else(|| ToolError::Argument(format!("there is no tool '{tool}'")))
            .and_then(|tool| self.guarded(tool, arguments, &mut report));
        let results = answer.as_ref().map_or(0, |answer| answer.results);
        let answer = answer.map_err(|error| refusal(&error, &report));
        if report.not_reranked {
            self.log(&Event::Stage {
                request_id,
                stage: Stage::Rerank,
                result: StageResult::Fallback,
                problem_type: ProblemType::from(&not_reranked()),
            });
        }
        let outcome = match &answer {
            Ok(_) => Outcome::Ok,
            Err(refusal) => Outcome::Failed(ProblemType::from(refusal.problem.as_ref())),
        };
        if let Err(Refusal {
            stage: Some(stage),
            problem,
            ..
        }) = &answer
        {
            self.log(&Event::Stage {
                request_id,
                stage: *stage,
                result: StageResult::Failed,
                problem_type: ProblemType::from(problem.as_ref()),
            });
        }
        self.log(&Event::Request {
            request_id,
            tool: known.map_or("unknown", Tool::name),
            outcome,
            duration_ms: milliseconds(started.elapsed()),
            stages: report.stages,
            results,
            index_version: report.index_version,
        });
        answer.map(|answer| Value::Object(answer.body))
    }

    /// Runs `tool`. A panic, whose place the log has, fails this call alone.
    fn guarded(
        &self,
        tool: Tool,
        arguments: Map<String, Value>,
        report: &mut Report,
    ) -> Result<Answer, ToolError> {
        let run = AssertUnwindSafe(|| self.run(tool, arguments, report));
        catch_unwind(run).unwrap_or(Err(ToolError::Internal))
    }

    fn run(
        &self,
        tool: Tool,
        arguments: Map<String, Value>,
        report: &mut Report,
    ) -> Result<Answer, ToolError> {
        let index = Index::open_read_only(&self.settings.file)?;
        report.index_version = index.index_meta()?.built_at;
        let mut work = Work {
            index,
            stages: StageTimes::default(),
            not_reranked: false,
            failed: None,
        };
        let now = Instant::now();
        let answer = match tool {
            Tool::Search => self.search(arguments, now, &mut work),
            Tool::GetConcept => self.concept(arguments, now, &mut work),
            Tool::ListRelationships => self.relationships(arguments, now, &mut work),
            Tool::ExpandNeighborhood => self.neighborhood(arguments, now, &mut work),
            Tool::FindPath => self.paths(arguments, now, &mut work),
            Tool::ListDependents => self.dependents(arguments, now, &mut work),
            Tool::CheckClaims => self.claims(arguments, &mut work),
            Tool::ListChanges => self.changes(arguments, now, &mut work),
        };
        report.stages = work.stages;
        report.not_reranked = work.not_reranked;
        report.failed = work.failed;
        answer
    }

    /// The graph at `at`.
    pub(crate) fn graph(&self, work: &mut Work, at: Instant) -> Result<Graph, ToolError> {
        let who = &self.settings.who;
        work.step(Stage::Graph, |index| Graph::load(index, who, at))
    }

    /// All that the index holds of the document `id`, but for its edges.
    pub(crate) fn rows(&self, work: &mut Work, id: &DocId) -> Result<Option<DocRows>, ToolError> {
        let who = &self.settings.who;
        work.step(Stage::Assemble, |index| index.rows(id, who))
    }
}

/// What the log says of a call.
#[derive(Default)]
struct Report {
    stages: StageTimes,
    not_reranked: bool,
    failed: Option<Stage>,
    index_version: Option<Instant>,
}

fn refusal(error: &ToolError, report: &Report) -> Refusal {
    let names = |list: &[String]| -> Vec<Name> { list.iter().map(|n| Name(n.clone())).collect() };
    let untrusted = match error {
        ToolError::UnknownType { known, .. } => Some(json!({"types": names(known)})),
        ToolError::NoSection { headings, .. } => Some(json!({"headings": names(headings)})),
        _ => None,
    };
    let stage = match error {
        ToolError::Pipeline(error) => Some(error.stage()),
        // A query that cannot be answered is no failure of a stage.
        ToolError::Graph(error) if !matches!(error, mif_retrieval_graph::GraphError::Store(_)) => {
            None
        },
        _ => report.failed,
    };
    Refusal {
        problem: Box::new(error.to_problem()),
        untrusted,
        stage,
    }
}

/// The document of `graph` that `name` names: its identifier, its path, or its
/// whole title.
pub fn resolve(graph: &Graph, name: &str) -> Result<DocId, ToolError> {
    let name = name.trim();
    if let Ok(id) = name.parse::<DocId>()
        && graph.doc(&id).is_some()
    {
        return Ok(id);
    }
    let path = name.trim_start_matches('/');
    let at_path = graph.docs().find(|doc| {
        let source = doc.source.as_str();
        source == path || source.strip_suffix(".md") == Some(path)
    });
    if let Some(doc) = at_path {
        return Ok(doc.id.clone());
    }
    let title = name.to_lowercase();
    let titled = graph
        .docs()
        .filter(|doc| doc.name().trim().to_lowercase() == title);
    let mut ids: Vec<DocId> = titled.map(|doc| doc.id.clone()).collect();
    match ids.len() {
        0 => Err(ToolError::NoConcept(name.to_string())),
        1 => Ok(ids.remove(0)),
        _ => Err(ToolError::Ambiguous {
            title: name.to_string(),
            ids,
        }),
    }
}

/// Fails unless every one of `types` is a relationship type in use.
pub fn known_types<'t>(
    graph: &Graph,
    types: impl IntoIterator<Item = &'t String>,
) -> Result<(), ToolError> {
    let known = graph.types();
    let unknown = types
        .into_iter()
        .find(|edge_type| !known.contains(kebab(edge_type).as_str()));
    unknown.map_or(Ok(()), |edge_type| {
        Err(ToolError::UnknownType {
            edge_type: edge_type.clone(),
            known: known.iter().map(ToString::to_string).collect(),
        })
    })
}
