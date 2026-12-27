import type { Api } from '@/lib/api';
import type { FilePriority, ImportItem, ImportPreview, PathKind, PathReplacement, QueueMove, SessionStats, Settings, TorrentDetails, TorrentFile, TorrentState, TorrentSummary, TorrentUpdate, UpdateState } from '@/lib/types';

const GIB = 1024 ** 3;
const NAMES = ['ubuntu-26.04-desktop-amd64.iso', 'debian-13.2.0-amd64-netinst.iso', 'Minta.Sorozat.S01.1080p', 'archlinux-2026.12.01-x86_64.iso', 'Szabad.Zenei.Gyujtemeny.FLAC', 'blender-nyilt-film-4k', 'fedora-workstation-43.iso', 'Nyilvanos.Hangoskonyvek'];
const STATES: TorrentState[] = ['seeding', 'seeding', 'downloading', 'seeding', 'paused', 'queued', 'checking', 'error', 'fetchingMetadata'];
const START = Date.UTC(2026, 0, 1) / 1000;

const SAMPLE_PATHS: Record<PathKind, string> = {
  folder: 'E:\\Torrentek',
  torrent: 'D:\\Letöltések\\minta.torrent',
  openBackup: 'D:\\Mentések\\torrentek.tkbackup',
  saveBackup: 'D:\\Mentések\\torrentek.tkbackup',
};

export const createMockTorrents = (count: number, missing = 0): TorrentSummary[] => Array.from({ length: count }, (_, index) => {
  const missingFiles = index >= count - missing;
  const state = missingFiles ? 'error' : STATES[index % STATES.length]!;
  const waiting = index % 18 === 11 && state === 'downloading';
  const totalBytes = Math.round(((index * 7) % 60 + 0.7) * GIB);
  const seedQueued = index % 18 === 9 && state === 'seeding';
  const complete = state === 'seeding';
  const completedBytes = complete ? totalBytes : Math.round(totalBytes * ((index % 9) + 1) / 12);
  const downloadRate = state === 'downloading' && !waiting ? 4_200_000 + index * 1000 : 0;
  return {
    id: index.toString(16).padStart(40, '0'),
    name: index < NAMES.length ? NAMES[index]! : `${NAMES[index % NAMES.length]} (${index})`,
    state: seedQueued ? 'queued' : state,
    error: missingFiles ? 'Hiányoznak a letöltött fájlok.' : state === 'error' ? 'A célmappa nem írható.' : null,
    missingFiles,
    totalBytes,
    wantedBytes: totalBytes,
    completedBytes,
    downloadRate,
    uploadRate: complete && !seedQueued ? (index * 13_000) % 900_000 : 0,
    downloadedBytes: completedBytes,
    uploadedBytes: Math.round(completedBytes * ((index % 11) / 3)),
    etaSeconds: downloadRate ? Math.round((totalBytes - completedBytes) / downloadRate) : null,
    seedingSeconds: complete ? index * 7200 : 0,
    priority: index % 7 === 0 ? 'high' : index % 5 === 0 ? 'low' : 'normal',
    queuePosition: null,
    forced: index % 17 === 3,
    private: index % 3 === 0,
    addedAt: START + index * 86_400,
    completedAt: complete ? START + index * 86_400 + 3600 : null,
    savePath: 'D:\\Letöltések',
    labels: index % 4 === 0 ? ['Linux'] : index % 4 === 1 ? ['Film', 'Megtartani'] : [],
    connectedSeeds: waiting ? 0 : index % 6,
    totalSeeds: 20 + index,
    connectedPeers: waiting ? 0 : index % 4,
    totalPeers: index % 30,
    downloadLimit: null,
    uploadLimit: null,
  };
});

const FOLDER_FILES = 40;
const QUEUED_STATES: TorrentState[] = ['downloading', 'queued', 'paused', 'checking', 'error', 'fetchingMetadata'];
const ACTIVE_DOWNLOADS = 5;
const CHECK_SECONDS = 20;

const withQueuePositions = (torrents: TorrentSummary[]): TorrentSummary[] => {
  const queue = torrents.filter(torrent => QUEUED_STATES.includes(torrent.state) && torrent.completedBytes < torrent.wantedBytes)
    .sort((left, right) => (left.queuePosition ?? Infinity) - (right.queuePosition ?? Infinity) || left.addedAt - right.addedAt);
  const positions = new Map(queue.map((torrent, position) => [torrent.id, position]));
  return torrents.map(torrent => {
    const queuePosition = positions.get(torrent.id) ?? null;
    return queuePosition === torrent.queuePosition ? torrent : { ...torrent, queuePosition };
  });
};

export function reorderQueue(queue: string[], selected: ReadonlySet<string>, move: QueueMove): string[] {
  if (move === 'top') return [...queue.filter(id => selected.has(id)), ...queue.filter(id => !selected.has(id))];
  if (move === 'bottom') return [...queue.filter(id => !selected.has(id)), ...queue.filter(id => selected.has(id))];
  const result = move === 'up' ? [...queue] : queue.toReversed();
  for (let index = 1; index < result.length; index += 1) {
    if (selected.has(result[index]!) && !selected.has(result[index - 1]!)) [result[index - 1], result[index]] = [result[index]!, result[index - 1]!];
  }
  return move === 'up' ? result : result.toReversed();
}

const wave = (second: number, seed: number): number => 0.55 + 0.45 * Math.sin(second / (4 + seed % 7) + seed);

export function advanceTorrent(torrent: TorrentSummary, second: number, canStart: boolean): TorrentSummary {
  const seed = Number.parseInt(torrent.id.slice(-6), 16);
  if (torrent.state === 'queued' && canStart) return { ...torrent, state: 'downloading' };
  if (torrent.state === 'checking') {
    const completedBytes = Math.min(torrent.wantedBytes, torrent.completedBytes + Math.ceil(torrent.wantedBytes / CHECK_SECONDS));
    return { ...torrent, completedBytes, state: completedBytes === torrent.wantedBytes ? 'seeding' : 'checking' };
  }
  if (torrent.state === 'seeding') {
    const uploadRate = seed % 3 ? Math.round(900_000 * wave(second, seed)) : 0;
    return { ...torrent, uploadRate, uploadedBytes: torrent.uploadedBytes + uploadRate, seedingSeconds: torrent.seedingSeconds + 1 };
  }
  if (torrent.state !== 'downloading') return torrent;
  if (torrent.connectedSeeds + torrent.connectedPeers === 0) return torrent;
  const downloadRate = Math.round(9_000_000 * wave(second, seed));
  const received = Math.min(downloadRate, torrent.wantedBytes - torrent.completedBytes);
  const completedBytes = torrent.completedBytes + received;
  const next = { ...torrent, completedBytes, downloadedBytes: torrent.downloadedBytes + received };
  if (completedBytes === torrent.wantedBytes) return { ...next, state: 'seeding', downloadRate: 0, etaSeconds: null, completedAt: Math.floor(Date.now() / 1000) };
  return { ...next, downloadRate, uploadRate: Math.round(downloadRate / 12), etaSeconds: Math.ceil((torrent.wantedBytes - completedBytes) / downloadRate) };
}

const mockFiles = (torrent: TorrentSummary, count: number): TorrentFile[] => Array.from({ length: count }, (_, index) => ({
  index,
  path: index === count - 1 ? `${torrent.name}/leiras.nfo` : `${torrent.name}/Evad ${Math.floor(index / FOLDER_FILES) + 1}/resz_${index % FOLDER_FILES + 1}.mkv`,
  sizeBytes: Math.round(torrent.totalBytes / count),
  completedBytes: Math.round(torrent.completedBytes / count),
  priority: 'normal',
}));

const mockDetails = (torrent: TorrentSummary, files: TorrentFile[]): TorrentDetails => ({
  id: torrent.id,
  files,
  peers: [{ address: '192.0.2.10:51413', client: 'Transmission 4.1', progress: 0.42, downloadRate: 0, uploadRate: 180_000, downloadedBytes: 0, uploadedBytes: 94_000_000, encrypted: true }],
  trackers: [{ maskedUrl: 'https://tracker.example/••••/announce', status: 'working', message: null, nextAnnounceSeconds: 1540, seeds: torrent.totalSeeds, peers: torrent.totalPeers }],
  comment: '',
  createdBy: 'mktorrent 1.1',
  createdAt: START,
  pieceCount: 2048,
  pieceBytes: 4_194_304,
  wastedBytes: 0,
});

const initialSettings: Settings = {
  setupCompleted: false, theme: 'system', palette: 'default', startWithWindows: false, closeToTray: true, downloadPath: 'D:\\Letöltések', incompletePath: null,
  downloadLimit: null, uploadLimit: null, schedule: null, listenPort: 51413, portMapping: true, encryption: 'preferred', dht: true, peerExchange: true,
  localDiscovery: true, activeDownloads: 5, activeSeeds: null, seedRatioGoal: null, seedMinutesGoal: null, associateTorrentFiles: false, associateMagnetLinks: false,
};

interface MockOptions {
  torrents: number;
  files: number;
  unreadable: number;
  missing: number;
  openRequests: number;
  setupCompleted: boolean;
  failSave: boolean;
  update: string | null;
}

export function mockOptions(search: string): MockOptions {
  const params = new URLSearchParams(search);
  const count = (name: string, fallback: number): number => {
    const value = Number(params.get(name) ?? fallback);
    return Number.isSafeInteger(value) && value >= 0 ? value : fallback;
  };
  return { torrents: count('torrents', 60), files: Math.max(1, count('files', 8)), unreadable: count('unreadable', 0), missing: count('missing', 0), openRequests: count('open', 0), setupCompleted: params.has('ready'), failSave: params.has('failsave'), update: params.get('update') };
}

const relocated = (path: string, replacements: PathReplacement[]): string => {
  const match = replacements.find(({ from }) => path.toLowerCase().startsWith(from.toLowerCase()));
  return match ? match.to + path.slice(match.from.length) : path;
};

const MISSING_FOLDER = 'F:\\Regi';
const createImportItems = (): ImportItem[] => createMockTorrents(12).map((torrent, index) => ({
  key: torrent.id, name: torrent.name, savePath: index === 7 ? MISSING_FOLDER : torrent.savePath, totalBytes: torrent.totalBytes, uploadedBytes: torrent.uploadedBytes, seedingSeconds: torrent.seedingSeconds,
  needsFullCheck: index === 4, writesOutsideSavePath: index === 2, problem: index === 7 ? 'missingData' : index === 9 ? 'alreadyAdded' : null,
}));

export function createMockApi(options: MockOptions = mockOptions(globalThis.location?.search ?? '')): Api {
  let torrents = withQueuePositions(createMockTorrents(options.torrents, options.missing));
  let settings = { ...initialSettings, setupCompleted: options.setupCompleted };
  let second = 0;
  const filePriorities = new Map<string, Map<number, FilePriority>>();
  const handlers = new Set<(update: TorrentUpdate) => void>();
  const find = (id: string): TorrentSummary => {
    const torrent = torrents.find(item => item.id === id);
    if (!torrent) throw new Error('A torrent már nem szerepel a listában.');
    return torrent;
  };
  const currentStats = (): SessionStats => ({
    downloadRate: torrents.reduce((sum, item) => sum + item.downloadRate, 0),
    uploadRate: torrents.reduce((sum, item) => sum + item.uploadRate, 0),
    downloadedBytes: 0, uploadedBytes: 0, dhtNodes: 312, listenPort: 51413,
  });
  const publish = (changed: TorrentSummary[], removed: string[] = []) => {
    const stats = currentStats();
    handlers.forEach(handler => handler({ changed, removed, stats }));
  };
  const replace = (next: TorrentSummary[], removed: string[] = []) => {
    const previous = new Map(torrents.map(torrent => [torrent.id, torrent]));
    torrents = withQueuePositions(next);
    publish(torrents.filter(torrent => previous.get(torrent.id) !== torrent), removed);
  };
  const change = (ids: string[], patch: (torrent: TorrentSummary) => Partial<TorrentSummary>) => {
    const selected = new Set(ids);
    replace(torrents.map(torrent => selected.has(torrent.id) ? { ...torrent, ...patch(torrent) } : torrent));
  };
  const withFiles = (ids: string[]): string[] => ids.filter(id => !find(id).missingFiles);
  const tick = () => {
    second += 1;
    const slots = ACTIVE_DOWNLOADS - torrents.filter(torrent => torrent.state === 'downloading').length;
    const starting = new Set(torrents.filter(torrent => torrent.state === 'queued' && torrent.queuePosition !== null).sort((left, right) => left.queuePosition! - right.queuePosition!).slice(0, Math.max(0, slots)).map(torrent => torrent.id));
    replace(torrents.map(torrent => advanceTorrent(torrent, second, starting.has(torrent.id))));
  };
  let update: UpdateState = { phase: options.update ? 'available' : 'idle', current: '0.1.0', version: options.update, notes: options.update && 'Gyorsabb indulás.', progress: null, error: null };
  const updateHandlers = new Set<(state: UpdateState) => void>();
  const showUpdate = (patch: Partial<UpdateState>) => {
    update = { ...update, ...patch };
    updateHandlers.forEach(handler => handler(update));
  };
  const pause = (milliseconds: number) => new Promise(resolve => setTimeout(resolve, milliseconds));
  const previews = createMockTorrents(3);
  const previewed = new Map<string, TorrentSummary>();
  const importPreview: ImportPreview = { token: 'minta', containsSettings: false, utorrentRunning: true, items: createImportItems() };
  const running = (torrent: TorrentSummary): Partial<TorrentSummary> => ({ state: torrent.completedBytes === torrent.wantedBytes ? 'seeding' : torrent.forced ? 'downloading' : 'queued', error: null });
  const stopped = { downloadRate: 0, uploadRate: 0, etaSeconds: null };
  if (typeof window !== 'undefined') setInterval(tick, 1000);
  return {
    listTorrents: async () => torrents,
    sessionStats: async () => currentStats(),
    unreadableTorrents: async () => Array.from({ length: options.unreadable }, (_, index) => (index + 1).toString(16).padStart(40, 'e')),
    torrentDetails: async id => {
      const torrent = find(id);
      const priorities = filePriorities.get(id);
      return mockDetails(torrent, mockFiles(torrent, options.files).map(file => ({ ...file, priority: priorities?.get(file.index) ?? file.priority })));
    },
    onUpdate: async handler => { handlers.add(handler); return () => handlers.delete(handler); },
    onOpenRequest: async handler => {
      const timers = Array.from({ length: options.openRequests }, (_, index) => setTimeout(() => handler(index % 2 ? { kind: 'magnet', uri: `magnet:?xt=urn:btih:${String(index).padStart(40, 'a')}` } : { kind: 'file', path: `D:\\Letöltések\\minta_${index + 1}.torrent` }), 200 + index * 20));
      return () => timers.forEach(clearTimeout);
    },
    previewTorrent: async source => {
      if (source.kind === 'magnet') await new Promise(resolve => setTimeout(resolve, 1500));
      const sourceText = source.kind === 'magnet' ? source.uri : source.path;
      const name = sourceText.split(/[\\:]/).at(-1)!.replace(/\.torrent$/i, '');
      const id = [...sourceText].reduce((hash, character) => (hash * 31 + character.charCodeAt(0)) % 0xffffffff, 7).toString(16).padStart(40, 'f');
      const torrent = { ...previews[2]!, id, name, completedBytes: 0 };
      previewed.set(id, torrent);
      return { id: torrent.id, name: torrent.name, totalBytes: torrent.totalBytes, files: mockFiles(torrent, options.files), private: false, comment: '', alreadyAdded: torrents.some(item => item.id === torrent.id) };
    },
    cancelPreview: async () => undefined,
    addTorrent: async request => {
      const preview = previewed.get(request.previewId) ?? previews[2]!;
      const torrent: TorrentSummary = { ...preview, ...stopped, id: request.previewId, downloadedBytes: 0, uploadedBytes: 0, addedAt: Math.floor(Date.now() / 1000), savePath: request.savePath, priority: request.priority, labels: request.labels, state: request.start ? 'queued' : 'paused' };
      filePriorities.set(torrent.id, new Map(request.filePriorities.entries()));
      replace([...torrents, torrent]);
    },
    startTorrents: async (ids, forced) => change(withFiles(ids), torrent => ({ ...running({ ...torrent, forced }), forced })),
    pauseTorrents: async ids => change(withFiles(ids), () => ({ ...stopped, state: 'paused', forced: false })),
    removeTorrents: async ids => replace(torrents.filter(torrent => !ids.includes(torrent.id)), ids),
    setTorrentPriority: async (ids, priority) => change(ids, () => ({ priority })),
    setFilePriorities: async (id, indexes, priority) => { filePriorities.set(id, new Map([...filePriorities.get(id) ?? [], ...indexes.map(index => [index, priority] as const)])); },
    setTorrentLimits: async (ids, limits) => change(ids, () => limits),
    setTorrentLabels: async (ids, labels) => change(ids, () => ({ labels })),
    moveInQueue: async (ids, move) => {
      const queue = torrents.filter(torrent => torrent.queuePosition !== null).sort((left, right) => left.queuePosition! - right.queuePosition!).map(torrent => torrent.id);
      const positions = new Map(reorderQueue(queue, new Set(ids), move).map((id, position) => [id, position]));
      replace(torrents.map(torrent => positions.has(torrent.id) ? { ...torrent, queuePosition: positions.get(torrent.id)! } : torrent));
    },
    moveTorrentData: async (ids, savePath) => {
      const before = new Map(ids.map(id => [id, find(id).state]));
      change(ids, () => ({ ...stopped, state: 'moving' }));
      await new Promise(resolve => setTimeout(resolve, 4000));
      change(ids, torrent => ({ savePath, state: before.get(torrent.id)! }));
    },
    recheckTorrents: async ids => change(withFiles(ids), () => ({ ...stopped, state: 'checking', completedBytes: 0 })),
    downloadMissingFiles: async ids => change(ids, torrent => ({ ...running(torrent), missingFiles: false })),
    reannounceTorrents: async () => undefined,
    openTorrentFolder: async () => undefined,
    pickPath: async kind => SAMPLE_PATHS[kind],
    freeSpace: async () => 312 * GIB,
    getSettings: async () => settings,
    saveSettings: async next => {
      if (options.failSave) throw new Error('A beállítások fájlja nem írható.');
      settings = next;
    },
    previewImport: async () => importPreview,
    relocateImport: async (token, pathReplacements) => ({
      ...importPreview,
      token,
      items: importPreview.items.map(item => {
        const savePath = relocated(item.savePath, pathReplacements);
        return { ...item, savePath, problem: item.problem === 'missingData' && savePath !== item.savePath ? null : item.problem };
      }),
    }),
    runImport: async request => ({ imported: request.keys.length, skipped: 0, failed: [] }),
    runExport: async request => {
      const chosen = request.ids ? request.ids.map(find) : torrents;
      const skipped = chosen.filter(torrent => torrent.state === 'fetchingMetadata').map(torrent => torrent.name);
      return { exported: chosen.length - skipped.length, skipped };
    },
    updateState: async () => update,
    onUpdateState: async handler => { updateHandlers.add(handler); return () => updateHandlers.delete(handler); },
    checkUpdate: async () => {
      showUpdate({ phase: 'checking' });
      await pause(800);
      showUpdate({ phase: options.update ? 'available' : 'latest' });
    },
    installUpdate: async () => {
      for (let progress = 0; progress < 100; progress += 20) {
        showUpdate({ phase: 'downloading', progress });
        await pause(400);
      }
      showUpdate({ phase: 'installing', progress: null });
    },
  };
}
