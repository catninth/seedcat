import { formatBytes, formatDate, formatDuration, formatPercent, formatRate, formatRatio, MISSING } from '@/logic/format';
import { itemNotice } from '@/logic/import_selection';
import type { SortableColumn } from '@/logic/sort_rows';
import { torrentRatio } from '@/logic/torrent_progress';
import { statusSortValue, statusText, unfinishedPercent, type ListedTorrent } from '@/logic/torrent_status';
import type { FilePriority, ImportItem, Peer, TorrentPriority, Tracker, TrackerStatus } from '@/lib/types';

export interface TextColumn<Row> extends SortableColumn<Row> {
  header: string;
  hidden?: boolean;
  text: (row: Row) => string;
}

export const DEFAULT_TORRENT_SORT = { column: 'added', descending: true };
export const PRIORITY_LABELS: Record<TorrentPriority, string> = { high: 'Magas', normal: 'Normál', low: 'Alacsony' };
export const FILE_PRIORITY_LABELS: Record<FilePriority, string> = { ...PRIORITY_LABELS, skip: 'Kihagyás' };
export const TRACKER_LABELS: Record<TrackerStatus, string> = { working: 'Működik', updating: 'Frissítés', notContacted: 'Még nem kapcsolódott', error: 'Hiba', disabled: 'Kikapcsolva' };

const PRIORITY_RANK: Record<TorrentPriority, number> = { low: 0, normal: 1, high: 2 };
const swarm = (connected: number, total: number | null): string => total === null ? String(connected) : `${connected} (${total})`;
const activeRate = (rate: number): string => rate ? formatRate(rate) : '';
const countText = (count: number | null): string => count === null ? MISSING : String(count);

export const TORRENT_COLUMNS: TextColumn<ListedTorrent>[] = [
  { id: 'name', header: 'Név', sortValue: torrent => torrent.name, text: torrent => torrent.name },
  { id: 'status', header: 'Állapot', sortValue: statusSortValue, text: torrent => [statusText(torrent), unfinishedPercent(torrent)].filter(Boolean).join(' ') },
  { id: 'size', header: 'Méret', sortValue: torrent => torrent.wantedBytes, text: torrent => torrent.wantedBytes ? formatBytes(torrent.wantedBytes) : MISSING },
  { id: 'down', header: 'Letöltés', sortValue: torrent => torrent.downloadRate, text: torrent => activeRate(torrent.downloadRate) },
  { id: 'up', header: 'Feltöltés', sortValue: torrent => torrent.uploadRate, text: torrent => activeRate(torrent.uploadRate) },
  { id: 'eta', header: 'Hátralévő', sortValue: torrent => torrent.etaSeconds, text: torrent => torrent.etaSeconds === null ? '' : formatDuration(torrent.etaSeconds) },
  { id: 'ratio', header: 'Arány', sortValue: torrentRatio, text: torrent => formatRatio(torrentRatio(torrent)) },
  { id: 'queue', header: 'Sor', sortValue: torrent => torrent.queuePosition, text: torrent => torrent.queuePosition === null ? '' : String(torrent.queuePosition + 1) },
  { id: 'seeds', header: 'Seedek', sortValue: torrent => torrent.connectedSeeds, text: torrent => swarm(torrent.connectedSeeds, torrent.totalSeeds) },
  { id: 'peers', header: 'Peerek', sortValue: torrent => torrent.connectedPeers, text: torrent => swarm(torrent.connectedPeers, torrent.totalPeers) },
  { id: 'labels', header: 'Címkék', sortValue: torrent => torrent.labels.join(', ') || null, text: torrent => torrent.labels.join(', ') },
  { id: 'priority', header: 'Prioritás', sortValue: torrent => PRIORITY_RANK[torrent.priority], text: torrent => PRIORITY_LABELS[torrent.priority] },
  { id: 'added', header: 'Hozzáadva', sortValue: torrent => torrent.addedAt, text: torrent => formatDate(torrent.addedAt) },
  { id: 'completed', header: 'Elkészült', hidden: true, sortValue: torrent => torrent.completedAt, text: torrent => torrent.completedAt === null ? '' : formatDate(torrent.completedAt) },
  { id: 'uploaded', header: 'Feltöltve', hidden: true, sortValue: torrent => torrent.uploadedBytes, text: torrent => formatBytes(torrent.uploadedBytes) },
  { id: 'seedTime', header: 'Seedidő', hidden: true, sortValue: torrent => torrent.seedingSeconds, text: torrent => torrent.seedingSeconds ? formatDuration(torrent.seedingSeconds) : '' },
  { id: 'path', header: 'Célmappa', hidden: true, sortValue: torrent => torrent.savePath, text: torrent => torrent.savePath },
];

export const PEER_COLUMNS: TextColumn<Peer>[] = [
  { id: 'address', header: 'Cím', sortValue: peer => peer.address, text: peer => peer.address },
  { id: 'client', header: 'Kliens', sortValue: peer => peer.client, text: peer => peer.client },
  { id: 'progress', header: 'Készültség', sortValue: peer => peer.progress, text: peer => formatPercent(peer.progress) },
  { id: 'down', header: 'Letöltés', sortValue: peer => peer.downloadRate, text: peer => activeRate(peer.downloadRate) },
  { id: 'up', header: 'Feltöltés', sortValue: peer => peer.uploadRate, text: peer => activeRate(peer.uploadRate) },
  { id: 'downloaded', header: 'Letöltve', sortValue: peer => peer.downloadedBytes, text: peer => formatBytes(peer.downloadedBytes) },
  { id: 'uploaded', header: 'Feltöltve', sortValue: peer => peer.uploadedBytes, text: peer => formatBytes(peer.uploadedBytes) },
];

export const TRACKER_COLUMNS: TextColumn<Tracker>[] = [
  { id: 'url', header: 'Cím', sortValue: tracker => tracker.maskedUrl, text: tracker => tracker.maskedUrl },
  { id: 'status', header: 'Állapot', sortValue: tracker => TRACKER_LABELS[tracker.status], text: tracker => [TRACKER_LABELS[tracker.status], tracker.message].filter(Boolean).join(': ') },
  { id: 'next', header: 'Következő frissítés', sortValue: tracker => tracker.nextAnnounceSeconds, text: tracker => tracker.nextAnnounceSeconds === null ? MISSING : formatDuration(tracker.nextAnnounceSeconds) },
  { id: 'seeds', header: 'Seedek', sortValue: tracker => tracker.seeds, text: tracker => countText(tracker.seeds) },
  { id: 'peers', header: 'Peerek', sortValue: tracker => tracker.peers, text: tracker => countText(tracker.peers) },
];

export const IMPORT_COLUMNS: TextColumn<ImportItem>[] = [
  { id: 'name', header: 'Név', sortValue: item => item.name, text: item => item.name },
  { id: 'problem', header: 'Ellenőrzés', sortValue: itemNotice, text: item => itemNotice(item) ?? 'Rendben' },
  { id: 'size', header: 'Méret', sortValue: item => item.totalBytes, text: item => formatBytes(item.totalBytes) },
  { id: 'uploaded', header: 'Feltöltve', sortValue: item => item.uploadedBytes, text: item => formatBytes(item.uploadedBytes) },
  { id: 'seedTime', header: 'Seedidő', sortValue: item => item.seedingSeconds, text: item => item.seedingSeconds ? formatDuration(item.seedingSeconds) : '' },
  { id: 'path', header: 'Mappa', sortValue: item => item.savePath, text: item => item.savePath },
];
