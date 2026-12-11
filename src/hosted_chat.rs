//! Chat with one of the project's hosted TTA models (for example GPT-6.2 Astra), through the
//! same TTA `inference` route OpenCode uses. The answer arrives whole, not streamed.

use crate::identity::NativeDevice;

/// The TTA route takes prompts up to about this many characters.
const PROMPT_LIMIT: usize = 3900;
/// The longest question that still leaves room for instructions and some history.
pub const QUESTION_LIMIT: usize = 3000;

/// A friendly name for a hosted model alias.
pub fn label(alias: &str) -> String {
    match alias {
        "Auto" => "TTA Auto (picks for you)".into(),
        "astra-6.2" => "GPT-6.2 Astra".into(),
        "sol-6.2" => "GPT-6.2 Sol".into(),
        "opus-5.5" => "Claude Opus 5.5".into(),
        "qwen-plus" => "Qwen Plus".into(),
        other if other.starts_with("deepseek-") => format!("DeepSeek {}", other.trim_start_matches("deepseek-").replace('-', " ").to_uppercase()),
        other => other.into(),
    }
}

/// What the model should say when asked which model it is. Models often name the wrong
/// maker, or copy an earlier answer in the conversation that came from another model.
fn identity(alias: &str) -> String {
    let maker = match alias {
        "astra-6.2" | "sol-6.2" => "OpenAI",
        "opus-5.5" => "Anthropic",
        "qwen-plus" => "Alibaba (Qwen)",
        alias if alias.starts_with("deepseek") => "DeepSeek",
        _ => "",
    };
    if maker.is_empty() {
        "If asked which AI model you are, say that TTA picks a suitable model for each question.".into()
    } else {
        format!("You are running as {}, made by {maker}. If asked which model or company you are, say exactly that; \
                 earlier answers in this conversation may have come from a different model.", label(alias))
    }
}

/// The prompt sent to the hosted model: instructions, context, as much recent history as
/// fits, and the question. The oldest history is left out first.
pub fn prompt(alias: &str, history: &[(bool, String)], question: &str, context: &str) -> String {
    let head = format!(
        "You are TTA AI, a helpful learning assistant for The Tech Academy, a coding school; help with any school subject. Answer the user's \
         latest message clearly, in Markdown, in plain text (not JSON). You cannot browse the web. {}\n\n\
         [Context]\n{context}\n\n", identity(alias)
    );
    let tail = format!("User: {question}\nAssistant:");
    let room = PROMPT_LIMIT.saturating_sub(head.chars().count() + tail.chars().count() + 40);
    let mut kept = Vec::new();
    let mut used = 0;
    for (mine, text) in history.iter().rev().filter(|(mine, text)| *mine || !text.starts_with('\u{26a0}')) {
        let text: String = text.chars().take(1200).collect();
        let line = format!("{}: {text}\n", if *mine { "User" } else { "Assistant" });
        let size = line.chars().count();
        if used + size > room { break; }
        used += size;
        kept.push(line);
    }
    kept.reverse();
    if kept.is_empty() { head + &tail } else { head + "Conversation so far:\n" + &kept.concat() + "\n" + &tail }
}

/// The reply text, also when the model wrapped it in a JSON object.
pub fn reply_text(content: &str) -> String {
    let trimmed = content.trim();
    if trimmed.starts_with('{') {
        if let Ok(value) = serde_json::from_str::<serde_json::Value>(trimmed) {
            for key in ["text", "answer", "content", "message"] {
                if let Some(text) = value[key].as_str() { return text.to_owned(); }
            }
        }
    }
    trimmed.to_owned()
}

pub fn ask(device: &NativeDevice, project: &str, alias: &str, history: &[(bool, String)],
           question: &str, context: &str) -> Result<String, String> {
    if question.chars().count() > QUESTION_LIMIT {
        return Err(format!("{} through TTA takes questions up to {QUESTION_LIMIT} characters. Shorten it, or choose the default model.", label(alias)));
    }
    let payload = serde_json::json!({"project": project, "environment": "staging", "model": alias,
        "prompt": prompt(alias, history, question, context)});
    let submission = format!("project-chat-{}", std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0));
    match device.request("inference", Some(payload), Some(&submission)) {
        Ok(value) => {
            crate::diagnostics::log(&format!("Hosted chat answered: alias={alias} provider={} model={}", value["provider"], value["model"]));
            let text = value["content"].as_str().map(reply_text).unwrap_or_default();
            if text.trim().is_empty() { Err(format!("{} sent an empty answer. Try again.", label(alias))) } else { Ok(text) }
        }
        Err(error) => {
            crate::diagnostics::log(&format!("Hosted chat refused: alias={alias} status={:?}", error.status));
            Err(match error.status {
                Some(401) => format!("{} is not available to your account right now. Choose another model.", label(alias)),
                Some(403) => format!("{} is not approved for this project.", label(alias)),
                Some(429) => "TTA AI is busy or your allowance is used up. Try again later.".into(),
                _ => format!("{} could not answer: {}", label(alias), error.message),
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fits_history_into_the_route_limit_and_reads_wrapped_replies() {
        let history: Vec<(bool, String)> = (0..40).map(|n| (n % 2 == 0, format!("message {n} {}", "x".repeat(300)))).collect();
        let text = prompt("deepseek-v4-pro", &history, "What is a loop?", "Now: test");
        assert!(text.contains("made by DeepSeek"));
        assert!(text.chars().count() <= PROMPT_LIMIT);
        assert!(text.ends_with("User: What is a loop?\nAssistant:"));
        assert!(text.contains("message 39"), "the newest history is kept");
        assert!(!text.contains("message 0 "), "the oldest history is dropped first");
        assert_eq!(reply_text("{\"text\":\"Hi\"}"), "Hi");
        assert_eq!(reply_text("  Plain answer "), "Plain answer");
        assert_eq!(label("astra-6.2"), "GPT-6.2 Astra");
        assert_eq!(label("deepseek-v4-pro"), "DeepSeek V4 PRO");
    }
}
