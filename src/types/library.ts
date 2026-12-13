export interface ImportFolderResult {
  folderId: number;
  folderPath: string;
  folderName: string;
  videoCount: number;
}

export type ImportPhase = 'scanning' | 'database';

export interface ImportProgress {
  active: boolean;
  phase: ImportPhase | '';
  percent: number | null;
  message: string;
  folderName: string | null;
  videoCount: number | null;
  processed: number | null;
  total: number | null;
  done: boolean;
}

export interface ImportProgressPayload {
  phase: ImportPhase;
  percent: number | null;
  message: string;
  folderName: string | null;
  videoCount: number | null;
  processed: number | null;
  total: number | null;
  done: boolean;
}

export const EMPTY_IMPORT_PROGRESS: ImportProgress = {
  active: false,
  phase: '',
  percent: null,
  message: '',
  folderName: null,
  videoCount: null,
  processed: null,
  total: null,
  done: false,
};
