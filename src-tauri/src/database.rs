use crate::memory_extractor::extract_explicit_memory_instruction;
use rusqlite::{Connection, Result as SqliteResult, params};
use serde::Serialize;
use std::{path::Path, sync::Mutex, time::Duration};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Conversation {
    pub id: String,
    pub title: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Message {
    pub id: String,
    pub conversation_id: String,
    pub role: String,
    pub content: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Copy)]
pub enum MessageRole {
    User,
    Assistant,
    System,
    Tool,
}

impl MessageRole {
    pub fn parse(value: &str) -> std::result::Result<Self, String> {
        match value {
            "user" => Ok(Self::User),
            "assistant" => Ok(Self::Assistant),
            "system" => Ok(Self::System),
            "tool" => Ok(Self::Tool),
            _ => Err("Invalid message role.".to_string()),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::User => "user",
            Self::Assistant => "assistant",
            Self::System => "system",
            Self::Tool => "tool",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Memory {
    pub id: String,
    pub category: String,
    pub content: String,
    pub source: Option<String>,
    pub confidence: f64,
    pub status: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Copy)]
pub enum MemoryCategory {
    Core,
    Episodic,
    Semantic,
    Procedural,
}

impl MemoryCategory {
    pub fn parse(value: &str) -> Result<Self, String> {
        match value {
            "core" => Ok(Self::Core),
            "episodic" => Ok(Self::Episodic),
            "semantic" => Ok(Self::Semantic),
            "procedural" => Ok(Self::Procedural),
            _ => Err("Invalid memory category.".to_string()),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Core => "core",
            Self::Episodic => "episodic",
            Self::Semantic => "semantic",
            Self::Procedural => "procedural",
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub enum MemoryStatus {
    Pending,
    Approved,
    Archived,
}

impl MemoryStatus {
    pub fn parse(value: &str) -> Result<Self, String> {
        match value {
            "pending" => Ok(Self::Pending),
            "approved" => Ok(Self::Approved),
            "archived" => Ok(Self::Archived),
            _ => Err("Invalid memory status.".to_string()),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Approved => "approved",
            Self::Archived => "archived",
        }
    }
}

pub struct Database {
    pub connection: Mutex<Connection>,
}

impl Database {
    pub fn open(path: &Path) -> SqliteResult<Self> {
        let connection = Connection::open(path)?;

        connection.busy_timeout(Duration::from_secs(5))?;
        connection.pragma_update(None, "foreign_keys", "ON")?;

        let schema_version: i64 =
            connection.pragma_query_value(None, "user_version", |row| row.get(0))?;

        if schema_version == 0 {
            connection.execute_batch(
                "
                BEGIN IMMEDIATE;

                CREATE TABLE conversations (
                    id TEXT PRIMARY KEY NOT NULL,
                    title TEXT NOT NULL DEFAULT 'New conversation',
                    created_at TEXT NOT NULL DEFAULT
                        (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
                    updated_at TEXT NOT NULL DEFAULT
                        (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
                );

                CREATE TABLE messages (
                    id TEXT PRIMARY KEY NOT NULL,
                    conversation_id TEXT NOT NULL,
                    role TEXT NOT NULL CHECK (
                        role IN ('user', 'assistant', 'system', 'tool')
                    ),
                    content TEXT NOT NULL,
                    created_at TEXT NOT NULL DEFAULT
                        (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),

                    FOREIGN KEY (conversation_id)
                        REFERENCES conversations(id)
                        ON DELETE CASCADE
                );

                CREATE INDEX idx_messages_conversation
                ON messages(conversation_id, created_at);

                CREATE TABLE memories (
                    id TEXT PRIMARY KEY NOT NULL,

                    category TEXT NOT NULL CHECK (
                        category IN (
                            'core',
                            'episodic',
                            'semantic',
                            'procedural'
                        )
                    ),

                    content TEXT NOT NULL,
                    source TEXT,

                    confidence REAL NOT NULL DEFAULT 1.0
                        CHECK (confidence >= 0 AND confidence <= 1),

                    status TEXT NOT NULL DEFAULT 'pending'
                        CHECK (
                            status IN ('pending', 'approved', 'archived')
                        ),

                    created_at TEXT NOT NULL DEFAULT
                        (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),

                    updated_at TEXT NOT NULL DEFAULT
                        (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
                );

                CREATE INDEX idx_memories_category
                ON memories(category, status);

                PRAGMA user_version = 1;

                COMMIT;
                ",
            )?;
        }

        Ok(Self {
            connection: Mutex::new(connection),
        })
    }

    // Create a new conversation.
    pub fn create_conversation(&self, title: &str) -> std::result::Result<Conversation, String> {
        let title = title.trim();

        if title.chars().count() > 80 {
            return Err("Conversation title is too long.".to_string());
        }

        let title = if title.is_empty() {
            "New conversation"
        } else {
            title
        };

        let id = Uuid::new_v4().to_string();

        let connection = self
            .connection
            .lock()
            .map_err(|_| "Database lock error.".to_string())?;

        connection
            .execute(
                "INSERT INTO conversations (id, title)
             VALUES (?1, ?2)",
                params![id, title],
            )
            .map_err(|error| error.to_string())?;

        Self::read_conversation(&connection, &id).map_err(|error| error.to_string())
    }

    // Retrieve recent conversations.
    pub fn list_conversations(&self, limit: i64) -> std::result::Result<Vec<Conversation>, String> {
        let limit = limit.clamp(1, 500);

        let connection = self
            .connection
            .lock()
            .map_err(|_| "Database lock error.".to_string())?;

        let mut statement = connection
            .prepare(
                "SELECT id, title, created_at, updated_at
                 FROM conversations
                 ORDER BY updated_at DESC
                 LIMIT ?1",
            )
            .map_err(|error| error.to_string())?;

        let rows = statement
            .query_map([limit], |row| {
                Ok(Conversation {
                    id: row.get(0)?,
                    title: row.get(1)?,
                    created_at: row.get(2)?,
                    updated_at: row.get(3)?,
                })
            })
            .map_err(|error| error.to_string())?;

        rows.collect::<SqliteResult<Vec<Conversation>>>()
            .map_err(|error| error.to_string())
    }

    // Save a message and update its conversation timestamp.
    pub fn save_message(
        &self,
        conversation_id: &str,
        role: MessageRole,
        content: &str,
    ) -> std::result::Result<Message, String> {
        if content.trim().is_empty() {
            return Err("Message content cannot be empty.".to_string());
        }

        if content.chars().count() > 100_000 {
            return Err("Message content is too long.".to_string());
        }

        let id = Uuid::new_v4().to_string();

        let mut connection = self
            .connection
            .lock()
            .map_err(|_| "Database lock error.".to_string())?;

        let transaction = connection
            .transaction()
            .map_err(|error| error.to_string())?;

        let exists: bool = transaction
            .query_row(
                "SELECT EXISTS(
                    SELECT 1 FROM conversations WHERE id = ?1
                )",
                [conversation_id],
                |row| row.get(0),
            )
            .map_err(|error| error.to_string())?;

        if !exists {
            return Err("Conversation not found.".to_string());
        }

        transaction
            .execute(
                "INSERT INTO messages
                (id, conversation_id, role, content)
             VALUES (?1, ?2, ?3, ?4)",
                params![id, conversation_id, role.as_str(), content],
            )
            .map_err(|error| error.to_string())?;

        transaction
            .execute(
                "UPDATE conversations
             SET updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
             WHERE id = ?1",
                [conversation_id],
            )
            .map_err(|error| error.to_string())?;

        let message = transaction
            .query_row(
                "SELECT id, conversation_id, role, content, created_at
             FROM messages
             WHERE id = ?1",
                [&id],
                |row| {
                    Ok(Message {
                        id: row.get(0)?,
                        conversation_id: row.get(1)?,
                        role: row.get(2)?,
                        content: row.get(3)?,
                        created_at: row.get(4)?,
                    })
                },
            )
            .map_err(|error| error.to_string())?;

        transaction.commit().map_err(|error| error.to_string())?;

        Ok(message)
    }

    // Retrieve all messages in a conversation.
    pub fn get_messages(&self, conversation_id: &str) -> std::result::Result<Vec<Message>, String> {
        let connection = self
            .connection
            .lock()
            .map_err(|_| "Database lock error.".to_string())?;

        let exists: bool = connection
            .query_row(
                "SELECT EXISTS(
                    SELECT 1 FROM conversations WHERE id = ?1
                )",
                [conversation_id],
                |row| row.get(0),
            )
            .map_err(|error| error.to_string())?;

        if !exists {
            return Err("Conversation not found.".to_string());
        }

        let mut statement = connection
            .prepare(
                "SELECT id, conversation_id, role, content, created_at
                 FROM messages
                 WHERE conversation_id = ?1
                 ORDER BY created_at ASC, rowid ASC",
            )
            .map_err(|error| error.to_string())?;

        let rows = statement
            .query_map([conversation_id], |row| {
                Ok(Message {
                    id: row.get(0)?,
                    conversation_id: row.get(1)?,
                    role: row.get(2)?,
                    content: row.get(3)?,
                    created_at: row.get(4)?,
                })
            })
            .map_err(|error| error.to_string())?;

        rows.collect::<SqliteResult<Vec<Message>>>()
            .map_err(|error| error.to_string())
    }

    // Retrieve only the most recent messages, in chronological order.
    pub fn get_recent_messages(
        &self,
        conversation_id: &str,
        limit: i64,
    ) -> Result<Vec<Message>, String> {
        let limit = limit.clamp(1, 20);

        let connection = self
            .connection
            .lock()
            .map_err(|_| "Database lock error.".to_string())?;

        let exists: bool = connection
            .query_row(
                "SELECT EXISTS(
                    SELECT 1 FROM conversations WHERE id = ?1
                )",
                [conversation_id],
                |row| row.get(0),
            )
            .map_err(|error| error.to_string())?;

        if !exists {
            return Err("Conversation not found.".to_string());
        }

        let mut statement = connection
            .prepare(
                "SELECT id, conversation_id, role, content, created_at
                 FROM messages
                 WHERE conversation_id = ?1
                 ORDER BY created_at DESC, rowid DESC
                 LIMIT ?2",
            )
            .map_err(|error| error.to_string())?;

        let rows = statement
            .query_map(params![conversation_id, limit], |row| {
                Ok(Message {
                    id: row.get(0)?,
                    conversation_id: row.get(1)?,
                    role: row.get(2)?,
                    content: row.get(3)?,
                    created_at: row.get(4)?,
                })
            })
            .map_err(|error| error.to_string())?;

        let mut messages = rows
            .collect::<SqliteResult<Vec<Message>>>()
            .map_err(|error| error.to_string())?;

        // SQL returns newest first. Reverse for conversation order.
        messages.reverse();

        Ok(messages)
    }

    // Create a new memory. New memories always start as pending.
    pub fn create_memory(
        &self,
        category: MemoryCategory,
        content: &str,
        source: Option<&str>,
        confidence: f64,
    ) -> Result<Memory, String> {
        let content = content.trim();

        if content.is_empty() || content.chars().count() > 10_000 {
            return Err("Memory content must contain between 1 and 10,000 characters.".to_string());
        }

        if !confidence.is_finite() || !(0.0..=1.0).contains(&confidence) {
            return Err("Confidence must be between 0 and 1.".to_string());
        }

        let source = source.map(str::trim).filter(|value| !value.is_empty());

        if source.is_some_and(|value| value.chars().count() > 500) {
            return Err("Memory source is too long.".to_string());
        }

        let id = Uuid::new_v4().to_string();

        let connection = self
            .connection
            .lock()
            .map_err(|_| "Database lock error.".to_string())?;

        connection
            .execute(
                "INSERT INTO memories
                (id, category, content, source, confidence, status)
             VALUES (?1, ?2, ?3, ?4, ?5, 'pending')",
                params![id, category.as_str(), content, source, confidence],
            )
            .map_err(|error| error.to_string())?;

        Self::read_memory(&connection, &id).map_err(|error| error.to_string())
    }

    // Retrieve memories, optionally filtering by status.
    pub fn list_memories(&self, status: Option<&str>, limit: i64) -> Result<Vec<Memory>, String> {
        let limit = limit.clamp(1, 500);

        let connection = self
            .connection
            .lock()
            .map_err(|_| "Database lock error.".to_string())?;

        if let Some(status) = status {
            MemoryStatus::parse(status)?;

            let mut statement = connection
                .prepare(
                    "SELECT id, category, content, source,
                            confidence, status, created_at, updated_at
                     FROM memories
                     WHERE status = ?1
                     ORDER BY updated_at DESC
                     LIMIT ?2",
                )
                .map_err(|error| error.to_string())?;

            let rows = statement
                .query_map(params![status, limit], |row| {
                    Ok(Memory {
                        id: row.get(0)?,
                        category: row.get(1)?,
                        content: row.get(2)?,
                        source: row.get(3)?,
                        confidence: row.get(4)?,
                        status: row.get(5)?,
                        created_at: row.get(6)?,
                        updated_at: row.get(7)?,
                    })
                })
                .map_err(|error| error.to_string())?;

            return rows
                .collect::<SqliteResult<Vec<Memory>>>()
                .map_err(|error| error.to_string());
        }

        let mut statement = connection
            .prepare(
                "SELECT id, category, content, source,
                        confidence, status, created_at, updated_at
                 FROM memories
                 ORDER BY updated_at DESC
                 LIMIT ?1",
            )
            .map_err(|error| error.to_string())?;

        let rows = statement
            .query_map([limit], |row| {
                Ok(Memory {
                    id: row.get(0)?,
                    category: row.get(1)?,
                    content: row.get(2)?,
                    source: row.get(3)?,
                    confidence: row.get(4)?,
                    status: row.get(5)?,
                    created_at: row.get(6)?,
                    updated_at: row.get(7)?,
                })
            })
            .map_err(|error| error.to_string())?;

        rows.collect::<SqliteResult<Vec<Memory>>>()
            .map_err(|error| error.to_string())
    }

    // Search approved memories only.
    pub fn search_memories(&self, query: &str, limit: i64) -> Result<Vec<Memory>, String> {
        let query = query.trim();

        if query.is_empty() || query.chars().count() > 200 {
            return Err("Search query is empty or too long.".to_string());
        }

        let limit = limit.clamp(1, 100);

        let connection = self
            .connection
            .lock()
            .map_err(|_| "Database lock error.".to_string())?;

        let mut statement = connection
            .prepare(
                "SELECT id, category, content, source,
                        confidence, status, created_at, updated_at
                 FROM memories
                 WHERE status = 'approved'
                   AND instr(lower(content), lower(?1)) > 0
                 ORDER BY updated_at DESC
                 LIMIT ?2",
            )
            .map_err(|error| error.to_string())?;

        let rows = statement
            .query_map(params![query, limit], |row| {
                Ok(Memory {
                    id: row.get(0)?,
                    category: row.get(1)?,
                    content: row.get(2)?,
                    source: row.get(3)?,
                    confidence: row.get(4)?,
                    status: row.get(5)?,
                    created_at: row.get(6)?,
                    updated_at: row.get(7)?,
                })
            })
            .map_err(|error| error.to_string())?;

        rows.collect::<SqliteResult<Vec<Memory>>>()
            .map_err(|error| error.to_string())
    }

    // Approve, archive or return a memory to pending review.
    pub fn set_memory_status(&self, id: &str, status: MemoryStatus) -> Result<Memory, String> {
        let connection = self
            .connection
            .lock()
            .map_err(|_| "Database lock error.".to_string())?;

        let changed = connection
            .execute(
                "UPDATE memories
             SET status = ?1,
                 updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
             WHERE id = ?2",
                params![status.as_str(), id],
            )
            .map_err(|error| error.to_string())?;

        if changed == 0 {
            return Err("Memory not found.".to_string());
        }

        Self::read_memory(&connection, id).map_err(|error| error.to_string())
    }

    // Permanently delete a memory.
    pub fn delete_memory(&self, id: &str) -> Result<(), String> {
        let connection = self
            .connection
            .lock()
            .map_err(|_| "Database lock error.".to_string())?;

        let changed = connection
            .execute("DELETE FROM memories WHERE id = ?1", [id])
            .map_err(|error| error.to_string())?;

        if changed == 0 {
            return Err("Memory not found.".to_string());
        }

        Ok(())
    }

    // Generate a pending memory from an explicitly instructed user message.
    pub fn suggest_memory_from_message(
        &self,
        conversation_id: &str,
        message_id: &str,
    ) -> Result<Option<Memory>, String> {
        let connection = self
            .connection
            .lock()
            .map_err(|_| "Database lock error.".to_string())?;

        let (role, message_content): (String, String) = connection
            .query_row(
                "SELECT role, content
                 FROM messages
                 WHERE id = ?1 AND conversation_id = ?2",
                params![message_id, conversation_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .map_err(|error| match error {
                rusqlite::Error::QueryReturnedNoRows => {
                    "Message not found in this conversation.".to_string()
                }
                other => other.to_string(),
            })?;

        if role != "user" {
            return Err("Only user messages can generate memory suggestions.".to_string());
        }

        let Some(candidate) = extract_explicit_memory_instruction(&message_content) else {
            return Ok(None);
        };

        // The source makes extraction idempotent:
        // processing the same message again will not create duplicates.
        let source = format!("conversation:{conversation_id};message:{message_id}");

        let existing_id: Result<String, rusqlite::Error> = connection.query_row(
            "SELECT id FROM memories WHERE source = ?1 LIMIT 1",
            [&source],
            |row| row.get(0),
        );

        match existing_id {
            Ok(id) => {
                let memory =
                    Self::read_memory(&connection, &id).map_err(|error| error.to_string())?;

                return Ok(Some(memory));
            }

            Err(rusqlite::Error::QueryReturnedNoRows) => {}

            Err(error) => return Err(error.to_string()),
        }

        let id = Uuid::new_v4().to_string();

        connection
            .execute(
                "INSERT INTO memories
                (id, category, content, source, confidence, status)
             VALUES (?1, 'semantic', ?2, ?3, 1.0, 'pending')",
                params![id, candidate, source],
            )
            .map_err(|error| error.to_string())?;

        let memory = Self::read_memory(&connection, &id).map_err(|error| error.to_string())?;

        Ok(Some(memory))
    }

    fn read_memory(connection: &Connection, id: &str) -> SqliteResult<Memory> {
        connection.query_row(
            "SELECT id, category, content, source,
                    confidence, status, created_at, updated_at
             FROM memories
             WHERE id = ?1",
            [id],
            |row| {
                Ok(Memory {
                    id: row.get(0)?,
                    category: row.get(1)?,
                    content: row.get(2)?,
                    source: row.get(3)?,
                    confidence: row.get(4)?,
                    status: row.get(5)?,
                    created_at: row.get(6)?,
                    updated_at: row.get(7)?,
                })
            },
        )
    }

    fn read_conversation(connection: &Connection, id: &str) -> SqliteResult<Conversation> {
        connection.query_row(
            "SELECT id, title, created_at, updated_at
             FROM conversations
             WHERE id = ?1",
            [id],
            |row| {
                Ok(Conversation {
                    id: row.get(0)?,
                    title: row.get(1)?,
                    created_at: row.get(2)?,
                    updated_at: row.get(3)?,
                })
            },
        )
    }
}
