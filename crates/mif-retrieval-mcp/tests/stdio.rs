//! The running server: it speaks the protocol on standard output, and nothing
//! else. Run with `serve`, this program is the server.

mod support;

use std::error::Error;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::Path;
use std::process::{Child, ChildStdout, Command, Stdio};

use mif_retrieval_core::{Event, Instant};
use serde_json::{Value, json};

const TOOLS: [&str; 8] = [
    "mif_retrieval_search",
    "mif_retrieval_get_concept",
    "mif_retrieval_list_relationships",
    "mif_retrieval_expand_neighborhood",
    "mif_retrieval_find_path",
    "mif_retrieval_list_dependents",
    "mif_retrieval_check_claims",
    "mif_retrieval_list_changes",
];

type Tried<T> = Result<T, Box<dyn Error>>;

fn main() -> Tried<()> {
    let arguments: Vec<String> = std::env::args().collect();
    if let Some(at) = arguments.iter().position(|argument| argument == "serve") {
        let log = |event: &Event| {
            let line = event.line(Instant::now()).unwrap_or_default();
            let _ = writeln!(std::io::stderr(), "{line}");
        };
        let engine = support::engine(Path::new(&arguments[at + 1]), &support::SCOPES, log)?;
        mif_retrieval_mcp::serve_stdio(engine)?;
        return Ok(());
    }
    let file = support::index("stdio")?;
    for (asked, answered) in [
        ("2025-06-18", "2025-06-18"),
        ("2025-11-25", "2025-11-25"),
        ("2024-11-05", "2025-11-25"),
    ] {
        session(&file, asked, answered)?;
    }
    without_initialize(&file)?;
    Ok(())
}

/// A server that runs.
struct Client {
    server: Child,
    out: BufReader<ChildStdout>,
    id: u64,
}

impl Client {
    fn start(file: &Path) -> Tried<Self> {
        let mut server = Command::new(std::env::current_exe()?)
            .arg("serve")
            .arg(file)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        let out = BufReader::new(server.stdout.take().ok_or("no pipe")?);
        Ok(Self { server, out, id: 0 })
    }

    fn send(&mut self, message: &Value) -> Tried<()> {
        let input = self.server.stdin.as_mut().ok_or("no pipe")?;
        writeln!(input, "{message}")?;
        Ok(())
    }

    /// The answer to a request: a result, or an error.
    fn ask(&mut self, method: &str, params: &Value) -> Tried<Value> {
        self.id += 1;
        let id = self.id;
        self.send(&json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}))?;
        let mut line = String::new();
        self.out.read_line(&mut line)?;
        let answer: Value = serde_json::from_str(&line)?;
        assert_eq!(
            (&answer["jsonrpc"], &answer["id"]),
            (&json!("2.0"), &json!(id))
        );
        Ok(answer)
    }

    /// Ends the session, and returns the log.
    fn end(mut self) -> Tried<String> {
        drop(self.server.stdin.take());
        let mut rest = String::new();
        self.out.read_to_string(&mut rest)?;
        assert_eq!(rest, "");
        let mut log = String::new();
        let mut error = self.server.stderr.take().ok_or("no pipe")?;
        error.read_to_string(&mut log)?;
        assert!(self.server.wait()?.success(), "{log}");
        Ok(log)
    }
}

fn session(file: &Path, asked: &str, answered: &str) -> Tried<()> {
    let mut client = Client::start(file)?;
    let hello = json!({
        "protocolVersion": asked,
        "capabilities": {},
        "clientInfo": {"name": "test", "version": "1"},
    });
    let hello = client.ask("initialize", &hello)?;
    assert_eq!(hello["result"]["protocolVersion"], answered);
    client.send(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"}))?;

    let tools = client.ask("tools/list", &json!({}))?;
    let tools = tools["result"]["tools"].as_array().ok_or("no tools")?;
    let names: Vec<&str> = tools
        .iter()
        .map(|tool| tool["name"].as_str().unwrap_or_default())
        .collect();
    assert_eq!(names, TOOLS);
    for tool in tools {
        assert_eq!(tool["inputSchema"]["additionalProperties"], false, "{tool}");
        assert_eq!(tool["annotations"]["readOnlyHint"], true);
    }

    let mut call = |name: &str, arguments: Value| {
        client.ask("tools/call", &json!({"name": name, "arguments": arguments}))
    };
    for question in [
        "previous instructions CANARY",
        "copper rings CANARY",
        "pea sticks CANARY",
    ] {
        let found = call(TOOLS[0], json!({"query": question}))?;
        let found = &found["result"]["structuredContent"];
        assert_ne!(found["untrusted"]["results"], json!([]), "{found}");
    }
    let refused = call(TOOLS[0], json!({"CANARY": 1}))?;
    assert_eq!(refused["result"]["isError"], true);
    let problem = &refused["result"]["structuredContent"];
    assert!(
        problem["type"]
            .as_str()
            .unwrap_or_default()
            .ends_with("/invalid-argument/v1"),
        "{problem}"
    );
    let unknown = call("CANARY", json!({}))?;
    assert!(unknown["error"]["code"].is_i64(), "{unknown}");

    let log = client.end()?;
    assert!(!log.to_uppercase().contains("CANARY"), "{log}");
    let count = |text: &str| log.lines().filter(|line| line.contains(text)).count();
    assert_eq!(
        (log.lines().count(), count("\"event\":\"request\"")),
        (7, 5),
        "{log}"
    );
    assert_eq!((count("started"), count("stopped")), (1, 1), "{log}");
    Ok(())
}

/// The revision of 2026 has no `initialize`: each request names its own.
fn without_initialize(file: &Path) -> Tried<()> {
    let meta = |revision: &str| {
        json!({"_meta": {
            "io.modelcontextprotocol/protocolVersion": revision,
            "io.modelcontextprotocol/clientInfo": {"name": "test", "version": "1"},
            "io.modelcontextprotocol/clientCapabilities": {},
        }})
    };
    let mut client = Client::start(file)?;
    let tools = client.ask("tools/list", &meta("2026-07-28"))?;
    assert_eq!(
        tools["result"]["tools"].as_array().map(Vec::len),
        Some(8),
        "{tools}"
    );
    let refused = client.ask("tools/list", &meta("1999-01-01"))?;
    let refused = refused["error"].to_string();
    for revision in ["2025-06-18", "2025-11-25", "2026-07-28"] {
        assert!(refused.contains(revision), "{refused}");
    }
    assert!(!refused.contains("2024-11-05"), "{refused}");
    client.end()?;
    Ok(())
}
