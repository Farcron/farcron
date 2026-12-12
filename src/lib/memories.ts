import { invoke } from "@tauri-apps/api/core";

export type MemoryCategory = "core" | "episodic" | "semantic" | "procedural";

export type MemoryStatus = "pending" | "approved" | "archived";

export interface Memory {
    id: string;
    category: MemoryCategory;
    content: string;
    source: string | null;
    confidence: number;
    status: MemoryStatus;
    createdAt: string;
    updatedAt: string;
}

// Create a memory for review.
export function createMemory(
    category: MemoryCategory,
    content: string,
    source?: string,
    confidence = 1.0,
): Promise<Memory> {
    return invoke<Memory>("create_memory", {
        category,
        content,
        source: source ?? null,
        confidence,
    });
}

// Retrieve memories, optionally filtered by status.
export function listMemories(
    status?: MemoryStatus,
    limit = 50,
): Promise<Memory[]> {
    return invoke<Memory[]>("list_memories", {
        status: status ?? null,
        limit,
    });
}

// Search approved memories.
export function searchMemories(query: string, limit = 20): Promise<Memory[]> {
    return invoke<Memory[]>("search_memories", {
        query,
        limit,
    });
}

// Approve, archive or return a memory to pending.
export function setMemoryStatus(
    id: string,
    status: MemoryStatus,
): Promise<Memory> {
    return invoke<Memory>("set_memory_status", {
        id,
        status,
    });
}

// Permanently delete a memory.
export function deleteMemory(id: string): Promise<void> {
    return invoke<void>("delete_memory", { id });
}

// Extract a memory suggestion from a saved user message.
export function suggestMemoryFromMessage(
    conversationId: string,
    messageId: string,
): Promise<Memory | null> {
    return invoke<Memory | null>("suggest_memory_from_message", {
        conversationId,
        messageId,
    });
}
