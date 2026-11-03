export type PlayerMode = 'system' | 'custom' | 'vlc' | 'windows-media-player';

export interface AppSettings {
  playerMode: PlayerMode;
  customMpvPath: string;
  autoResume: boolean;
  finishThresholdPercent: number;
  finishRemainingSeconds: number;
  progressSaveIntervalSeconds: number;
}

export const DEFAULT_SETTINGS: AppSettings = {
  playerMode: 'system',
  customMpvPath: '',
  autoResume: true,
  finishThresholdPercent: 90,
  finishRemainingSeconds: 120,
  progressSaveIntervalSeconds: 900,
};
