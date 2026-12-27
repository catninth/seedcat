import type { TorrentSummary } from '@/lib/types';

export function sharedValue<Value>(torrents: TorrentSummary[], read: (torrent: TorrentSummary) => Value): Value | null {
  const [first, ...rest] = torrents;
  if (!first) return null;
  const value = read(first);
  return rest.every(torrent => read(torrent) === value) ? value : null;
}
