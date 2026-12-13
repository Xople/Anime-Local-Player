import type { VideoItem } from './video';

export interface LibraryFolder {
  id: number;
  path: string;
  name: string;
  isActive: boolean;
  lastScannedAt: string | null;
  createdAt: string;
  updatedAt: string;
}

export interface LibraryFolderSummary {
  folder: LibraryFolder;
  videoCount: number;
  lastWatchedVideo: VideoItem | null;
}
