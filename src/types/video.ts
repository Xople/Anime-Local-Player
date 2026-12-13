export type WatchStatus = 'new' | 'watching' | 'finished' | 'missing';
export type FillerType = 'filler' | 'mixed' | 'manga_canon' | 'anime_canon';
export type FillerFilter = 'all' | 'hide-filler' | 'filler-only';

export interface VideoItem {
  id: number;
  folderId: number;
  filePath: string;
  fileName: string;
  title: string;
  extension: string;
  fileSize: number;
  thumbnailPath: string | null;
  episodeNumber: number | null;
  isFiller: boolean;
  fillerType: FillerType | null;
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
  filler?: FillerFilter;
}
