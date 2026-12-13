import { invoke } from '@tauri-apps/api/core';

import type { PlaybackState, PlayOptions, PlayVideoResponse, SavedProgress } from '@/types/playback';
import type { VideoItem } from '@/types/video';

export async function playVideo(
  video: VideoItem,
  options: PlayOptions,
): Promise<PlayVideoResponse> {
  return await invoke<PlayVideoResponse>('play_video', {
    request: {
      videoId: video.id,
      filePath: video.filePath,
      playerMode: options.playerMode,
      startPosition: options.startPosition ?? 0,
      mpvPath: options.mpvPath ?? null,
    },
  });
}

export async function saveProgress(
  videoId: number,
  position: number,
  duration: number,
): Promise<SavedProgress> {
  return await invoke<SavedProgress>('save_progress', { videoId, position, duration });
}

export async function getPlaybackState(sessionId: string): Promise<PlaybackState> {
  return await invoke<PlaybackState>('get_playback_state', { sessionId });
}

export async function stopPlayback(sessionId: string): Promise<void> {
  await invoke('stop_playback', { sessionId });
}

export async function resetProgress(videoId: number): Promise<void> {
  await invoke('reset_progress', { videoId });
}

export async function markFinished(videoId: number): Promise<void> {
  await invoke('mark_finished', { videoId });
}
