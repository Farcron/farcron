import { invoke } from "@tauri-apps/api/core";
import type { Message } from "./conversations";

export interface GeneratedResponse {
    content: string;
    provider: string;
    model: string;
    message: Message;
}

export interface ModelConnectionTest {
    provider: string;
    model: string;
    content: string;
}

export function generateResponse(
    conversationId: string,
): Promise<GeneratedResponse> {
    return invoke<GeneratedResponse>("generate_response", {
        conversationId,
    });
}

export function testModelConnection(): Promise<ModelConnectionTest> {
    return invoke<ModelConnectionTest>("test_model_connection");
}
