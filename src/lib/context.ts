import { invoke } from "@tauri-apps/api/core";
import type { Message } from "./conversations";
import type { Memory } from "./memories";

export interface ContextPackage {
    conversationId: string;
    messages: Message[];
    memories: Memory[];
    messageCount: number;
    memoryCount: number;
}

export function buildContext(
    conversationId: string,
    query: string,
    messageLimit = 12,
    memoryLimit = 10,
): Promise<ContextPackage> {
    return invoke<ContextPackage>("build_context", {
        conversationId,
        query,
        messageLimit,
        memoryLimit,
    });
}
