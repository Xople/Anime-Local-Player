import { defineStore } from 'pinia';

import {
  getFolders,
  getVideos,
  importFolder,
  relinkFolder,
  removeFolder,
  rescanFolder,
} from '@/services/libraryService';
import { getErrorMessage } from '@/services/errors';
import { markFinished, resetProgress } from '@/services/playbackService';
import type { LibraryFolder, LibraryFolderSummary } from '@/types/folder';
import type { SavedProgress } from '@/types/playback';
import {
  EMPTY_IMPORT_PROGRESS,
  type ImportProgress,
  type ImportProgressPayload,
} from '@/types/library';
import type { FillerFilter, VideoItem, WatchStatus } from '@/types/video';
import { buildSeriesCatalog, watchedTime, type LibrarySeries } from '@/utils/series';

let libraryRequest = 0;
let progressRevision = 0;
const recentProgress = new Map<number, { revision: number; progress: SavedProgress }>();

function withProgress(video: VideoItem, progress: SavedProgress): VideoItem {
  return {
    ...video,
    ...progress,
    status: video.isMissing ? 'missing' : progress.isFinished ? 'finished' :
      progress.watchedPercent > 0 ? 'watching' : 'new',
  };
}

interface LibraryState {
  folders: LibraryFolder[];
  videos: VideoItem[];
  searchQuery: string;
  statusFilter: WatchStatus | 'all';
  fillerFilter: FillerFilter;
  selectedFolderId: number | null;
  loading: boolean;
  error: string | null;
  importProgress: ImportProgress;
  notification: string | null;
}

export const useLibraryStore = defineStore('library', {
  state: (): LibraryState => ({
    folders: [],
    videos: [],
    searchQuery: '',
    statusFilter: 'all',
    fillerFilter: 'all',
    selectedFolderId: null,
    loading: false,
    error: null,
    importProgress: { ...EMPTY_IMPORT_PROGRESS },
    notification: null,
  }),
  getters: {
    hasFolders: (state) => state.folders.length > 0,
    seriesCatalog: (state) => buildSeriesCatalog(state.folders, state.videos),
    seriesByVideo(): Map<number, LibrarySeries> {
      const series = new Map<number, LibrarySeries>();
      for (const show of this.seriesCatalog) {
        for (const { video } of show.episodes) series.set(video.id, show);
      }
      return series;
    },
    filteredSeries(): LibrarySeries[] {
      const query = this.searchQuery.trim().toLowerCase();
      return this.seriesCatalog.filter((show) => !query ||
        show.title.toLowerCase().includes(query) ||
        show.episodes.some(({ video }) => video.title.toLowerCase().includes(query)),
      );
    },
    selectedFolder: (state) =>
      state.folders.find((folder) => folder.id === state.selectedFolderId) ?? null,
    filteredVideos: (state) => {
      const query = state.searchQuery.trim().toLowerCase();

      return state.videos.filter((video) => {
        const matchesSearch =
          query.length === 0 || video.title.toLowerCase().includes(query);
        const matchesStatus =
          state.statusFilter === 'all' || video.status === state.statusFilter;
        const matchesFiller =
          state.fillerFilter === 'all' ||
          (state.fillerFilter === 'hide-filler' && !video.isFiller) ||
          (state.fillerFilter === 'filler-only' && video.isFiller);

        return matchesSearch && matchesStatus && matchesFiller;
      });
    },
    libraryFolders(): LibraryFolderSummary[] {
      const counts = new Map<number, number>();
      const latest = new Map<number, VideoItem>();

      for (const video of this.videos) {
        counts.set(video.folderId, (counts.get(video.folderId) ?? 0) + 1);

        if (video.watchedPercent <= 0 || video.isFinished || video.isMissing) {
          continue;
        }

        const current = latest.get(video.folderId);
        const videoTime = watchedTime(video.lastWatchedAt);
        const currentTime = watchedTime(current?.lastWatchedAt ?? null);

        if (!current || videoTime >= currentTime) {
          latest.set(video.folderId, video);
        }
      }

      return this.folders.map((folder) => ({
        folder,
        videoCount: counts.get(folder.id) ?? 0,
        lastWatchedVideo: latest.get(folder.id) ?? null,
      }));
    },
    selectedFolderVideos(): VideoItem[] {
      const query = this.searchQuery.trim().toLowerCase();

      return this.seriesCatalog.flatMap((show) => show.episodes.map(({ video }) => video)).filter((video) => {
        const matchesFolder =
          this.selectedFolderId === null || video.folderId === this.selectedFolderId;
        const matchesSearch =
          query.length === 0 || video.title.toLowerCase().includes(query);
        const matchesStatus =
          this.statusFilter === 'all' || video.status === this.statusFilter;
        const matchesFiller =
          this.fillerFilter === 'all' ||
          (this.fillerFilter === 'hide-filler' && !video.isFiller) ||
          (this.fillerFilter === 'filler-only' && video.isFiller);

        return matchesFolder && matchesSearch && matchesStatus && matchesFiller;
      });
    },
    selectedFolderSequence: (state) =>
      state.videos.filter(
        (video) =>
          state.selectedFolderId === null || video.folderId === state.selectedFolderId,
      ),
    selectedFolderFillerCount(): number {
      return this.selectedFolderSequence.filter((video) => video.isFiller).length;
    },
    continueWatching: (state) =>
      state.videos
        .filter(
          (video) =>
            video.watchedPercent > 0 && !video.isFinished && !video.isMissing,
        )
        .sort((a, b) => {
          const left = watchedTime(a.lastWatchedAt);
          const right = watchedTime(b.lastWatchedAt);

          return right - left;
        }),
  },
  actions: {
    setSearchQuery(query: string) {
      this.searchQuery = query;
    },
    setStatusFilter(status: WatchStatus | 'all') {
      this.statusFilter = status;
    },
    setFillerFilter(filter: FillerFilter) {
      this.fillerFilter = filter;
    },
    setSelectedFolder(folderId: number | null) {
      this.selectedFolderId = folderId;

      if (this.fillerFilter !== 'all' && this.selectedFolderFillerCount === 0) {
        this.fillerFilter = 'all';
      }
    },
    async fetchLibrary() {
      const request = ++libraryRequest;
      const revision = progressRevision;
      const [folders, videos] = await Promise.all([getFolders(), getVideos()]);
      if (request !== libraryRequest) return;
      this.folders = folders;
      this.videos = videos.map((video) => {
        const newer = recentProgress.get(video.id);
        return newer && newer.revision > revision ? withProgress(video, newer.progress) : video;
      });
      for (const [id, write] of recentProgress) {
        if (write.revision <= revision) recentProgress.delete(id);
      }

      if (
        this.selectedFolderId !== null &&
        !folders.some((folder) => folder.id === this.selectedFolderId)
      ) {
        this.selectedFolderId = null;
      }
    },
    applySavedProgress(videoId: number, progress: SavedProgress) {
      recentProgress.set(videoId, { progress, revision: ++progressRevision });
      const index = this.videos.findIndex((video) => video.id === videoId);
      if (index >= 0) this.videos[index] = withProgress(this.videos[index], progress);
    },
    async loadLibrary() {
      this.loading = true;
      this.error = null;

      try {
        await this.fetchLibrary();
      } catch (error) {
        this.error = getErrorMessage(error, 'Unable to load library.');
      } finally {
        this.loading = false;
      }
    },
    async refreshLibrary() {
      try {
        await this.fetchLibrary();
      } catch (error) {
        this.error = getErrorMessage(error, 'Unable to refresh library.');
      }
    },
    setImportProgress(payload: ImportProgressPayload) {
      this.importProgress = {
        active: true,
        phase: payload.phase,
        percent: payload.percent,
        message: payload.message,
        folderName: payload.folderName,
        videoCount: payload.videoCount,
        processed: payload.processed,
        total: payload.total,
        done: payload.done,
      };

    },
    dismissNotification() {
      this.notification = null;
    },
    startImportProgress(message: string) {
      this.importProgress = {
        ...EMPTY_IMPORT_PROGRESS,
        active: true,
        phase: 'scanning',
        percent: null,
        message,
      };
    },
    clearImportProgress() {
      this.importProgress = { ...EMPTY_IMPORT_PROGRESS };
    },
    async runFolderOperation(
      message: string,
      fallback: string,
      operation: () => Promise<string | null>,
    ) {
      if (this.importProgress.active) return;
      this.error = null;
      this.startImportProgress(message);
      try {
        const notification = await operation();
        if (notification) {
          await this.refreshLibrary();
          this.notification = notification;
        }
      } catch (error) {
        this.error = getErrorMessage(error, fallback);
      } finally {
        this.clearImportProgress();
      }
    },
    async importSelectedFolder() {
      await this.runFolderOperation('Selecting a folder…', 'Unable to import folder.', async () => {
        const result = await importFolder();
        return result ? result.folderName + ' imported · ' + result.videoCount + ' videos' : null;
      });
    },
    async rescan(folderId: number) {
      await this.runFolderOperation('Rescanning folder…', 'Unable to rescan folder.', async () => {
        const result = await rescanFolder(folderId);
        return result.folderName + ' rescanned.';
      });
    },
    async relink(folderId: number) {
      await this.runFolderOperation('Choose the new folder location…', 'Unable to relink folder.', async () => {
        const result = await relinkFolder(folderId);
        return result ? result.folderName + ' reconnected. Watch progress kept.' : null;
      });
    },
    async rescanAll() {
      await this.runFolderOperation('Rescanning folders…', 'Unable to rescan folders.', async () => {
        const failures: string[] = [];
        for (const folder of this.folders) {
          try {
            await rescanFolder(folder.id);
          } catch {
            failures.push(folder.name);
          }
        }
        if (failures.length > 0) {
          await this.refreshLibrary();
          throw new Error('Could not rescan ' + failures.join(', ') + '. Check the drive or relink the folder.');
        }
        return 'Folders rescanned.';
      });
    },
    async remove(folderId: number) {
      this.loading = true;
      this.error = null;

      try {
        await removeFolder(folderId);
        await this.loadLibrary();
      } catch (error) {
        this.error = getErrorMessage(error, 'Unable to remove folder.');
      } finally {
        this.loading = false;
      }
    },
    async markVideoFinished(videoId: number) {
      this.error = null;

      try {
        await markFinished(videoId);
        await this.loadLibrary();
      } catch (error) {
        this.error = getErrorMessage(error, 'Unable to mark video as finished.');
      }
    },
    async resetVideoProgress(videoId: number) {
      this.error = null;

      try {
        await resetProgress(videoId);
        await this.loadLibrary();
      } catch (error) {
        this.error = getErrorMessage(error, 'Unable to reset progress.');
      }
    },
  },
});
