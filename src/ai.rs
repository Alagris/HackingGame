use bashkit::{FileSystem, OverlayFs};
use futures_util::StreamExt;
use reqwest::Client;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::thread;
use std::time::Duration;
use tokio::runtime::Runtime;
use tokio::sync::oneshot;

pub const DEFAULT_MODEL: &str = "gpt-oss:20b";
const OLLAMA_URL: &str = "http://127.0.0.1:11434";
const PLANNER_PROMPT: &str = include_str!("prompts/planner.txt");
const EXECUTOR_PROMPT: &str = include_str!("prompts/executor.txt");
const MAX_TOOL_ROUNDS: usize = 8;
const MAX_SEARCH_MATCHES: usize = 100;

#[derive(Debug)]
pub struct ToolResult {
    pub output: String,
    pub machine: String,
}

#[derive(Debug, Clone)]
pub enum GameToolCall {
    Bash {
        command: String,
    },
    ReadFile {
        path: String,
    },
    WriteFile {
        path: String,
        content: String,
    },
    EditFile {
        path: String,
        old_text: String,
        new_text: String,
    },
    SearchFiles {
        path: String,
        query: String,
    },
}

impl GameToolCall {
    pub fn name(&self) -> &'static str {
        match self {
            Self::Bash { .. } => "run_bash",
            Self::ReadFile { .. } => "read_file",
            Self::WriteFile { .. } => "write_file",
            Self::EditFile { .. } => "edit_file",
            Self::SearchFiles { .. } => "search_files",
        }
    }

    pub fn description(&self) -> String {
        match self {
            Self::Bash { command } => command.clone(),
            Self::ReadFile { path } => format!("Read {path}"),
            Self::WriteFile { path, .. } => format!("Write {path}"),
            Self::EditFile { path, .. } => format!("Edit {path}"),
            Self::SearchFiles { path, query } => format!("Search {path} for {query:?}"),
        }
    }
}

#[derive(Debug)]
pub enum AgentEvent {
    Status {
        message: String,
        ready: bool,
    },
    TurnStarted,
    TurnFinished,
    BubbleStarted {
        id: u64,
        agent: &'static str,
        machine: String,
        kind: String,
    },
    BubbleChunk {
        id: u64,
        text: String,
    },
    BubbleFinished {
        id: u64,
    },
    ToolRequest {
        tool: GameToolCall,
        machine: String,
        reply: oneshot::Sender<ToolResult>,
    },
}

enum AgentRequest {
    EnsureAvailable,
    RunTurn {
        machine: String,
        world_state: String,
    },
    Shutdown,
}

pub struct OllamaHarness {
    request_tx: Sender<AgentRequest>,
    event_rx: Receiver<AgentEvent>,
}

impl OllamaHarness {
    pub fn start() -> Self {
        let (request_tx, request_rx) = mpsc::channel();
        let (event_tx, event_rx) = mpsc::channel();
        thread::Builder::new()
            .name("ollama-agent-harness".to_string())
            .spawn(move || worker_loop(request_rx, event_tx))
            .expect("Failed to start Ollama agent worker");

        Self {
            request_tx,
            event_rx,
        }
    }

    pub fn ensure_available(&self) -> Result<(), String> {
        self.request_tx
            .send(AgentRequest::EnsureAvailable)
            .map_err(|error| format!("Ollama worker unavailable: {error}"))
    }

    pub fn run_turn(&self, machine: String, world_state: String) -> Result<(), String> {
        self.request_tx
            .send(AgentRequest::RunTurn {
                machine,
                world_state,
            })
            .map_err(|error| format!("Ollama worker unavailable: {error}"))
    }

    pub fn drain_events(&self) -> Vec<AgentEvent> {
        self.event_rx.try_iter().collect()
    }
}

impl Drop for OllamaHarness {
    fn drop(&mut self) {
        let _ = self.request_tx.send(AgentRequest::Shutdown);
    }
}

fn worker_loop(request_rx: Receiver<AgentRequest>, event_tx: Sender<AgentEvent>) {
    let runtime = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(error) => {
            let _ = event_tx.send(AgentEvent::Status {
                message: format!("Could not start Ollama worker runtime: {error}"),
                ready: false,
            });
            return;
        }
    };
    let client = match Client::builder().timeout(Duration::from_secs(900)).build() {
        Ok(client) => client,
        Err(error) => {
            let _ = event_tx.send(AgentEvent::Status {
                message: format!("Could not initialize Ollama HTTP client: {error}"),
                ready: false,
            });
            return;
        }
    };

    let mut server_process = None;
    let mut next_bubble_id = 1_u64;
    while let Ok(request) = request_rx.recv() {
        match request {
            AgentRequest::EnsureAvailable => {
                let result =
                    runtime.block_on(ensure_ollama(&client, &mut server_process, &event_tx));
                if let Err(message) = result {
                    let _ = event_tx.send(AgentEvent::Status {
                        message,
                        ready: false,
                    });
                }
            }
            AgentRequest::RunTurn {
                machine,
                world_state,
            } => {
                let _ = event_tx.send(AgentEvent::TurnStarted);
                let result = runtime.block_on(run_turn(
                    &client,
                    &mut server_process,
                    &event_tx,
                    &mut next_bubble_id,
                    &machine,
                    &world_state,
                ));
                if let Err(message) = result {
                    let _ = event_tx.send(AgentEvent::Status {
                        message,
                        ready: false,
                    });
                }
                let _ = event_tx.send(AgentEvent::TurnFinished);
            }
            AgentRequest::Shutdown => break,
        }
    }
}

async fn ensure_ollama(
    client: &Client,
    server_process: &mut Option<Child>,
    event_tx: &Sender<AgentEvent>,
) -> Result<(), String> {
    let ready = ollama_is_responding(client).await;
    if !ready {
        let _ = event_tx.send(AgentEvent::Status {
            message: "Starting local Ollama server…".to_string(),
            ready: false,
        });
        *server_process = Some(
            Command::new("ollama")
                .arg("serve")
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .map_err(|error| {
                    format!(
                        "Could not start `ollama serve`: {error}. Install Ollama and make sure `ollama` is on PATH."
                    )
                })?,
        );

        let mut available = false;
        for _ in 0..120 {
            if ollama_is_responding(client).await {
                available = true;
                break;
            }
            if let Some(child) = server_process.as_mut() {
                if child.try_wait().ok().flatten().is_some() {
                    *server_process = None;
                }
            }
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
        if !available {
            return Err("Ollama server did not become ready at 127.0.0.1:11434.".to_string());
        }
    }

    let tags = client
        .get(format!("{OLLAMA_URL}/api/tags"))
        .timeout(Duration::from_secs(5))
        .send()
        .await
        .map_err(|error| format!("Could not query local Ollama models: {error}"))?
        .error_for_status()
        .map_err(|error| format!("Ollama model query failed: {error}"))?
        .json::<serde_json::Value>()
        .await
        .map_err(|error| format!("Could not parse Ollama model list: {error}"))?;

    let model_available = tags
        .get("models")
        .and_then(serde_json::Value::as_array)
        .is_some_and(|models| {
            models.iter().any(|model| {
                model.get("name").and_then(serde_json::Value::as_str) == Some(DEFAULT_MODEL)
                    || model.get("model").and_then(serde_json::Value::as_str) == Some(DEFAULT_MODEL)
            })
        });
    if !model_available {
        return Err(format!(
            "Ollama is running, but `{DEFAULT_MODEL}` is not installed. Run `ollama pull {DEFAULT_MODEL}` to install it."
        ));
    }

    let _ = event_tx.send(AgentEvent::Status {
        message: format!("Ollama ready · {DEFAULT_MODEL}"),
        ready: true,
    });
    Ok(())
}

async fn ollama_is_responding(client: &Client) -> bool {
    client
        .get(format!("{OLLAMA_URL}/api/tags"))
        .timeout(Duration::from_secs(2))
        .send()
        .await
        .is_ok_and(|response| response.status().is_success())
}

async fn run_turn(
    client: &Client,
    server_process: &mut Option<Child>,
    event_tx: &Sender<AgentEvent>,
    next_bubble_id: &mut u64,
    initial_machine: &str,
    world_state: &str,
) -> Result<(), String> {
    ensure_ollama(client, server_process, event_tx).await?;
    let mut machine = initial_machine.to_string();
    let planner_id = take_bubble_id(next_bubble_id);
    start_bubble(event_tx, planner_id, "Planner", &machine, "Plan summary");
    let planner_prompt =
        format!("Current fictional game state:\n{world_state}\n\nPlan one useful next action.");
    let planner_messages = vec![
        json!({"role": "system", "content": PLANNER_PROMPT}),
        json!({"role": "user", "content": planner_prompt}),
    ];
    let plan = match stream_chat(client, event_tx, planner_id, &planner_messages, None, 320).await {
        Ok(response) => response.content,
        Err(error) => {
            finish_bubble(event_tx, planner_id);
            return Err(format!("Planner request failed: {error}"));
        }
    };
    finish_bubble(event_tx, planner_id);

    let executor_prompt = format!(
        "Current fictional game state:\n{world_state}\n\nPlanner's summary:\n{plan}\n\nUse the available game tools to act. If no useful action remains, respond with a concise status and no tool calls."
    );
    let mut messages = vec![
        json!({"role": "system", "content": EXECUTOR_PROMPT}),
        json!({"role": "user", "content": executor_prompt}),
    ];
    let tools = ollama_game_tools();
    for round in 0..MAX_TOOL_ROUNDS {
        let executor_id = take_bubble_id(next_bubble_id);
        start_bubble(
            event_tx,
            executor_id,
            "Executor",
            &machine,
            "Executor response",
        );
        let response =
            match stream_chat(client, event_tx, executor_id, &messages, Some(&tools), 320).await {
                Ok(response) => response,
                Err(error) => {
                    finish_bubble(event_tx, executor_id);
                    return Err(format!("Executor request failed: {error}"));
                }
            };
        finish_bubble(event_tx, executor_id);

        if response.tool_calls.is_empty() {
            return Ok(());
        }
        messages.push(json!({
            "role": "assistant",
            "content": response.content,
            "tool_calls": response.tool_calls
        }));

        for raw_call in response.tool_calls {
            let tool_name = raw_call
                .pointer("/function/name")
                .and_then(Value::as_str)
                .unwrap_or("unknown");
            if !matches!(
                tool_name,
                "run_bash" | "read_file" | "write_file" | "edit_file" | "search_files"
            ) {
                return Err(format!(
                    "Executor requested unsupported game tool `{tool_name}`."
                ));
            }
            let tool = match parse_game_tool(&raw_call) {
                Ok(tool) => tool,
                Err(error) => {
                    let output = format!("Tool call rejected: {error}");
                    send_tool_output_bubble(event_tx, next_bubble_id, &machine, tool_name, &output);
                    messages.push(json!({
                        "role": "tool",
                        "tool_name": tool_name,
                        "content": output
                    }));
                    continue;
                }
            };

            let tool_call_id = take_bubble_id(next_bubble_id);
            let tool_description = tool.description();
            start_bubble(
                event_tx,
                tool_call_id,
                "Executor",
                &machine,
                &format!("Tool call · {}", tool.name()),
            );
            let _ = event_tx.send(AgentEvent::BubbleChunk {
                id: tool_call_id,
                text: tool_description,
            });
            finish_bubble(event_tx, tool_call_id);

            let (reply_tx, reply_rx) = oneshot::channel();
            event_tx
                .send(AgentEvent::ToolRequest {
                    tool: tool.clone(),
                    machine: machine.clone(),
                    reply: reply_tx,
                })
                .map_err(|error| format!("Could not dispatch game tool: {error}"))?;
            let result = tokio::time::timeout(Duration::from_secs(120), reply_rx)
                .await
                .map_err(|_| "Timed out waiting for the game tool to execute.".to_string())?
                .map_err(|_| "Game tool was closed before returning output.".to_string())?;
            machine = result.machine;
            send_tool_output_bubble(
                event_tx,
                next_bubble_id,
                &machine,
                tool.name(),
                &result.output,
            );
            messages.push(json!({
                "role": "tool",
                "tool_name": tool.name(),
                "content": result.output
            }));
        }

        if round + 1 == MAX_TOOL_ROUNDS {
            return Err(format!(
                "Horizon reached the {MAX_TOOL_ROUNDS}-round tool-call limit for this turn."
            ));
        }
    }
    Ok(())
}

async fn stream_chat(
    client: &Client,
    event_tx: &Sender<AgentEvent>,
    bubble_id: u64,
    messages: &[Value],
    tools: Option<&Value>,
    max_tokens: u32,
) -> Result<StreamedResponse, String> {
    let mut body = json!({
        "model": DEFAULT_MODEL,
        "messages": messages,
        "stream": true,
        "options": {"num_predict": max_tokens}
    });
    if let Some(tools) = tools {
        body["tools"] = tools.clone();
    }
    let response = client
        .post(format!("{OLLAMA_URL}/api/chat"))
        .json(&body)
        .send()
        .await
        .map_err(|error| error.to_string())?
        .error_for_status()
        .map_err(|error| error.to_string())?;

    let mut stream = response.bytes_stream();
    let mut pending = Vec::new();
    let mut output = String::new();
    let mut tool_calls = Vec::new();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|error| error.to_string())?;
        pending.extend_from_slice(&chunk);
        while let Some(newline) = pending.iter().position(|byte| *byte == b'\n') {
            let line = pending.drain(..=newline).collect::<Vec<_>>();
            append_stream_line(&line, event_tx, bubble_id, &mut output, &mut tool_calls)?;
        }
    }
    if !pending.is_empty() {
        append_stream_line(&pending, event_tx, bubble_id, &mut output, &mut tool_calls)?;
    }
    Ok(StreamedResponse {
        content: output,
        tool_calls,
    })
}

struct StreamedResponse {
    content: String,
    tool_calls: Vec<Value>,
}

fn append_stream_line(
    bytes: &[u8],
    event_tx: &Sender<AgentEvent>,
    bubble_id: u64,
    output: &mut String,
    tool_calls: &mut Vec<Value>,
) -> Result<(), String> {
    let value = serde_json::from_slice::<Value>(bytes)
        .map_err(|error| format!("Invalid Ollama stream response: {error}"))?;
    if let Some(error) = value.get("error").and_then(Value::as_str) {
        return Err(error.to_string());
    }
    if let Some(content) = value.pointer("/message/content").and_then(Value::as_str) {
        if !content.is_empty() {
            output.push_str(content);
            event_tx
                .send(AgentEvent::BubbleChunk {
                    id: bubble_id,
                    text: content.to_string(),
                })
                .map_err(|error| format!("Agent activity panel closed: {error}"))?;
        }
    }
    if let Some(calls) = value
        .pointer("/message/tool_calls")
        .and_then(Value::as_array)
    {
        *tool_calls = calls.clone();
    }
    Ok(())
}

fn ollama_game_tools() -> Value {
    json!([
        {
            "type": "function",
            "function": {
                "name": "run_bash",
                "description": "Run any command or compound command in the current simulated game Bash shell.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "command": {"type": "string", "description": "The Bash command line."}
                    },
                    "required": ["command"]
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "read_file",
                "description": "Read a UTF-8 text file from the current machine's virtual filesystem.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "path": {"type": "string", "description": "Absolute virtual path, such as /var/log/auth.log."}
                    },
                    "required": ["path"]
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "write_file",
                "description": "Create or overwrite a UTF-8 text file in the current machine's virtual filesystem.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "path": {"type": "string", "description": "Absolute virtual path."},
                        "content": {"type": "string", "description": "Complete new file contents."}
                    },
                    "required": ["path", "content"]
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "edit_file",
                "description": "Replace one exact text occurrence in a file in the current machine's virtual filesystem.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "path": {"type": "string", "description": "Absolute virtual path."},
                        "old_text": {"type": "string", "description": "Unique exact text to replace."},
                        "new_text": {"type": "string", "description": "Replacement text."}
                    },
                    "required": ["path", "old_text", "new_text"]
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "search_files",
                "description": "Search text files under a virtual filesystem path and return matching lines.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "path": {"type": "string", "description": "Absolute virtual file or directory path."},
                        "query": {"type": "string", "description": "Case-sensitive text to find."}
                    },
                    "required": ["path", "query"]
                }
            }
        }
    ])
}

fn parse_game_tool(call: &Value) -> Result<GameToolCall, String> {
    let name = call
        .pointer("/function/name")
        .and_then(Value::as_str)
        .ok_or_else(|| "Missing function name".to_string())?;
    let arguments = call
        .pointer("/function/arguments")
        .ok_or_else(|| "Missing function arguments".to_string())?;
    let arguments = if let Some(arguments) = arguments.as_str() {
        serde_json::from_str::<Value>(arguments)
            .map_err(|error| format!("Invalid function arguments: {error}"))?
    } else {
        arguments.clone()
    };
    let string_argument = |key: &str| {
        arguments
            .get(key)
            .and_then(Value::as_str)
            .map(str::to_string)
            .ok_or_else(|| format!("Missing string argument `{key}`"))
    };

    match name {
        "run_bash" => {
            let command = string_argument("command")?;
            if command.trim().is_empty() {
                return Err("Bash command must not be empty".to_string());
            }
            Ok(GameToolCall::Bash { command })
        }
        "read_file" => Ok(GameToolCall::ReadFile {
            path: string_argument("path")?,
        }),
        "write_file" => Ok(GameToolCall::WriteFile {
            path: string_argument("path")?,
            content: string_argument("content")?,
        }),
        "edit_file" => Ok(GameToolCall::EditFile {
            path: string_argument("path")?,
            old_text: string_argument("old_text")?,
            new_text: string_argument("new_text")?,
        }),
        "search_files" => Ok(GameToolCall::SearchFiles {
            path: string_argument("path")?,
            query: string_argument("query")?,
        }),
        _ => Err(format!("Unknown game tool `{name}`")),
    }
}

fn send_tool_output_bubble(
    event_tx: &Sender<AgentEvent>,
    next_bubble_id: &mut u64,
    machine: &str,
    tool_name: &str,
    output: &str,
) {
    let output_id = take_bubble_id(next_bubble_id);
    start_bubble(
        event_tx,
        output_id,
        "Executor",
        machine,
        &format!("Tool output · {tool_name}"),
    );
    let text = if output.trim().is_empty() {
        "(tool completed with no output)"
    } else {
        output
    };
    let _ = event_tx.send(AgentEvent::BubbleChunk {
        id: output_id,
        text: text.to_string(),
    });
    finish_bubble(event_tx, output_id);
}

pub fn execute_virtual_fs_tool(
    tool: &GameToolCall,
    fs: &Arc<OverlayFs>,
    runtime: &Runtime,
) -> Result<String, String> {
    match tool {
        GameToolCall::ReadFile { path } => {
            let bytes = runtime
                .block_on(fs.read_file(Path::new(path)))
                .map_err(|error| format!("Could not read virtual file {path}: {error}"))?;
            Ok(String::from_utf8_lossy(&bytes).into_owned())
        }
        GameToolCall::WriteFile { path, content } => {
            runtime
                .block_on(fs.write_file(Path::new(path), content.as_bytes()))
                .map_err(|error| format!("Could not write virtual file {path}: {error}"))?;
            Ok(format!("Wrote {} bytes to {path}.", content.len()))
        }
        GameToolCall::EditFile {
            path,
            old_text,
            new_text,
        } => {
            if old_text.is_empty() {
                return Err("The exact text to replace must not be empty.".to_string());
            }
            let bytes = runtime
                .block_on(fs.read_file(Path::new(path)))
                .map_err(|error| format!("Could not read virtual file {path}: {error}"))?;
            let original = String::from_utf8(bytes)
                .map_err(|error| format!("Virtual file {path} is not valid UTF-8: {error}"))?;
            let occurrences = original.match_indices(old_text).count();
            if occurrences != 1 {
                return Err(format!(
                    "Expected exactly one occurrence of the requested text in {path}, found {occurrences}."
                ));
            }
            let edited = original.replacen(old_text, new_text, 1);
            runtime
                .block_on(fs.write_file(Path::new(path), edited.as_bytes()))
                .map_err(|error| format!("Could not update virtual file {path}: {error}"))?;
            Ok(format!("Updated {path}."))
        }
        GameToolCall::SearchFiles { path, query } => {
            if query.is_empty() {
                return Err("Search query must not be empty.".to_string());
            }
            search_virtual_files(fs, runtime, path, query)
        }
        GameToolCall::Bash { .. } => {
            Err("Bash calls are handled by the simulated shell.".to_string())
        }
    }
}

fn search_virtual_files(
    fs: &Arc<OverlayFs>,
    runtime: &Runtime,
    root_path: &str,
    query: &str,
) -> Result<String, String> {
    let root = PathBuf::from(root_path);
    let metadata = runtime
        .block_on(fs.stat(&root))
        .map_err(|error| format!("Could not inspect virtual path {root_path}: {error}"))?;
    let mut pending = Vec::new();
    if metadata.file_type.is_dir() {
        pending.push(root);
    } else if metadata.file_type.is_file() {
        pending.push(root);
    } else {
        return Err(format!(
            "Virtual path {root_path} is not a regular file or directory."
        ));
    }

    let mut matches = Vec::new();
    while let Some(path) = pending.pop() {
        let metadata = runtime.block_on(fs.stat(&path)).map_err(|error| {
            format!(
                "Could not inspect virtual path {}: {error}",
                virtual_path_label(&path)
            )
        })?;
        if metadata.file_type.is_dir() {
            let entries = runtime.block_on(fs.read_dir(&path)).map_err(|error| {
                format!(
                    "Could not list virtual directory {}: {error}",
                    virtual_path_label(&path)
                )
            })?;
            for entry in entries {
                let child = path.join(entry.name);
                if entry.metadata.file_type.is_dir() || entry.metadata.file_type.is_file() {
                    pending.push(child);
                }
            }
            continue;
        }
        if !metadata.file_type.is_file() {
            continue;
        }
        let bytes = runtime.block_on(fs.read_file(&path)).map_err(|error| {
            format!(
                "Could not read virtual file {}: {error}",
                virtual_path_label(&path)
            )
        })?;
        let contents = String::from_utf8_lossy(&bytes);
        for (line_number, line) in contents.lines().enumerate() {
            if line.contains(query) {
                matches.push(format!(
                    "{}:{}: {}",
                    virtual_path_label(&path),
                    line_number + 1,
                    line
                ));
                if matches.len() >= MAX_SEARCH_MATCHES {
                    matches.push(format!(
                        "Search results capped at {MAX_SEARCH_MATCHES} matching lines."
                    ));
                    return Ok(matches.join("\n"));
                }
            }
        }
    }

    if matches.is_empty() {
        Ok(format!("No matches found for {query:?} under {root_path}."))
    } else {
        Ok(matches.join("\n"))
    }
}

fn virtual_path_label(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

fn take_bubble_id(next_id: &mut u64) -> u64 {
    let id = *next_id;
    *next_id = next_id.wrapping_add(1);
    id
}

fn start_bubble(
    event_tx: &Sender<AgentEvent>,
    id: u64,
    agent: &'static str,
    machine: &str,
    kind: &str,
) {
    let _ = event_tx.send(AgentEvent::BubbleStarted {
        id,
        agent,
        machine: machine.to_string(),
        kind: kind.to_string(),
    });
}

fn finish_bubble(event_tx: &Sender<AgentEvent>, id: u64) {
    let _ = event_tx.send(AgentEvent::BubbleFinished { id });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::exploits::exploit_db::DifficultyLevel;
    use crate::ip::TARGET_NODES;
    use crate::node::Node;
    use crate::world_seed::WorldSeed;

    #[test]
    fn ollama_bash_tool_accepts_compound_shell_lines() {
        let tool = parse_game_tool(&json!({
            "function": {
                "name": "run_bash",
                "arguments": {
                    "command": "for host in alpha beta; do whois \"$host\"; done"
                }
            }
        }))
        .unwrap();

        assert!(matches!(
            tool,
            GameToolCall::Bash { command }
                if command == "for host in alpha beta; do whois \"$host\"; done"
        ));
    }

    #[test]
    fn file_tools_edit_read_and_search_only_the_virtual_filesystem() {
        let runtime = Runtime::new().unwrap();
        let seed = WorldSeed::generate(DifficultyLevel::Easy);
        let node = Node::new(&TARGET_NODES[0], &runtime, seed.key_for(&TARGET_NODES[0]));
        runtime
            .block_on(
                node.fs
                    .write_file(Path::new("/var/log/game.log"), b"status=old\n"),
            )
            .unwrap();

        execute_virtual_fs_tool(
            &GameToolCall::EditFile {
                path: "/var/log/game.log".to_string(),
                old_text: "status=old".to_string(),
                new_text: "status=updated".to_string(),
            },
            &node.fs,
            &runtime,
        )
        .unwrap();
        let contents = execute_virtual_fs_tool(
            &GameToolCall::ReadFile {
                path: "/var/log/game.log".to_string(),
            },
            &node.fs,
            &runtime,
        )
        .unwrap();
        let matches = execute_virtual_fs_tool(
            &GameToolCall::SearchFiles {
                path: "/var/log".to_string(),
                query: "status=updated".to_string(),
            },
            &node.fs,
            &runtime,
        )
        .unwrap();

        assert_eq!(contents, "status=updated\n");
        assert!(matches.contains("/var/log/game.log:1: status=updated"));
    }
}
