//! Diagnostics log for gateway and Codex problems.
//!
//! Records what the portal sent to the TTA gateway and exactly what came back
//! (status, headers, error text, token usage, how a streamed reply ended), plus
//! Codex's own error output. Sign-in and grant tokens are never written. The
//! log stays on this PC, in the portal's private storage folder.

use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Instant;

const MAX_LOG: u64 = 4 * 1024 * 1024;
const KEEP_REQUESTS: usize = 12;
static LOCK: Mutex<()> = Mutex::new(());

/// The folder that holds the log and the saved failed requests.
pub(crate) fn folder() -> Option<PathBuf> {
    let root = crate::identity::storage_root().ok()?.join("diagnostics");
    crate::identity::private_dir(&root).ok()?;
    Some(root)
}

fn stamp() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |time| time.as_secs());
    // UTC time of day plus the Unix time, so lines sort and match other logs.
    format!("{:02}:{:02}:{:02}Z {}", secs / 3600 % 24, secs / 60 % 60, secs % 60, secs)
}

/// Removes anything that looks like a bearer or grant token.
pub(crate) fn scrub(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for word in text.split_inclusive(|c: char| c.is_whitespace() || c == '"' || c == ',') {
        let core = word.trim_end_matches(|c: char| c.is_whitespace() || c == '"' || c == ',');
        if core.starts_with("ct183_") || (core.len() >= 40 && core.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')) {
            out.push_str("[hidden]");
            out.push_str(&word[core.len()..]);
        } else {
            out.push_str(word);
        }
    }
    out
}

/// Adds one line to the log.
pub(crate) fn log(line: &str) {
    let Some(dir) = folder() else { return };
    let _guard = LOCK.lock();
    let path = dir.join("portal-diagnostics.log");
    if std::fs::metadata(&path).is_ok_and(|meta| meta.len() > MAX_LOG) {
        let _ = std::fs::rename(&path, dir.join("portal-diagnostics.old.log"));
    }
    if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(&path) {
        let clean: String = scrub(line).chars().filter(|c| *c != '\r').collect();
        let _ = writeln!(file, "{} {}", stamp(), clean.replace('\n', "\n    "));
    }
}

/// Keeps a copy of a request the gateway refused, so it can be inspected later.
pub(crate) fn save_request(id: u64, body: &[u8]) -> Option<String> {
    let dir = folder()?;
    let _guard = LOCK.lock();
    let name = format!("request-{}-{id}.json", std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH).map_or(0, |time| time.as_secs()));
    std::fs::write(dir.join(&name), scrub(&String::from_utf8_lossy(body))).ok()?;
    let mut saved: Vec<_> = std::fs::read_dir(&dir).ok()?.flatten()
        .filter(|entry| entry.file_name().to_string_lossy().starts_with("request-"))
        .map(|entry| entry.path()).collect();
    saved.sort();
    for old in saved.iter().take(saved.len().saturating_sub(KEEP_REQUESTS)) {
        let _ = std::fs::remove_file(old);
    }
    Some(name)
}

/// A short description of a Responses request body: sizes only, no content.
pub(crate) fn describe_request(body: &[u8]) -> String {
    let Ok(packet) = serde_json::from_slice::<serde_json::Value>(body) else {
        return format!("{} bytes (not JSON)", body.len());
    };
    let input = packet["input"].as_array();
    let tools = packet["tools"].as_array();
    let mut kinds = std::collections::BTreeMap::<String, usize>::new();
    for item in input.into_iter().flatten() {
        let kind = item["type"].as_str().unwrap_or("?");
        let role = item["role"].as_str().map(|role| format!("/{role}")).unwrap_or_default();
        *kinds.entry(format!("{kind}{role}")).or_default() += 1;
    }
    let tool_names: Vec<_> = tools.into_iter().flatten()
        .map(|tool| tool["name"].as_str().or(tool["type"].as_str()).unwrap_or("?").to_owned()).collect();
    format!(
        "{} bytes, model={}, input items={} {:?}, tools={} {:?}, tools bytes={}, max_output_tokens={}, stream={}",
        body.len(),
        packet["model"].as_str().unwrap_or("?"),
        input.map_or(0, Vec::len),
        kinds,
        tool_names.len(),
        tool_names,
        tools.map_or(0, |tools| serde_json::to_string(tools).map_or(0, |text| text.len())),
        packet["max_output_tokens"],
        packet["stream"],
    )
}

/// Passes a streamed reply through unchanged while noting how it ended.
pub(crate) struct StreamLog<R> {
    inner: R,
    id: u64,
    started: Instant,
    line: Vec<u8>,
    bytes: usize,
    events: std::collections::BTreeMap<String, usize>,
    ending: Vec<String>,
}

impl<R> StreamLog<R> {
    pub(crate) fn new(inner: R, id: u64, started: Instant) -> Self {
        Self { inner, id, started, line: Vec::new(), bytes: 0, events: Default::default(), ending: Vec::new() }
    }
    fn take_line(&mut self) {
        let line = std::mem::take(&mut self.line);
        let Some(data) = line.strip_prefix(b"data: ") else { return };
        let Ok(event) = serde_json::from_slice::<serde_json::Value>(data) else { return };
        let kind = event["type"].as_str().unwrap_or("?").to_owned();
        *self.events.entry(kind.clone()).or_default() += 1;
        if matches!(kind.as_str(), "response.completed" | "response.incomplete" | "response.failed" | "error")
            || kind.contains("error")
        {
            let response = &event["response"];
            self.ending.push(format!(
                "{kind}: status={} usage={} incomplete={} error={}{}",
                response["status"], response["usage"], response["incomplete_details"], response["error"],
                if event["error"].is_null() { String::new() } else { format!(" event_error={}", event["error"]) },
            ));
            if kind == "error" || kind.ends_with("failed") {
                self.ending.push(format!("full event: {}", String::from_utf8_lossy(data).chars().take(4000).collect::<String>()));
            }
        }
    }
}

impl<R: Read> Read for StreamLog<R> {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        let count = self.inner.read(buffer)?;
        self.bytes += count;
        for &byte in &buffer[..count] {
            if byte == b'\n' { self.take_line(); } else if self.line.len() < 512 * 1024 { self.line.push(byte); }
        }
        Ok(count)
    }
}

impl<R> Drop for StreamLog<R> {
    fn drop(&mut self) {
        if !self.line.is_empty() { self.take_line(); }
        log(&format!(
            "#{} stream ended after {:.1}s, {} bytes, events {:?}\n{}",
            self.id,
            self.started.elapsed().as_secs_f32(),
            self.bytes,
            self.events,
            if self.ending.is_empty() { "no completion event: the stream stopped early".to_owned() } else { self.ending.join("\n") },
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hides_tokens_and_describes_requests_without_content() {
        let line = scrub("Bearer ct183_claude_abcdefghijklmnopqrstuvwxyz0123456789ABCDEFG, ok");
        assert!(!line.contains("ct183_claude"), "{line}");
        assert!(line.contains("ok"));
        assert_eq!(scrub("Provider usage is unverified."), "Provider usage is unverified.");
        let body = br#"{"model":"m","stream":true,"input":[{"type":"message","role":"user","content":"secret prompt"}],"tools":[{"type":"function","name":"exec_command"}]}"#;
        let text = describe_request(body);
        assert!(text.contains("exec_command") && text.contains("message/user") && !text.contains("secret prompt"), "{text}");

        let stream = "data: {\"type\":\"response.created\"}\n\ndata: {\"type\":\"response.completed\",\"response\":{\"status\":\"completed\",\"usage\":{\"input_tokens\":5}}}\n\n";
        let mut reader = StreamLog::new(stream.as_bytes(), 1, Instant::now());
        let mut out = String::new();
        reader.read_to_string(&mut out).unwrap();
        assert_eq!(out, stream);
        assert_eq!(reader.events.get("response.completed"), Some(&1));
        assert!(reader.ending[0].contains("input_tokens"));
    }
}
