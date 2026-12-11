//! Saved "Ask TTA AI" conversations, so the Home page can pick them up again.
//! They are written to disk only on a private PC ("Keep me signed in"); on a
//! shared PC they last until sign-out.

use crate::identity::{storage_root, NativeDevice};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

const MAX_CONVERSATIONS: usize = 30;
const MAX_MESSAGES: usize = 80;
const MAX_FILE_BYTES: u64 = 8 << 20;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Conversation {
    pub id: String,
    pub project: String,
    pub title: String,
    /// Seconds since 1970.
    pub updated: u64,
    /// (from the user, text) in order.
    pub messages: Vec<(bool, String)>,
}

pub fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |time| time.as_secs())
}

pub fn new_id() -> String {
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |time| time.as_nanos());
    format!("chat-{nanos:x}")
}

/// A short title from the first question.
pub fn title(messages: &[(bool, String)]) -> String {
    let first = messages.iter().find(|(mine, _)| *mine).map_or("New chat", |(_, text)| text.as_str());
    let line = first.lines().next().unwrap_or_default().trim();
    if line.chars().count() > 70 { line.chars().take(69).collect::<String>() + "\u{2026}" } else { line.to_owned() }
}

fn file(device: &NativeDevice) -> Option<PathBuf> {
    if !device.remembered() { return None; }
    let root = storage_root().ok()?;
    Some(root.join(format!("chats-{}.json", crate::coding::account_key(device, "chat-history"))))
}

pub fn load(device: &NativeDevice) -> Vec<Conversation> {
    let Some(path) = file(device) else { return Vec::new() };
    let Ok(meta) = std::fs::symlink_metadata(&path) else { return Vec::new() };
    if !meta.is_file() || meta.len() > MAX_FILE_BYTES { return Vec::new(); }
    std::fs::read(&path).ok()
        .and_then(|bytes| serde_json::from_slice::<Vec<Conversation>>(&bytes).ok())
        .unwrap_or_default()
}

pub fn save(device: &NativeDevice, conversations: &[Conversation]) {
    let Some(path) = file(device) else { return };
    let kept: Vec<_> = conversations.iter().take(MAX_CONVERSATIONS).cloned().map(trim).collect();
    if let Ok(text) = serde_json::to_string(&kept) {
        let _ = crate::checkout::atomic(&path, &text);
    }
}

/// Newest first; replaces any earlier copy of the same conversation.
pub fn upsert(conversations: &mut Vec<Conversation>, conversation: Conversation) {
    conversations.retain(|saved| saved.id != conversation.id);
    conversations.insert(0, trim(conversation));
    conversations.truncate(MAX_CONVERSATIONS);
}

fn trim(mut conversation: Conversation) -> Conversation {
    let extra = conversation.messages.len().saturating_sub(MAX_MESSAGES);
    conversation.messages.drain(..extra);
    conversation
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chat(id: &str, messages: usize) -> Conversation {
        Conversation { id: id.into(), project: "p".into(), title: "t".into(), updated: 1,
            messages: (0..messages).map(|n| (n % 2 == 0, format!("m{n}"))).collect() }
    }

    #[test]
    fn newest_conversation_comes_first_and_old_copies_are_replaced() {
        let mut list = vec![chat("a", 2), chat("b", 2)];
        upsert(&mut list, chat("b", 4));
        assert_eq!(list.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(), ["b", "a"]);
        assert_eq!(list[0].messages.len(), 4);
        for n in 0..40 { upsert(&mut list, chat(&n.to_string(), 1)); }
        assert_eq!(list.len(), MAX_CONVERSATIONS);
        upsert(&mut list, chat("long", 200));
        assert_eq!(list[0].messages.len(), MAX_MESSAGES);
        assert_eq!(list[0].messages.last().unwrap().1, "m199");
    }

    #[test]
    fn titles_use_the_first_question_line() {
        let messages = vec![(true, "Make a pet exchange site\nwith dogs".to_owned()), (false, "Sure".to_owned())];
        assert_eq!(title(&messages), "Make a pet exchange site");
        assert_eq!(title(&[(true, "x".repeat(100))]).chars().count(), 70);
    }
}
