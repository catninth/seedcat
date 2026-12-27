export type TorrentId = string;
export type FilePriority = 'skip' | 'low' | 'normal' | 'high';
export type TorrentPriority = 'low' | 'normal' | 'high';
export type TorrentState = 'fetchingMetadata' | 'checking' | 'moving' | 'downloading' | 'seeding' | 'finished' | 'queued' | 'paused' | 'error';
export type QueueMove = 'top' | 'up' | 'down' | 'bottom';

export interface TorrentSummary {
  id: TorrentId;
  name: string;
  state: TorrentState;
  error: string | null;
  missingFiles: boolean;
  totalBytes: number;
  wantedBytes: number;
  completedBytes: number;
  downloadRate: number;
  uploadRate: number;
  downloadedBytes: number;
  uploadedBytes: number;
  etaSeconds: number | null;
  seedingSeconds: number;
  priority: TorrentPriority;
  queuePosition: number | null;
  forced: boolean;
  private: boolean;
  addedAt: number;
  completedAt: number | null;
  savePath: string;
  labels: string[];
  connectedSeeds: number;
  totalSeeds: number | null;
  connectedPeers: number;
  totalPeers: number | null;
  downloadLimit: number | null;
  uploadLimit: number | null;
}

export interface TorrentFile {
  index: number;
  path: string;
  sizeBytes: number;
  completedBytes: number;
  priority: FilePriority;
}

export interface Peer {
  address: string;
  client: string;
  progress: number;
  downloadRate: number;
  uploadRate: number;
  downloadedBytes: number;
  uploadedBytes: number;
  encrypted: boolean;
}

export type TrackerStatus = 'working' | 'updating' | 'notContacted' | 'error' | 'disabled';

export interface Tracker {
  maskedUrl: string;
  status: TrackerStatus;
  message: string | null;
  nextAnnounceSeconds: number | null;
  seeds: number | null;
  peers: number | null;
}

export interface TorrentDetails {
  id: TorrentId;
  files: TorrentFile[];
  peers: Peer[];
  trackers: Tracker[];
  comment: string;
  createdBy: string;
  createdAt: number | null;
  pieceCount: number;
  pieceBytes: number;
  wastedBytes: number;
}

export type TorrentSource = { kind: 'file'; path: string } | { kind: 'magnet'; uri: string };

export interface TorrentPreview {
  id: TorrentId;
  name: string;
  totalBytes: number;
  files: TorrentFile[];
  private: boolean;
  comment: string;
  alreadyAdded: boolean;
}

export interface AddRequest {
  previewId: TorrentId;
  savePath: string;
  filePriorities: FilePriority[];
  priority: TorrentPriority;
  labels: string[];
  start: boolean;
}

export interface TorrentLimits {
  downloadLimit: number | null;
  uploadLimit: number | null;
}

export interface SessionStats {
  downloadRate: number;
  uploadRate: number;
  downloadedBytes: number;
  uploadedBytes: number;
  dhtNodes: number;
  listenPort: number | null;
}

export interface TorrentUpdate {
  changed: TorrentSummary[];
  removed: TorrentId[];
  stats: SessionStats;
}

export type Theme = 'system' | 'light' | 'dark';
export type Encryption = 'preferred' | 'required' | 'disabled';

export interface SpeedSchedule {
  fromMinute: number;
  toMinute: number;
  isoWeekdays: number[];
  downloadLimit: number | null;
  uploadLimit: number | null;
}

export interface Settings {
  setupCompleted: boolean;
  theme: Theme;
  palette: string;
  startWithWindows: boolean;
  closeToTray: boolean;
  downloadPath: string;
  incompletePath: string | null;
  downloadLimit: number | null;
  uploadLimit: number | null;
  schedule: SpeedSchedule | null;
  listenPort: number;
  portMapping: boolean;
  encryption: Encryption;
  dht: boolean;
  peerExchange: boolean;
  localDiscovery: boolean;
  activeDownloads: number | null;
  activeSeeds: number | null;
  seedRatioGoal: number | null;
  seedMinutesGoal: number | null;
  associateTorrentFiles: boolean;
  associateMagnetLinks: boolean;
}

export type ImportProblem = 'missingTorrent' | 'missingData' | 'sizeMismatch' | 'unreadable' | 'alreadyAdded';
export type ImportSource = { kind: 'utorrent'; folder: string | null } | { kind: 'backup'; path: string };

export interface ImportItem {
  key: string;
  name: string;
  savePath: string;
  totalBytes: number;
  uploadedBytes: number;
  seedingSeconds: number;
  needsFullCheck: boolean;
  writesOutsideSavePath: boolean;
  problem: ImportProblem | null;
}

export interface ImportPreview {
  token: string;
  items: ImportItem[];
  containsSettings: boolean;
  utorrentRunning: boolean;
}

export interface PathReplacement {
  from: string;
  to: string;
}

export interface ImportRequest {
  token: string;
  keys: string[];
  pathReplacements: PathReplacement[];
  overwriteExisting: boolean;
  importSettings: boolean;
}

export interface ImportResult {
  imported: number;
  skipped: number;
  failed: { name: string; problem: ImportProblem }[];
}

export interface ExportResult {
  exported: number;
  skipped: string[];
}

export type PathKind = 'folder' | 'torrent' | 'openBackup' | 'saveBackup';

export type ExportRequest =
  | { kind: 'backup'; path: string; ids: TorrentId[] | null; includeSettings: boolean }
  | { kind: 'torrentFiles'; folder: string; ids: TorrentId[] | null };

export type UpdatePhase = 'idle' | 'checking' | 'latest' | 'available' | 'downloading' | 'installing' | 'error';

export interface UpdateState {
  phase: UpdatePhase;
  current: string;
  version: string | null;
  notes: string | null;
  progress: number | null;
  error: string | null;
}
