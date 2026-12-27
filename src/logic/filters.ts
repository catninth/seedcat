import { collator } from '@/logic/format';
import { isComplete } from '@/logic/torrent_progress';
import type { TorrentSummary } from '@/lib/types';

export type StatusFilter = 'all' | 'downloading' | 'seeding' | 'paused' | 'error';
export type LabelFilter = { kind: 'all' } | { kind: 'none' } | { kind: 'label'; label: string };

export const statusGroup = (torrent: TorrentSummary): Exclude<StatusFilter, 'all'> => {
  if (torrent.state === 'error' || torrent.error !== null) return 'error';
  if (torrent.state === 'paused' || torrent.state === 'finished') return 'paused';
  return torrent.state === 'seeding' || isComplete(torrent) ? 'seeding' : 'downloading';
};

const matchesLabel = (torrent: TorrentSummary, filter: LabelFilter): boolean =>
  filter.kind === 'all' || (filter.kind === 'none' ? torrent.labels.length === 0 : torrent.labels.includes(filter.label));

export function filterTorrents<Torrent extends TorrentSummary>(torrents: Torrent[], status: StatusFilter, label: LabelFilter, search: string): Torrent[] {
  const words = search.toLocaleLowerCase('hu').split(/\s+/).filter(Boolean);
  return torrents.filter(torrent => {
    if (status !== 'all' && statusGroup(torrent) !== status) return false;
    if (!matchesLabel(torrent, label)) return false;
    const name = torrent.name.toLocaleLowerCase('hu');
    return words.every(word => name.includes(word));
  });
}

export interface FilterCounts {
  statuses: Record<StatusFilter, number>;
  labels: [string, number][];
  unlabelled: number;
}

export function countFilters(torrents: TorrentSummary[]): FilterCounts {
  const statuses: Record<StatusFilter, number> = { all: torrents.length, downloading: 0, seeding: 0, paused: 0, error: 0 };
  const labels = new Map<string, number>();
  let unlabelled = 0;
  for (const torrent of torrents) {
    statuses[statusGroup(torrent)] += 1;
    if (!torrent.labels.length) unlabelled += 1;
    torrent.labels.forEach(name => labels.set(name, (labels.get(name) ?? 0) + 1));
  }
  return { statuses, unlabelled, labels: [...labels].sort(([left], [right]) => collator.compare(left, right)) };
}

export const labelsOf = (torrents: TorrentSummary[]): string[] => [...new Set(torrents.flatMap(torrent => torrent.labels))].sort(collator.compare);

export const usableLabelFilter = (filter: LabelFilter, labels: string[], loaded: boolean): LabelFilter =>
  filter.kind === 'label' && loaded && !labels.includes(filter.label) ? { kind: 'all' } : filter;
