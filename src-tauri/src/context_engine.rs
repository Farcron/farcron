use crate::database::{Memory, Message};
use serde::Serialize;
use std::collections::HashSet;

const MAX_MESSAGES: usize = 12;
const MAX_MESSAGE_CHARS: usize = 4_000;
const MAX_MEMORIES: usize = 12;
const MAX_MEMORY_CHARS: usize = 2_500;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContextPackage {
    pub conversation_id: String,
    pub messages: Vec<Message>,
    pub memories: Vec<Memory>,
    pub message_count: usize,
    pub memory_count: usize,
}

fn tokenize(value: &str) -> HashSet<String> {
    let ignored_words = [
        "the", "and", "for", "that", "this", "with", "you", "your", "are", "was", "were", "have",
        "has", "had", "but", "not", "what", "when", "where", "which", "who", "how", "about",
        "from", "into", "then", "them", "they", "their", "there", "here", "does", "did", "can",
        "could", "would", "should", "will", "its", "our", "out", "all", "any", "some", "just",
        "like", "think", "please",
    ];

    value
        .split(|character: char| !character.is_alphanumeric())
        .filter_map(|word| {
            if word.chars().count() < 3 {
                return None;
            }

            let normalized = word.to_lowercase();

            if ignored_words.contains(&normalized.as_str()) {
                return None;
            }

            Some(normalized)
        })
        .collect()
}

fn calculate_relevance(memory: &Memory, query_terms: &HashSet<String>) -> usize {
    let memory_terms = tokenize(&memory.content);

    memory_terms.intersection(query_terms).count()
}

fn truncate_text(value: &str, max_chars: usize) -> String {
    let mut characters = value.chars();

    let truncated: String = characters.by_ref().take(max_chars).collect();

    if characters.next().is_some() {
        format!("{truncated}…")
    } else {
        truncated
    }
}

pub fn assemble_context(
    conversation_id: &str,
    mut messages: Vec<Message>,
    memories: Vec<Memory>,
    query: &str,
    message_limit: i64,
    memory_limit: i64,
) -> ContextPackage {
    // Keep only the newest messages.
    let message_limit = (message_limit.clamp(1, MAX_MESSAGES as i64)) as usize;

    if messages.len() > message_limit {
        let start = messages.len() - message_limit;
        messages = messages.split_off(start);
    }

    // Limit individual message size in the context package.
    // This does not modify the original database records.
    for message in &mut messages {
        message.content = truncate_text(&message.content, MAX_MESSAGE_CHARS);
    }

    // Only approved memories are eligible for context.
    let query_terms = tokenize(query);

    let mut ranked_memories: Vec<(bool, usize, String, Memory)> = memories
        .into_iter()
        .filter(|memory| memory.status == "approved")
        .filter_map(|memory| {
            let is_core = memory.category == "core";

            let relevance = calculate_relevance(&memory, &query_terms);

            // Core memories are always eligible.
            // Other memories must match the query.
            if !is_core && relevance == 0 {
                return None;
            }

            Some((is_core, relevance, memory.updated_at.clone(), memory))
        })
        .collect();

    // Core memories first, then relevant memories,
    // followed by the most recently updated.
    ranked_memories.sort_by(|left, right| {
        right
            .0
            .cmp(&left.0)
            .then_with(|| right.1.cmp(&left.1))
            .then_with(|| right.2.cmp(&left.2))
    });

    let memory_limit = (memory_limit.clamp(1, MAX_MEMORIES as i64)) as usize;

    let selected_memories: Vec<Memory> = ranked_memories
        .into_iter()
        .take(memory_limit)
        .map(|(_, _, _, mut memory)| {
            memory.content = truncate_text(&memory.content, MAX_MEMORY_CHARS);

            memory
        })
        .collect();

    let message_count = messages.len();
    let memory_count = selected_memories.len();

    ContextPackage {
        conversation_id: conversation_id.to_string(),
        messages,
        memories: selected_memories,
        message_count,
        memory_count,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_memory(id: &str, category: &str, content: &str, status: &str) -> Memory {
        Memory {
            id: id.to_string(),
            category: category.to_string(),
            content: content.to_string(),
            source: None,
            confidence: 1.0,
            status: status.to_string(),
            created_at: "2026-12-06T10:00:00Z".to_string(),
            updated_at: "2026-12-06T10:00:00Z".to_string(),
        }
    }

    fn sample_message(id: &str, content: &str) -> Message {
        Message {
            id: id.to_string(),
            conversation_id: "conversation-1".to_string(),
            role: "user".to_string(),
            content: content.to_string(),
            created_at: "2026-12-06T10:00:00Z".to_string(),
        }
    }

    #[test]
    fn always_includes_approved_core_memories() {
        let memories = vec![sample_memory(
            "1",
            "core",
            "Important personal information.",
            "approved",
        )];

        let context = assemble_context(
            "conversation-1",
            vec![],
            memories,
            "Something unrelated",
            12,
            10,
        );

        assert_eq!(context.memory_count, 1);
        assert_eq!(context.memories[0].id, "1");
    }

    #[test]
    fn retrieves_relevant_approved_memories() {
        let memories = vec![
            sample_memory(
                "1",
                "semantic",
                "TrustLinc is a delivery marketplace.",
                "approved",
            ),
            sample_memory("2", "semantic", "I enjoy playing football.", "approved"),
        ];

        let context = assemble_context(
            "conversation-1",
            vec![],
            memories,
            "Tell me about the delivery marketplace",
            12,
            10,
        );

        assert_eq!(context.memory_count, 1);
        assert_eq!(context.memories[0].id, "1");
    }

    #[test]
    fn excludes_pending_and_archived_memories() {
        let memories = vec![
            sample_memory(
                "1",
                "semantic",
                "Approved information about Farcron.",
                "approved",
            ),
            sample_memory(
                "2",
                "semantic",
                "Pending information about Farcron.",
                "pending",
            ),
            sample_memory(
                "3",
                "semantic",
                "Archived information about Farcron.",
                "archived",
            ),
        ];

        let context = assemble_context(
            "conversation-1",
            vec![],
            memories,
            "Tell me about Farcron",
            12,
            10,
        );

        assert_eq!(context.memory_count, 1);
        assert_eq!(context.memories[0].id, "1");
    }

    #[test]
    fn keeps_only_the_newest_messages() {
        let messages = vec![
            sample_message("1", "First"),
            sample_message("2", "Second"),
            sample_message("3", "Third"),
        ];

        let context = assemble_context("conversation-1", messages, vec![], "Test", 2, 10);

        assert_eq!(context.message_count, 2);
        assert_eq!(context.messages[0].id, "2");
        assert_eq!(context.messages[1].id, "3");
    }

    #[test]
    fn truncates_long_context_content() {
        let message = sample_message("1", &"x".repeat(MAX_MESSAGE_CHARS + 100));

        let context = assemble_context("conversation-1", vec![message], vec![], "Test", 12, 10);

        assert_eq!(
            context.messages[0].content.chars().count(),
            MAX_MESSAGE_CHARS + 1
        );
    }
}
