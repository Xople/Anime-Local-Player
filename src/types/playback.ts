export interface PlayOptions {
  startPosition?: number;
  mpvPath?: string | null;
}

export interface PlayVideoRequest {
  videoId: number;
  filePath: string;
  startPosition?: number;
  mpvPath?: string | null;
}

export interface PlayVideoResponse {
  sessionId: string;
  ipcPath: string;
}

export interface PlaybackState {
  sessionId: string;
  timePos: number | null;
  duration: number | null;
  paused: boolean | null;
  isRunning: boolean;
}
