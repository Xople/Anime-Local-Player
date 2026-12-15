import { defineStore } from 'pinia';

import {
  getFolders,
  getVideos,
  importFolder,
  pickFolder,
  relinkFolder,
  removeFolder,
  rescanFolder,
} from '@/services/libraryService';
import { getErrorMessage } from '@/services/errors';
import { markFinished, resetProgress } from '@/services/playbackService';
import type { LibraryFolder, LibraryFolderSummary, ScanSource } from '@/types/folder';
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
  categoryFilter: string | null;
  scanDraft: ScanSource[] | null;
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
    categoryFilter: null,
    scanDraft: null,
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
    categoryNames: (state) => [...new Set(state.folders.map(folder => folder.category))]
      .sort((a, b) => a && b ? a.localeCompare(b) : b.length - a.length),
    categoryFolders: (state) => state.categoryFilter === null ? state.folders :
      state.folders.filter(folder => folder.category === state.categoryFilter),
    categoryVideos(): VideoItem[] {
      if (this.categoryFilter === null) return this.videos;
      const ids = new Set(this.categoryFolders.map(folder => folder.id));
      return this.videos.filter(video => ids.has(video.folderId));
    },
    categorySeries(): LibrarySeries[] {
      if (this.categoryFilter === null) return this.seriesCatalog;
      return this.seriesCatalog.filter(show => show.folder.category === this.categoryFilter);
    },
    filteredSeries(): LibrarySeries[] {
      const query = this.searchQuery.trim().toLowerCase();
      return this.categorySeries.filter((show) => !query ||
        show.title.toLowerCase().includes(query) ||
        show.episodes.some(({ video }) => video.title.toLowerCase().includes(query)),
      );
    },
    selectedFolder: (state) =>
      state.folders.find((folder) => folder.id === state.selectedFolderId) ?? null,
    libraryFolders(): LibraryFolderSummary[] {
      const counts = new Map<number, number>();

      for (const video of this.categoryVideos) {
        counts.set(video.folderId, (counts.get(video.folderId) ?? 0) + 1);
      }

      return this.categoryFolders.map((folder) => ({
        folder,
        videoCount: counts.get(folder.id) ?? 0,
      }));
    },
    selectedFolderVideos(): VideoItem[] {
      const query = this.searchQuery.trim().toLowerCase();

      return this.categorySeries.flatMap((show) => show.episodes.map(({ video }) => video)).filter((video) => {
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
    selectedFolderSequence(): VideoItem[] {
      return this.categoryVideos.filter(video => this.selectedFolderId === null || video.folderId === this.selectedFolderId);
    },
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
    setCategoryFilter(category: string | null) {
      this.categoryFilter = category;
      this.setSelectedFolder(null);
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

      if (this.categoryFilter !== null && !this.categoryNames.includes(this.categoryFilter)) {
        this.categoryFilter = null;
      }
      if (this.selectedFolderId !== null && !this.categoryFolders.some(folder => folder.id === this.selectedFolderId)) {
        this.setSelectedFolder(null);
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
      if (this.scanDraft || this.importProgress.active) return;
      this.error = null;
      try {
        const path = await pickFolder();
        if (!path) return;
        const existing = this.folders.find(folder => folder.path === path);
        this.scanDraft = [{
          id: null, path, name: existing?.name ?? (path.split(/[\\/]/).pop() || path),
          category: existing?.category ?? this.categoryFilter ?? '',
        }];
      } catch (error) {
        this.error = getErrorMessage(error, 'Unable to select a folder.');
      }
    },
    rescan(folderId?: number) {
      const sources = this.folders.filter(folder => folderId === undefined || folder.id === folderId);
      if (sources.length && !this.importProgress.active) {
        this.scanDraft = sources.map(({ id, path, name, category }) => ({ id, path, name, category }));
      }
    },
    async confirmScan(sources: ScanSource[]) {
      this.scanDraft = null;
      const first = sources[0];
      if (!first) return;
      if (first.id === null) {
        await this.runFolderOperation('Importing folder…', 'Unable to import folder.', async () => {
          const result = await importFolder(first.path, first.category);
          if (this.categoryFilter !== null) this.setCategoryFilter(first.category);
          else this.setSelectedFolder(null);
          return result.folderName + ' imported · ' + result.videoCount + ' videos';
        });
        return;
      }
      await this.runFolderOperation('Rescanning folders…', 'Unable to rescan folders.', async () => {
        const failures: string[] = [];
        for (const folder of sources) {
          if (folder.id === null) continue;
          try {
            await rescanFolder(folder.id, folder.category);
            if (folder.id === this.selectedFolderId && this.categoryFilter !== null) {
              this.categoryFilter = folder.category;
            }
          } catch (error) {
            if (sources.length === 1) throw error;
            failures.push(folder.name);
          }
        }
        if (failures.length) {
          await this.refreshLibrary();
          throw new Error('Could not rescan ' + failures.join(', ') + '. Check the drive or relink the folder.');
        }
        return sources.length === 1 ? first.name + ' rescanned.' : 'Folders rescanned.';
      });
    },
    async relink(folderId: number) {
      await this.runFolderOperation('Choose the new folder location…', 'Unable to relink folder.', async () => {
        const result = await relinkFolder(folderId);
        return result ? result.folderName + ' reconnected. Watch progress kept.' : null;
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
