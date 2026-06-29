import { defineStore } from 'pinia';

import {
  getPlaybackState,
  playVideo,
  saveProgress,
  stopPlayback,
} from '@/services/playbackService';
import { getErrorMessage } from '@/services/errors';
import type { AppSettings } from '@/types/settings';
import type { VideoItem } from '@/types/video';
import { useLibraryStore } from './libraryStore';

interface PlaybackState {
  activeSessionId: string | null;
  currentVideoId: number | null;
  polling: boolean;
  pollTimer: number | null;
  error: string | null;
}

export const usePlaybackStore = defineStore('playback', {
  state: (): PlaybackState => ({
    activeSessionId: null,
    currentVideoId: null,
    polling: false,
    pollTimer: null,
    error: null,
  }),
  actions: {
    async startPlayback(video: VideoItem, settings: AppSettings) {
      this.stopPolling();
      this.error = null;

      const shouldResume =
        settings.autoResume && video.lastPosition > 30 && !video.isFinished;
      const mpvPath =
        settings.playerMode === 'custom' ? settings.customMpvPath.trim() || null : null;

      try {
        const response = await playVideo(video, {
          playerMode: settings.playerMode,
          startPosition: shouldResume ? video.lastPosition : 0,
          mpvPath,
        });

        if (response.trackingSupported && response.sessionId) {
          this.activeSessionId = response.sessionId;
          this.currentVideoId = video.id;
          this.startPolling(video.id, settings.progressSaveIntervalSeconds);
        } else {
          this.activeSessionId = null;
          this.currentVideoId = null;
        }
      } catch (error) {
        this.error = getErrorMessage(error, 'Unable to start playback.');
        throw error;
      }
    },
    startPolling(videoId: number, intervalSeconds: number) {
      this.stopPolling();
      this.polling = true;

      const intervalMs = Math.max(1, intervalSeconds) * 1000;
      this.pollTimer = window.setInterval(() => {
        void this.pollPlayback(videoId);
      }, intervalMs);

      void this.pollPlayback(videoId);
    },
    async pollPlayback(videoId: number) {
      if (!this.activeSessionId) {
        this.stopPolling();
        return;
      }

      try {
        const state = await getPlaybackState(this.activeSessionId);

        if (!state.isRunning) {
          this.clearSession();
          return;
        }

        if (typeof state.timePos === 'number' && typeof state.duration === 'number') {
          await saveProgress(videoId, state.timePos, state.duration);
          await useLibraryStore().loadLibrary();
        }
      } catch (error) {
        this.error = getErrorMessage(error, 'Unable to read playback state.');
      }
    },
    async stopActivePlayback() {
      if (this.activeSessionId) {
        await stopPlayback(this.activeSessionId);
      }

      this.clearSession();
    },
    stopPolling() {
      if (this.pollTimer !== null) {
        window.clearInterval(this.pollTimer);
        this.pollTimer = null;
      }

      this.polling = false;
    },
    clearSession() {
      this.stopPolling();
      this.activeSessionId = null;
      this.currentVideoId = null;
      this.error = null;
    },
  },
});
