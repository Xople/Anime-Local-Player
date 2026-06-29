export interface LibraryFolder {
  id: number;
  path: string;
  name: string;
  isActive: boolean;
  lastScannedAt: string | null;
  createdAt: string;
  updatedAt: string;
}
