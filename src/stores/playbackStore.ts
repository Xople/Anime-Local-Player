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

const PLAYBACK_POLL_INTERVAL_MS = 5000;
const MIN_PROGRESS_SAVE_INTERVAL_SECONDS = 900;

interface PlaybackState {
  activeSessionId: string | null;
  currentVideoId: number | null;
  currentPosition: number | null;
  currentDuration: number | null;
  nextPromptVideoId: number | null;
  playbackSequenceIds: number[];
  polling: boolean;
  pollInFlight: boolean;
  pollTimer: number | null;
  lastProgressSaveAt: number | null;
  progressSaveIntervalSeconds: number;
  finishThresholdPercent: number;
  finishRemainingSeconds: number;
  error: string | null;
}

export const usePlaybackStore = defineStore('playback', {
  state: (): PlaybackState => ({
    activeSessionId: null,
    currentVideoId: null,
    currentPosition: null,
    currentDuration: null,
    nextPromptVideoId: null,
    playbackSequenceIds: [],
    polling: false,
    pollInFlight: false,
    pollTimer: null,
    lastProgressSaveAt: null,
    progressSaveIntervalSeconds: MIN_PROGRESS_SAVE_INTERVAL_SECONDS,
    finishThresholdPercent: 90,
    finishRemainingSeconds: 120,
    error: null,
  }),
  actions: {
    async startPlayback(video: VideoItem, settings: AppSettings, sequenceVideos: VideoItem[] = []) {
      await this.saveCurrentProgress(true);
      this.stopPolling();
      this.error = null;
      this.nextPromptVideoId = null;
      this.playbackSequenceIds = normalizePlaybackSequence(video, sequenceVideos);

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

        if (response.sessionId) {
          this.activeSessionId = response.sessionId;
          this.currentVideoId = video.id;
          this.currentPosition = null;
          this.currentDuration = null;
          this.lastProgressSaveAt = Date.now();
          this.progressSaveIntervalSeconds = Math.max(
            MIN_PROGRESS_SAVE_INTERVAL_SECONDS,
            settings.progressSaveIntervalSeconds,
          );
          this.finishThresholdPercent = settings.finishThresholdPercent;
          this.finishRemainingSeconds = settings.finishRemainingSeconds;
          this.startPolling(video.id);
        } else {
          this.clearActiveSession();
        }
      } catch (error) {
        this.error = getErrorMessage(error, 'Unable to start playback.');
        throw error;
      }
    },
    startPolling(videoId: number) {
      this.stopPolling();
      this.polling = true;

      this.pollTimer = window.setInterval(() => {
        void this.pollPlayback(videoId);
      }, PLAYBACK_POLL_INTERVAL_MS);

      void this.pollPlayback(videoId);
    },
    async pollPlayback(videoId: number) {
      if (!this.activeSessionId) {
        this.stopPolling();
        return;
      }

      if (this.pollInFlight) {
        return;
      }

      this.pollInFlight = true;

      try {
        const state = await getPlaybackState(this.activeSessionId);

        if (typeof state.timePos === 'number' && typeof state.duration === 'number') {
          this.currentPosition = state.timePos;
          this.currentDuration = state.duration;
          this.updateNextPrompt(videoId, state.timePos, state.duration);
        }

        if (!state.isRunning) {
          await this.saveCurrentProgress(true);
          this.clearActiveSession();
          return;
        }

        await this.saveCurrentProgress(false);
      } catch (error) {
        this.error = getErrorMessage(error, 'Unable to read playback state.');
      } finally {
        this.pollInFlight = false;
      }
    },
    async saveCurrentProgress(force: boolean) {
      if (
        this.currentVideoId === null ||
        typeof this.currentPosition !== 'number' ||
        typeof this.currentDuration !== 'number'
      ) {
        return;
      }

      const now = Date.now();
      const intervalMs =
        Math.max(MIN_PROGRESS_SAVE_INTERVAL_SECONDS, this.progressSaveIntervalSeconds) *
        1000;

      if (!force && this.lastProgressSaveAt !== null && now - this.lastProgressSaveAt < intervalMs) {
        return;
      }

      try {
        await saveProgress(this.currentVideoId, this.currentPosition, this.currentDuration);
        this.lastProgressSaveAt = now;
        await useLibraryStore().loadLibrary();
      } catch (error) {
        this.error = getErrorMessage(error, 'Unable to save playback progress.');
      }
    },
    updateNextPrompt(videoId: number, position: number, duration: number) {
      if (duration <= 0) {
        return;
      }

      const watchedPercent = (position / duration) * 100;
      const remainingSeconds = duration - position;
      const nearEnd =
        watchedPercent >= this.finishThresholdPercent ||
        remainingSeconds <= this.finishRemainingSeconds;

      if (nearEnd) {
        this.nextPromptVideoId = videoId;
      } else if (this.nextPromptVideoId === videoId) {
        this.nextPromptVideoId = null;
      }
    },
    async stopActivePlayback() {
      await this.saveCurrentProgress(true);

      if (this.activeSessionId) {
        await stopPlayback(this.activeSessionId);
      }

      this.clearActiveSession();
    },
    stopPolling() {
      if (this.pollTimer !== null) {
        window.clearInterval(this.pollTimer);
        this.pollTimer = null;
      }

      this.polling = false;
    },
    clearActiveSession() {
      this.stopPolling();
      this.activeSessionId = null;
      this.currentVideoId = null;
      this.currentPosition = null;
      this.currentDuration = null;
      this.lastProgressSaveAt = null;
      this.pollInFlight = false;
    },
    clearSession() {
      this.clearActiveSession();
      this.nextPromptVideoId = null;
      this.playbackSequenceIds = [];
      this.error = null;
    },
  },
});

function normalizePlaybackSequence(video: VideoItem, sequenceVideos: VideoItem[]) {
  const sequenceIds = sequenceVideos
    .filter((item) => !item.isMissing)
    .map((item) => item.id);

  if (sequenceIds.includes(video.id)) {
    return sequenceIds;
  }

  return [video.id, ...sequenceIds.filter((id) => id !== video.id)];
}
