export type PlayerMode = 'system' | 'custom' | 'vlc' | 'windows-media-player';

export interface AppSettings {
  playerMode: PlayerMode;
  customMpvPath: string;
  autoResume: boolean;
  finishThresholdPercent: number;
  finishRemainingSeconds: number;
  progressSaveIntervalSeconds: number;
  skipFiller: boolean;
  onlineFiller: boolean;
}

export const DEFAULT_SETTINGS: AppSettings = {
  playerMode: 'system',
  customMpvPath: '',
  autoResume: true,
  finishThresholdPercent: 90,
  finishRemainingSeconds: 120,
  progressSaveIntervalSeconds: 15,
  skipFiller: false,
  onlineFiller: false,
};
