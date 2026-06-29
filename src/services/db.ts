import { invoke } from '@tauri-apps/api/core';

export async function initializeDatabase(): Promise<void> {
  await invoke('initialize_database');
}
