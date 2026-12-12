const MAX_MEMORY_LENGTH: usize = 10_000;

pub(crate) fn extract_explicit_memory_instruction(message: &str) -> Option<String> {
    let message = message.trim();
    let lowercase = message.to_lowercase();

    let prefixes = [
        "please remember that ",
        "i want you to remember that ",
        "remember that ",
        "don't forget that ",
        "don't forget that ",
        "keep in mind that ",
        "please remember: ",
        "remember: ",
        "save this as a memory: ",
        "save this: ",
    ];

    for prefix in prefixes {
        if lowercase.starts_with(prefix) {
            let content = message.get(prefix.len()..)?.trim();

            if content.is_empty() || content.chars().count() > MAX_MEMORY_LENGTH {
                return None;
            }

            return Some(content.to_string());
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use super::{MAX_MEMORY_LENGTH, extract_explicit_memory_instruction};

    #[test]
    fn extracts_remember_instruction() {
        let result = extract_explicit_memory_instruction("Remember that I prefer dark mode.");

        assert_eq!(result, Some("I prefer dark mode.".to_string()));
    }

    #[test]
    fn recognizes_different_explicit_phrases() {
        let result =
            extract_explicit_memory_instruction("Please remember that I'm building Farcron.");

        assert_eq!(result, Some("I'm building Farcron.".to_string()));
    }

    #[test]
    fn ignores_ordinary_messages() {
        let result = extract_explicit_memory_instruction("I prefer dark mode.");

        assert_eq!(result, None);
    }

    #[test]
    fn rejects_empty_memory_content() {
        let result = extract_explicit_memory_instruction("Remember that ");

        assert_eq!(result, None);
    }

    #[test]
    fn rejects_oversized_memory_content() {
        let message = format!("Remember that {}", "x".repeat(MAX_MEMORY_LENGTH + 1));

        assert_eq!(extract_explicit_memory_instruction(&message), None);
    }
}
