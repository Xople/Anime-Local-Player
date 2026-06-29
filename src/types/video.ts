export type WatchStatus = 'new' | 'watching' | 'finished' | 'missing';

export interface VideoItem {
  id: number;
  folderId: number;
  filePath: string;
  fileName: string;
  title: string;
  extension: string;
  fileSize: number;
  thumbnailPath: string | null;
  isMissing: boolean;
  lastPosition: number;
  duration: number;
  watchedPercent: number;
  isFinished: boolean;
  lastWatchedAt: string | null;
  status: WatchStatus;
}

export interface VideoFilters {
  search?: string;
  status?: WatchStatus | 'all';
}
