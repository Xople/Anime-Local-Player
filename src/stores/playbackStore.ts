import { defineStore } from 'pinia';

import { getErrorMessage } from '@/services/errors';
import { getPlaybackState, playVideo, saveProgress, stopPlayback } from '@/services/playbackService';
import type { PlaybackState } from '@/types/playback';
import type { AppSettings } from '@/types/settings';
import type { VideoItem } from '@/types/video';
import { useLibraryStore } from './libraryStore';

const POLL_INTERVAL_MS = 5000;

interface PositionSample {
  position: number;
  duration: number;
}

let pendingPoll: Promise<void> | undefined;

export const usePlaybackStore = defineStore('playback', {
  state: () => ({
    activeSessionId: null as string | null,
    currentVideoId: null as number | null,
    currentPosition: null as number | null,
    currentDuration: null as number | null,
    currentPaused: false,
    nextPromptVideoId: null as number | null,
    dismissedNextVideoId: null as number | null,
    transitioning: false,
    pollTimer: null as number | null,
    lastSaved: null as PositionSample | null,
    lastProgressSaveAt: 0,
    progressSaveIntervalSeconds: 15,
    finishThresholdPercent: 90,
    finishRemainingSeconds: 120,
    error: null as string | null,
  }),
  actions: {
    async startPlayback(video: VideoItem, settings: AppSettings, resume = settings.autoResume) {
      if (this.transitioning) return;
      this.transitioning = true;
      this.error = null;
      try {
        await pendingPoll;
        await this.checkpointActivePlayback();
        const current = useLibraryStore().videos.find((item) => item.id === video.id) ?? video;
        const shouldResume = resume && current.lastPosition > 0 && !current.isFinished;
        const response = await playVideo(current, {
          playerMode: settings.playerMode,
          startPosition: shouldResume ? current.lastPosition : 0,
          mpvPath: settings.playerMode === 'custom' ? settings.customMpvPath.trim() || null : null,
        });

        this.clearActiveSession();
        this.nextPromptVideoId = null;
        this.dismissedNextVideoId = null;
        if (response.sessionId) {
          this.activeSessionId = response.sessionId;
          this.currentVideoId = current.id;
          this.lastProgressSaveAt = Date.now();
          this.progressSaveIntervalSeconds = settings.progressSaveIntervalSeconds;
          this.finishThresholdPercent = settings.finishThresholdPercent;
          this.finishRemainingSeconds = settings.finishRemainingSeconds;
          this.pollTimer = window.setInterval(() => this.schedulePoll(), POLL_INTERVAL_MS);
        }
      } catch (error) {
        this.error = getErrorMessage(error, 'Unable to start playback.');
        throw error;
      } finally {
        this.transitioning = false;
        this.schedulePoll();
      }
    },
    schedulePoll() {
      if (!this.activeSessionId || this.transitioning || pendingPoll) return;
      pendingPoll = this.pollPlayback(this.activeSessionId).finally(() => { pendingPoll = undefined; });
    },
    async pollPlayback(sessionId: string) {
      try {
        const state = await getPlaybackState(sessionId);
        if (this.activeSessionId !== sessionId) return;
        this.acceptSample(state);
        await this.saveCurrentProgress(!state.isRunning || state.paused === true);
        if (!state.isRunning) this.clearActiveSession();
      } catch (error) {
        this.error = getErrorMessage(error, 'Unable to read playback state.');
      }
    },
    acceptSample(state: PlaybackState) {
      this.currentPaused = state.paused ?? this.currentPaused;
      const { timePos, duration } = state;
      if (timePos === null || duration === null || !Number.isFinite(timePos) ||
        !Number.isFinite(duration) || timePos < 0 || duration <= 0 ||
        (timePos === 0 && this.currentPosition === null)) return;

      this.currentPosition = timePos;
      this.currentDuration = duration;
      const watchedPercent = (timePos / duration) * 100;
      const nearEnd = watchedPercent >= this.finishThresholdPercent ||
        (watchedPercent >= 50 && duration - timePos <= this.finishRemainingSeconds);
      const id = this.currentVideoId;
      this.nextPromptVideoId = nearEnd && id !== this.dismissedNextVideoId ? id : null;
    },
    async saveCurrentProgress(force: boolean) {
      const { currentVideoId, currentPosition, currentDuration, lastSaved } = this;
      if (currentVideoId === null || currentPosition === null || currentDuration === null) return;
      if (lastSaved?.position === currentPosition && lastSaved.duration === currentDuration) return;
      const now = Date.now();
      if (!force && now - this.lastProgressSaveAt < this.progressSaveIntervalSeconds * 1000) return;

      try {
        const progress = await saveProgress(currentVideoId, currentPosition, currentDuration);
        useLibraryStore().applySavedProgress(currentVideoId, progress);
        this.lastSaved = { position: currentPosition, duration: currentDuration };
        this.lastProgressSaveAt = now;
      } catch (error) {
        this.error = getErrorMessage(error, 'Unable to save playback progress.');
      }
    },
    async checkpointActivePlayback() {
      if (!this.activeSessionId) return;
      try {
        this.acceptSample(await getPlaybackState(this.activeSessionId));
      } catch {
        // The last sampled position can still be saved after the player closes.
      }
      await this.saveCurrentProgress(true);
    },
    dismissNextPrompt() {
      this.dismissedNextVideoId = this.nextPromptVideoId;
      this.nextPromptVideoId = null;
    },
    async stopActivePlayback() {
      if (this.transitioning || !this.activeSessionId) return;
      this.transitioning = true;
      this.error = null;
      try {
        await pendingPoll;
        await this.checkpointActivePlayback();
        if (this.activeSessionId) await stopPlayback(this.activeSessionId);
        this.clearActiveSession();
        this.nextPromptVideoId = null;
      } catch (error) {
        this.error = getErrorMessage(error, 'Unable to stop playback.');
        throw error;
      } finally {
        this.transitioning = false;
      }
    },
    clearActiveSession() {
      if (this.pollTimer !== null) window.clearInterval(this.pollTimer);
      this.pollTimer = null;
      this.activeSessionId = null;
      this.currentVideoId = null;
      this.currentPosition = null;
      this.currentDuration = null;
      this.currentPaused = false;
      this.lastSaved = null;
    },
  },
});
