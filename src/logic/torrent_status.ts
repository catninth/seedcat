import { formatPercent } from '@/logic/format';
import { isComplete, torrentProgress } from '@/logic/torrent_progress';
import type { TorrentState, TorrentSummary } from '@/lib/types';

export interface ListedTorrent extends TorrentSummary {
  waitingForData: boolean;
}

export type TorrentStatus = Exclude<TorrentState, 'queued'> | 'waitingForData' | 'queuedToDownload' | 'queuedToSeed';

export const STATUS_LABELS: Record<TorrentStatus, string> = {
  error: 'Hiba',
  downloading: 'Letöltés',
  waitingForData: 'Adatra vár',
  fetchingMetadata: 'Fájllista lekérése',
  checking: 'Ellenőrzés',
  moving: 'Áthelyezés',
  queuedToDownload: 'Letöltéshez sorban áll',
  paused: 'Leállítva',
  seeding: 'Seedelés',
  queuedToSeed: 'Seedhez sorban áll',
  finished: 'Kész',
};

const SORT_ORDER = Object.keys(STATUS_LABELS) as TorrentStatus[];
const STATUS_SPAN = 2;
const RUNNING: ReadonlySet<TorrentStatus> = new Set(['downloading', 'waitingForData', 'fetchingMetadata', 'checking', 'moving', 'seeding']);

export function torrentStatus(torrent: ListedTorrent): TorrentStatus {
  if (torrent.error !== null) return 'error';
  if (torrent.state === 'queued') return isComplete(torrent) ? 'queuedToSeed' : 'queuedToDownload';
  if (torrent.state === 'paused' || torrent.state === 'finished') return isComplete(torrent) ? 'finished' : 'paused';
  return torrent.waitingForData ? 'waitingForData' : torrent.state;
}

export function statusText(torrent: ListedTorrent): string {
  const status = torrentStatus(torrent);
  const label = torrent.error ?? STATUS_LABELS[status];
  return torrent.forced && RUNNING.has(status) ? `${label}, kényszerítve` : label;
}

export const unfinishedPercent = (torrent: TorrentSummary): string | null => torrent.missingFiles || torrent.wantedBytes === 0 || isComplete(torrent) ? null : formatPercent(torrentProgress(torrent));

export const statusSortValue = (torrent: ListedTorrent): number => SORT_ORDER.indexOf(torrentStatus(torrent)) * STATUS_SPAN + Math.min(1, torrentProgress(torrent));
