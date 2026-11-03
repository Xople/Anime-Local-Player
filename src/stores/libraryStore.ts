import { defineStore } from 'pinia';

import {
  getFolders,
  getVideos,
  importFolder,
  removeFolder,
  rescanFolder,
} from '@/services/libraryService';
import { getErrorMessage } from '@/services/errors';
import { markFinished, resetProgress } from '@/services/playbackService';
import type { LibraryFolder } from '@/types/folder';
import type { VideoItem, WatchStatus } from '@/types/video';

interface LibraryState {
  folders: LibraryFolder[];
  videos: VideoItem[];
  searchQuery: string;
  statusFilter: WatchStatus | 'all';
  selectedFolderId: number | null;
  loading: boolean;
  error: string | null;
}

export const useLibraryStore = defineStore('library', {
  state: (): LibraryState => ({
    folders: [],
    videos: [],
    searchQuery: '',
    statusFilter: 'all',
    selectedFolderId: null,
    loading: false,
    error: null,
  }),
  getters: {
    hasFolders: (state) => state.folders.length > 0,
    selectedFolder: (state) =>
      state.folders.find((folder) => folder.id === state.selectedFolderId) ?? null,
    filteredVideos: (state) => {
      const query = state.searchQuery.trim().toLowerCase();

      return state.videos.filter((video) => {
        const matchesSearch =
          query.length === 0 || video.title.toLowerCase().includes(query);
        const matchesStatus =
          state.statusFilter === 'all' || video.status === state.statusFilter;

        return matchesSearch && matchesStatus;
      });
    },
    selectedFolderVideos: (state) => {
      const query = state.searchQuery.trim().toLowerCase();

      return state.videos.filter((video) => {
        const matchesFolder =
          state.selectedFolderId === null || video.folderId === state.selectedFolderId;
        const matchesSearch =
          query.length === 0 || video.title.toLowerCase().includes(query);
        const matchesStatus =
          state.statusFilter === 'all' || video.status === state.statusFilter;

        return matchesFolder && matchesSearch && matchesStatus;
      });
    },
    selectedFolderSequence: (state) =>
      state.videos.filter(
        (video) =>
          state.selectedFolderId === null || video.folderId === state.selectedFolderId,
      ),
    continueWatching: (state) =>
      state.videos
        .filter(
          (video) =>
            video.watchedPercent > 0 && !video.isFinished && !video.isMissing,
        )
        .sort((a, b) => {
          const left = a.lastWatchedAt ? Date.parse(a.lastWatchedAt) : 0;
          const right = b.lastWatchedAt ? Date.parse(b.lastWatchedAt) : 0;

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
    setSelectedFolder(folderId: number | null) {
      this.selectedFolderId = folderId;
    },
    async fetchLibrary() {
      const [folders, videos] = await Promise.all([getFolders(), getVideos()]);
      this.folders = folders;
      this.videos = videos;

      if (
        this.selectedFolderId !== null &&
        !folders.some((folder) => folder.id === this.selectedFolderId)
      ) {
        this.selectedFolderId = null;
      }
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
    async importSelectedFolder() {
      this.loading = true;
      this.error = null;

      try {
        await importFolder();
        await this.loadLibrary();
      } catch (error) {
        this.error = getErrorMessage(error, 'Unable to import folder.');
      } finally {
        this.loading = false;
      }
    },
    async rescan(folderId: number) {
      this.loading = true;
      this.error = null;

      try {
        await rescanFolder(folderId);
        await this.loadLibrary();
      } catch (error) {
        this.error = getErrorMessage(error, 'Unable to rescan folder.');
      } finally {
        this.loading = false;
      }
    },
    async rescanAll() {
      this.loading = true;
      this.error = null;

      try {
        for (const folder of this.folders) {
          await rescanFolder(folder.id);
        }

        await this.loadLibrary();
      } catch (error) {
        this.error = getErrorMessage(error, 'Unable to rescan folders.');
      } finally {
        this.loading = false;
      }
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
