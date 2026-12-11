//! Lets the stock Codex CLI (which speaks OpenAI's Responses API) use a Claude
//! model with the user's own Anthropic key: a Responses request becomes one
//! Anthropic Messages request, and the Messages reply becomes the Responses
//! stream events Codex reads.

use serde_json::{json, Map, Value};

/// Tools Codex declares as free-form text ("custom"), such as apply_patch.
/// Claude gets them as a tool with one `input` string.
pub(crate) fn custom_tools(request: &Value) -> Vec<String> {
    request["tools"].as_array().into_iter().flatten()
        .filter(|tool| tool["type"] == "custom")
        .filter_map(|tool| tool["name"].as_str().map(str::to_owned))
        .collect()
}

fn tool_id(id: &str) -> String {
    let cleaned: String = id.chars().map(|ch| if ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' { ch } else { '_' }).collect();
    if cleaned.is_empty() { "call".into() } else { cleaned.chars().take(64).collect() }
}

fn text_of(content: &Value) -> String {
    match content {
        Value::String(text) => text.clone(),
        Value::Array(parts) => parts.iter().filter_map(|part| part["text"].as_str().or_else(|| part.as_str()))
            .collect::<Vec<_>>().join("\n"),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

/// Converts a Responses request body into an Anthropic Messages request body.
pub(crate) fn to_messages(request: &Value, model: &str, max_tokens: u64) -> Value {
    let mut system = Vec::new();
    if let Some(text) = request["instructions"].as_str().filter(|text| !text.trim().is_empty()) {
        system.push(text.to_owned());
    }
    let mut messages: Vec<(String, Vec<Value>)> = Vec::new();
    let mut push = |role: &str, block: Value| {
        match messages.last_mut() {
            Some((last, blocks)) if last == role => blocks.push(block),
            _ => messages.push((role.to_owned(), vec![block])),
        }
    };
    for item in request["input"].as_array().into_iter().flatten() {
        match item["type"].as_str().unwrap_or("message") {
            "message" => {
                let text = text_of(&item["content"]);
                if text.trim().is_empty() { continue; }
                match item["role"].as_str() {
                    Some("assistant") => push("assistant", json!({"type": "text", "text": text})),
                    Some("developer" | "system") => system.push(text),
                    _ => push("user", json!({"type": "text", "text": text})),
                }
            }
            "function_call" => {
                let arguments = item["arguments"].as_str().unwrap_or("{}");
                let input = serde_json::from_str::<Value>(arguments).ok().filter(Value::is_object)
                    .unwrap_or_else(|| json!({"value": arguments}));
                push("assistant", json!({"type": "tool_use", "id": tool_id(item["call_id"].as_str().unwrap_or_default()),
                    "name": item["name"], "input": input}));
            }
            "custom_tool_call" => {
                push("assistant", json!({"type": "tool_use", "id": tool_id(item["call_id"].as_str().unwrap_or_default()),
                    "name": item["name"], "input": {"input": item["input"].as_str().unwrap_or_default()}}));
            }
            "function_call_output" | "custom_tool_call_output" => {
                let output = text_of(&item["output"]);
                push("user", json!({"type": "tool_result", "tool_use_id": tool_id(item["call_id"].as_str().unwrap_or_default()),
                    "content": if output.is_empty() { "(no output)".to_owned() } else { output }}));
            }
            _ => {} // reasoning and other items have no Claude equivalent
        }
    }
    if messages.first().is_some_and(|(role, _)| role == "assistant") {
        messages.insert(0, ("user".into(), vec![json!({"type": "text", "text": "Continue."})]));
    }
    if messages.is_empty() {
        messages.push(("user".into(), vec![json!({"type": "text", "text": "Continue."})]));
    }
    let mut tools: Vec<Value> = Vec::new();
    for tool in request["tools"].as_array().into_iter().flatten() {
        let Some(name) = tool["name"].as_str() else { continue };
        let description = tool["description"].as_str().unwrap_or_default();
        match tool["type"].as_str() {
            Some("function") => {
                let mut schema = tool["parameters"].clone();
                if !schema.is_object() { schema = json!({"type": "object", "properties": {}}); }
                if schema.get("type").is_none() { schema["type"] = json!("object"); }
                tools.push(json!({"name": name, "description": description, "input_schema": schema}));
            }
            Some("custom") => {
                let grammar = tool["format"]["definition"].as_str().map(|definition| format!(
                    "\n\nThe input must follow this grammar:\n{definition}")).unwrap_or_default();
                tools.push(json!({"name": name,
                    "description": format!("{description}\n\nPut the complete raw input text in the `input` field.{grammar}"),
                    "input_schema": {"type": "object", "properties": {"input": {"type": "string"}}, "required": ["input"]}}));
            }
            _ => {}
        }
    }
    // Prompt caching: the instructions and tool list repeat on every step.
    if let Some(last) = tools.last_mut() {
        last["cache_control"] = json!({"type": "ephemeral"});
    }
    let mut body = Map::new();
    body.insert("model".into(), json!(model));
    body.insert("max_tokens".into(), json!(max_tokens));
    if !system.is_empty() {
        body.insert("system".into(), json!([{"type": "text", "text": system.join("\n\n"), "cache_control": {"type": "ephemeral"}}]));
    }
    body.insert("messages".into(), Value::Array(messages.into_iter()
        .map(|(role, content)| json!({"role": role, "content": content})).collect()));
    if !tools.is_empty() {
        body.insert("tools".into(), Value::Array(tools));
        body.insert("tool_choice".into(), json!({"type": "auto",
            "disable_parallel_tool_use": request["parallel_tool_calls"] == false}));
    }
    Value::Object(body)
}

/// Converts an Anthropic Messages reply into the Responses stream events Codex reads.
pub(crate) fn to_events(reply: &Value, custom: &[String], id: &str) -> String {
    let mut output: Vec<Value> = Vec::new();
    let mut text = String::new();
    let flush = |text: &mut String, output: &mut Vec<Value>| {
        if !text.trim().is_empty() {
            output.push(json!({"type": "message", "id": format!("msg_{id}_{}", output.len()), "status": "completed",
                "role": "assistant", "content": [{"type": "output_text", "text": text.trim(), "annotations": []}]}));
        }
        text.clear();
    };
    for block in reply["content"].as_array().into_iter().flatten() {
        match block["type"].as_str() {
            Some("text") => {
                if !text.is_empty() { text.push('\n'); }
                text.push_str(block["text"].as_str().unwrap_or_default());
            }
            Some("tool_use") => {
                flush(&mut text, &mut output);
                let name = block["name"].as_str().unwrap_or_default();
                let call = block["id"].as_str().unwrap_or("call");
                output.push(if custom.iter().any(|tool| tool == name) {
                    json!({"type": "custom_tool_call", "id": format!("ctc_{call}"), "call_id": call, "status": "completed",
                        "name": name, "input": block["input"]["input"].as_str().unwrap_or_default()})
                } else {
                    json!({"type": "function_call", "id": format!("fc_{call}"), "call_id": call, "status": "completed",
                        "name": name, "arguments": block["input"].to_string()})
                });
            }
            _ => {}
        }
    }
    flush(&mut text, &mut output);
    let usage = &reply["usage"];
    let read = |name: &str| usage[name].as_u64().unwrap_or(0);
    let input_tokens = read("input_tokens") + read("cache_read_input_tokens") + read("cache_creation_input_tokens");
    let output_tokens = read("output_tokens");
    let cut = reply["stop_reason"] == "max_tokens";
    let response_id = format!("resp_{id}");
    let mut response = json!({"id": response_id, "object": "response", "status": if cut { "incomplete" } else { "completed" },
        "output": output,
        "usage": {"input_tokens": input_tokens, "output_tokens": output_tokens, "total_tokens": input_tokens + output_tokens}});
    if cut {
        response["incomplete_details"] = json!({"reason": "max_output_tokens"});
    }
    let mut events = vec![("response.created", json!({"response": {"id": response_id, "status": "in_progress", "output": []}}))];
    for (index, item) in output.iter().enumerate() {
        events.push(("response.output_item.added", json!({"output_index": index, "item": item})));
        events.push(("response.output_item.done", json!({"output_index": index, "item": item})));
    }
    events.push((if cut { "response.incomplete" } else { "response.completed" }, json!({"response": response})));
    let mut stream = String::new();
    for (kind, mut payload) in events {
        payload["type"] = json!(kind);
        stream.push_str(&format!("event: {kind}\ndata: {payload}\n\n"));
    }
    stream
}

/// The provider's own error text, for the user.
pub(crate) fn error_message(body: &str) -> Option<String> {
    serde_json::from_str::<Value>(body).ok()
        .and_then(|value| value["error"]["message"].as_str().map(|text| text.chars().take(300).collect()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_a_codex_turn_with_tools_both_ways() {
        let request = json!({
            "model": "claude-sonnet-5-5", "instructions": "Be brief.", "parallel_tool_calls": false,
            "tools": [
                {"type": "function", "name": "exec_command", "description": "Run", "parameters": {"type": "object", "properties": {"cmd": {"type": "string"}}}},
                {"type": "custom", "name": "apply_patch", "description": "Edit files", "format": {"type": "grammar", "definition": "start: x"}},
                {"type": "web_search"}
            ],
            "input": [
                {"type": "message", "role": "developer", "content": [{"type": "input_text", "text": "Rules"}]},
                {"type": "message", "role": "user", "content": [{"type": "input_text", "text": "Make a page"}]},
                {"type": "function_call", "name": "exec_command", "arguments": "{\"cmd\":\"ls\"}", "call_id": "call:1"},
                {"type": "function_call_output", "call_id": "call:1", "output": "index.html"},
                {"type": "custom_tool_call", "name": "apply_patch", "input": "*** Begin Patch", "call_id": "p2"},
                {"type": "custom_tool_call_output", "call_id": "p2", "output": [{"type": "input_text", "text": "Done"}]},
                {"type": "reasoning", "summary": []}
            ]
        });
        let body = to_messages(&request, "claude-sonnet-5-5", 8000);
        assert_eq!(body["system"][0]["text"], "Be brief.\n\nRules");
        let messages = body["messages"].as_array().unwrap();
        let roles: Vec<_> = messages.iter().map(|m| m["role"].as_str().unwrap()).collect();
        assert_eq!(roles, ["user", "assistant", "user", "assistant", "user"]);
        assert_eq!(messages[1]["content"][0]["id"], "call_1");
        assert_eq!(messages[1]["content"][0]["input"]["cmd"], "ls");
        assert_eq!(messages[2]["content"][0]["tool_use_id"], "call_1");
        assert_eq!(messages[3]["content"][0]["input"]["input"], "*** Begin Patch");
        assert_eq!(messages[4]["content"][0]["content"], "Done");
        let tools = body["tools"].as_array().unwrap();
        assert_eq!(tools.len(), 2);
        assert!(tools[1]["description"].as_str().unwrap().contains("start: x"));
        assert_eq!(body["tool_choice"]["disable_parallel_tool_use"], true);

        let reply = json!({"content": [
            {"type": "text", "text": "Creating it."},
            {"type": "tool_use", "id": "toolu_1", "name": "apply_patch", "input": {"input": "*** Begin Patch\n*** End Patch"}},
            {"type": "tool_use", "id": "toolu_2", "name": "exec_command", "input": {"cmd": "dir"}}
        ], "stop_reason": "tool_use", "usage": {"input_tokens": 10, "cache_read_input_tokens": 90, "output_tokens": 5}});
        let stream = to_events(&reply, &custom_tools(&request), "r1");
        let events: Vec<Value> = stream.lines().filter_map(|line| line.strip_prefix("data: ")).map(|data| serde_json::from_str(data).unwrap()).collect();
        assert_eq!(events.first().unwrap()["type"], "response.created");
        let done = events.last().unwrap();
        assert_eq!(done["type"], "response.completed");
        let output = done["response"]["output"].as_array().unwrap();
        assert_eq!(output[0]["content"][0]["text"], "Creating it.");
        assert_eq!(output[1]["type"], "custom_tool_call");
        assert_eq!(output[1]["input"], "*** Begin Patch\n*** End Patch");
        assert_eq!(output[2]["type"], "function_call");
        assert_eq!(serde_json::from_str::<Value>(output[2]["arguments"].as_str().unwrap()).unwrap()["cmd"], "dir");
        assert_eq!(done["response"]["usage"]["input_tokens"], 100);

        let cut = to_events(&json!({"content": [{"type": "text", "text": "Part"}], "stop_reason": "max_tokens", "usage": {}}), &[], "r2");
        assert!(cut.contains("event: response.incomplete") && cut.contains("max_output_tokens"));
        assert_eq!(error_message(r#"{"type":"error","error":{"type":"authentication_error","message":"invalid x-api-key"}}"#).as_deref(), Some("invalid x-api-key"));
    }
}
