import { invoke } from "@tauri-apps/api/core";

export interface DatabaseStatus {
    connected: boolean;
    schemaVersion: number;
}

export async function getDatabaseStatus(): Promise<DatabaseStatus> {
    return invoke<DatabaseStatus>("get_database_status");
}
