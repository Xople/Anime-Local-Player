import type { PlayerMode } from './settings';

export interface PlayOptions {
  playerMode: PlayerMode;
  startPosition?: number;
  mpvPath?: string | null;
}

export interface PlayVideoRequest {
  videoId: number;
  filePath: string;
  playerMode: PlayerMode;
  startPosition?: number;
  mpvPath?: string | null;
}

export interface PlayVideoResponse {
  sessionId: string | null;
  ipcPath: string | null;
  trackingSupported: boolean;
  playerLabel: string;
}

export interface PlaybackState {
  sessionId: string;
  timePos: number | null;
  duration: number | null;
  paused: boolean | null;
  isRunning: boolean;
}

export interface SavedProgress {
  lastPosition: number;
  duration: number;
  watchedPercent: number;
  isFinished: boolean;
  lastWatchedAt: string;
}
