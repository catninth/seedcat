import { invoke, isTauri } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { createMockApi } from '@/lib/mock';
import type {
  AddRequest, ExportRequest, ExportResult, FilePriority, ImportPreview, ImportRequest, ImportResult, ImportSource, PathKind, PathReplacement, QueueMove, SessionStats, Settings,
  TorrentDetails, TorrentId, TorrentLimits, TorrentPreview, TorrentPriority, TorrentSource, TorrentSummary, TorrentUpdate, UpdateState,
} from '@/lib/types';

export interface Api {
  listTorrents(): Promise<TorrentSummary[]>;
  sessionStats(): Promise<SessionStats | null>;
  unreadableTorrents(): Promise<TorrentId[]>;
  torrentDetails(id: TorrentId): Promise<TorrentDetails>;
  onUpdate(handler: (update: TorrentUpdate) => void): Promise<() => void>;
  onOpenRequest(handler: (source: TorrentSource) => void): Promise<() => void>;
  previewTorrent(source: TorrentSource): Promise<TorrentPreview>;
  cancelPreview(source: TorrentSource): Promise<void>;
  addTorrent(request: AddRequest): Promise<void>;
  startTorrents(ids: TorrentId[], forced: boolean): Promise<void>;
  pauseTorrents(ids: TorrentId[]): Promise<void>;
  removeTorrents(ids: TorrentId[], trashData: boolean): Promise<void>;
  setTorrentPriority(ids: TorrentId[], priority: TorrentPriority): Promise<void>;
  setFilePriorities(id: TorrentId, indexes: number[], priority: FilePriority): Promise<void>;
  setTorrentLimits(ids: TorrentId[], limits: TorrentLimits): Promise<void>;
  setTorrentLabels(ids: TorrentId[], labels: string[]): Promise<void>;
  moveInQueue(ids: TorrentId[], move: QueueMove): Promise<void>;
  moveTorrentData(ids: TorrentId[], savePath: string): Promise<void>;
  recheckTorrents(ids: TorrentId[]): Promise<void>;
  downloadMissingFiles(ids: TorrentId[]): Promise<void>;
  reannounceTorrents(ids: TorrentId[]): Promise<void>;
  openTorrentFolder(id: TorrentId): Promise<void>;
  pickPath(kind: PathKind): Promise<string | null>;
  freeSpace(path: string): Promise<number>;
  getSettings(): Promise<Settings>;
  saveSettings(settings: Settings): Promise<void>;
  previewImport(source: ImportSource): Promise<ImportPreview>;
  relocateImport(token: string, pathReplacements: PathReplacement[]): Promise<ImportPreview>;
  runImport(request: ImportRequest): Promise<ImportResult>;
  runExport(request: ExportRequest): Promise<ExportResult>;
  updateState(): Promise<UpdateState | null>;
  onUpdateState(handler: (state: UpdateState) => void): Promise<() => void>;
  checkUpdate(): Promise<void>;
  installUpdate(): Promise<void>;
}

const tauriApi: Api = {
  listTorrents: () => invoke('list_torrents'),
  sessionStats: () => invoke('session_stats'),
  unreadableTorrents: () => invoke('unreadable_torrents'),
  torrentDetails: id => invoke('torrent_details', { id }),
  onUpdate: handler => listen<TorrentUpdate>('torrent-update', event => handler(event.payload)),
  onOpenRequest: handler => listen<TorrentSource>('open-request', event => handler(event.payload)),
  previewTorrent: source => invoke('preview_torrent', { source }),
  cancelPreview: source => invoke('cancel_preview', { source }),
  addTorrent: request => invoke('add_torrent', { request }),
  startTorrents: (ids, forced) => invoke('start_torrents', { ids, forced }),
  pauseTorrents: ids => invoke('pause_torrents', { ids }),
  removeTorrents: (ids, trashData) => invoke('remove_torrents', { ids, trashData }),
  setTorrentPriority: (ids, priority) => invoke('set_torrent_priority', { ids, priority }),
  setFilePriorities: (id, indexes, priority) => invoke('set_file_priorities', { id, indexes, priority }),
  setTorrentLimits: (ids, limits) => invoke('set_torrent_limits', { ids, limits }),
  setTorrentLabels: (ids, labels) => invoke('set_torrent_labels', { ids, labels }),
  moveInQueue: (ids, queueMove) => invoke('move_in_queue', { ids, queueMove }),
  moveTorrentData: (ids, savePath) => invoke('move_torrent_data', { ids, savePath }),
  recheckTorrents: ids => invoke('recheck_torrents', { ids }),
  downloadMissingFiles: ids => invoke('download_missing_files', { ids }),
  reannounceTorrents: ids => invoke('reannounce_torrents', { ids }),
  openTorrentFolder: id => invoke('open_torrent_folder', { id }),
  pickPath: kind => invoke('pick_path', { kind }),
  freeSpace: path => invoke('free_space', { path }),
  getSettings: () => invoke('get_settings'),
  saveSettings: settings => invoke('save_settings', { settings }),
  previewImport: source => invoke('preview_import', { source }),
  relocateImport: (token, pathReplacements) => invoke('relocate_import', { token, pathReplacements }),
  runImport: request => invoke('run_import', { request }),
  runExport: request => invoke('run_export', { request }),
  updateState: () => invoke('update_state'),
  onUpdateState: handler => listen<UpdateState>('update-state', event => handler(event.payload)),
  checkUpdate: () => invoke('check_update'),
  installUpdate: () => invoke('install_update'),
};

export const api: Api = isTauri() ? tauriApi : createMockApi();
