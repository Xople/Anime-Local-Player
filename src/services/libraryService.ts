import { invoke } from '@tauri-apps/api/core';

import type { ImportFolderResult } from '@/types/library';
import type { LibraryFolder } from '@/types/folder';
import type { VideoFilters, VideoItem } from '@/types/video';

export async function pickFolder(): Promise<string | null> {
  return await invoke<string | null>('pick_folder');
}

export async function importFolder(path?: string): Promise<ImportFolderResult | null> {
  const folderPath = path ?? (await pickFolder());

  if (!folderPath) {
    return null;
  }

  return await invoke<ImportFolderResult>('import_folder', { folderPath });
}

export async function rescanFolder(folderId: number): Promise<ImportFolderResult> {
  return await invoke<ImportFolderResult>('rescan_folder', { folderId });
}

export async function relinkFolder(folderId: number): Promise<ImportFolderResult | null> {
  const folderPath = await pickFolder();
  if (!folderPath) return null;
  return await invoke<ImportFolderResult>('relink_folder', { folderId, folderPath });
}

export async function getFolders(): Promise<LibraryFolder[]> {
  return await invoke<LibraryFolder[]>('get_folders');
}

export async function getVideos(filters?: VideoFilters): Promise<VideoItem[]> {
  const videos = await invoke<VideoItem[]>('get_videos');
  const search = filters?.search?.trim().toLowerCase();
  const status = filters?.status ?? 'all';
  const filler = filters?.filler ?? 'all';

  return videos.filter((video) => {
    const matchesSearch = !search || video.title.toLowerCase().includes(search);
    const matchesStatus = status === 'all' || video.status === status;
    const matchesFiller =
      filler === 'all' ||
      (filler === 'hide-filler' && !video.isFiller) ||
      (filler === 'filler-only' && video.isFiller);

    return matchesSearch && matchesStatus && matchesFiller;
  });
}

export async function removeFolder(folderId: number): Promise<void> {
  await invoke('remove_folder', { folderId });
}
