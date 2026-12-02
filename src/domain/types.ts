export type Kind = 'text' | 'image' | 'files';
export type Provenance = 'live' | 'startup' | 'manual';
export interface FileRef { path: string; name: string; directory: boolean; size?: number; modified?: number }
export interface Capture {
  text?: string;
  html?: string;
  rtf?: string;
  image?: number[];
  files?: FileRef[];
  sourceId: string;
  sourceName: string;
  attribution: 'confirmed' | 'inferred' | 'unknown';
  provenance: Provenance;
}
export interface Block {
  id: string;
  originDevice: string;
  capturedAt: number | null;
  observedAt: number;
  provenance: Provenance;
  sourceId: string;
  sourceName: string;
  attribution: Capture['attribution'];
  kind: Kind;
  preview: string;
  pinned: boolean;
  localOnly: boolean;
  textHash: string | null;
  imageHash: string | null;
  imageSize: number | null;
  htmlHash: string | null;
  rtfHash: string | null;
  files: FileRef[];
  updatedAt: number;
}
export interface Query { text: string; source: string; kind: string; pinned: boolean; offset: number; limit: number }
export interface Page { blocks: Block[]; total: number }
export interface Stats { total: number; pinned: number; text: number; image: number; files: number; bytes: number; sources: { id: string; name: string; count: number }[] }
export interface Settings {
  theme: 'system' | 'light' | 'dark';
  background: string;
  paused: boolean;
  retention: number;
  excludedApps: string[];
  shortcut: string;
}
export const defaults: Settings = { theme: 'system', background: '', paused: false, retention: 1000, excludedApps: [], shortcut: 'CommandOrControl+Shift+Space' };
export interface ImportResult { added: number; existing: number }
export type ExportResult = 'exported' | 'cancelled' | 'download-started';
export interface Adapter {
  desktop: boolean;
  init(): Promise<void>;
  query(query: Query): Promise<Page>;
  stats(): Promise<Stats>;
  capture(capture: Capture): Promise<void>;
  payload(hash: string): Promise<Uint8Array>;
  imagePreview?(hash: string, maxWidth: number, maxHeight: number): Promise<Uint8Array>;
  update(id: string, pinned: boolean, localOnly: boolean): Promise<void>;
  remove(id: string): Promise<void>;
  clear(): Promise<void>;
  settings(): Promise<Settings>;
  saveSettings(settings: Settings, startAtLogin?: boolean): Promise<void>;
  exportArchive(): Promise<ExportResult>;
  importArchive(file?: File): Promise<ImportResult | null>;
  copy(block: Block, plain?: boolean, path?: boolean, job?: string): Promise<void>;
  onChange(callback: () => void): Promise<() => void>;
  status(): Promise<string>;
  hide(): Promise<void>;
  openMain(): Promise<void>;
  openSide(): Promise<void>;
}
