export interface LibraryFolder {
  id: number;
  path: string;
  name: string;
  category: string;
  isActive: boolean;
  lastScannedAt: string | null;
  createdAt: string;
  updatedAt: string;
}

export interface LibraryFolderSummary {
  folder: LibraryFolder;
  videoCount: number;
}

export interface ScanSource {
  id: number | null;
  path: string;
  name: string;
  category: string;
}
