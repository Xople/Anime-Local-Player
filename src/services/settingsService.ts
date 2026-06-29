import { invoke } from '@tauri-apps/api/core';

import type { AppSettings } from '@/types/settings';

export async function getSettings(): Promise<AppSettings> {
  return await invoke<AppSettings>('get_settings');
}

export async function updateSettings(settings: AppSettings): Promise<void> {
  await invoke('update_settings', {
    settings: {
      playerMode: settings.playerMode,
      customMpvPath: settings.customMpvPath,
      autoResume: settings.autoResume,
      finishThresholdPercent: settings.finishThresholdPercent,
      finishRemainingSeconds: settings.finishRemainingSeconds,
      progressSaveIntervalSeconds: settings.progressSaveIntervalSeconds,
    },
  });
}

export async function browseMpvExecutable(): Promise<string | null> {
  return await invoke<string | null>('pick_mpv_executable');
}

export async function testMpvPath(path?: string): Promise<string> {
  const mpvPath = path?.trim() ? path : null;
  return await invoke<string>('test_mpv', { mpvPath });
}
