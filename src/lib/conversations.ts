import { invoke } from "@tauri-apps/api/core";

export type MessageRole = "user" | "assistant" | "system" | "tool";

export interface Conversation {
    id: string;
    title: string;
    createdAt: string;
    updatedAt: string;
}

export interface Message {
    id: string;
    conversationId: string;
    role: MessageRole;
    content: string;
    createdAt: string;
}

// Create a new conversation.
export function createConversation(
    title = "New conversation",
): Promise<Conversation> {
    return invoke<Conversation>("create_conversation", {
        title,
    });
}

// Retrieve recent conversations.
export function listConversations(limit = 50): Promise<Conversation[]> {
    return invoke<Conversation[]>("list_conversations", {
        limit,
    });
}

// Save a message.
export function saveMessage(
    conversationId: string,
    role: MessageRole,
    content: string,
): Promise<Message> {
    return invoke<Message>("save_message", {
        conversationId,
        role,
        content,
    });
}

// Retrieve messages belonging to a conversation.
export function getMessages(conversationId: string): Promise<Message[]> {
    return invoke<Message[]>("get_messages", {
        conversationId,
    });
}
