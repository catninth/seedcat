import type { TorrentSummary } from '@/lib/types';

export const isComplete = (torrent: TorrentSummary): boolean => torrent.wantedBytes > 0 && torrent.completedBytes >= torrent.wantedBytes;

export const torrentProgress = (torrent: TorrentSummary): number => torrent.wantedBytes > 0 ? torrent.completedBytes / torrent.wantedBytes : 0;

export const torrentRatio = (torrent: TorrentSummary): number | null => {
  const base = torrent.downloadedBytes || torrent.completedBytes;
  return base ? torrent.uploadedBytes / base : null;
};
