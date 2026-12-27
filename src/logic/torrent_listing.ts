import type { ListedTorrent } from '@/logic/torrent_status';
import type { TorrentSummary } from '@/lib/types';

export const DATA_PAUSE_MS = 10_000;

interface Entry {
  source: TorrentSummary;
  listed: ListedTorrent;
  lastDataAt: number | null;
}

export class TorrentListing {
  private entries = new Map<string, Entry>();
  private listed: ListedTorrent[] = [];

  update(torrents: Iterable<TorrentSummary>, now: number): ListedTorrent[] {
    const entries = new Map<string, Entry>();
    for (const source of torrents) {
      const previous = this.entries.get(source.id);
      const downloading = source.state === 'downloading';
      const lastDataAt = !downloading ? null : source.downloadRate > 0 ? now : previous?.lastDataAt ?? null;
      const waitingForData = downloading && (lastDataAt === null || now - lastDataAt >= DATA_PAUSE_MS);
      const unchanged = previous?.source === source && previous.listed.waitingForData === waitingForData;
      entries.set(source.id, { source, lastDataAt, listed: unchanged ? previous.listed : { ...source, waitingForData } });
    }
    this.entries = entries;
    const next = [...entries.values()].map(entry => entry.listed);
    if (next.length !== this.listed.length || next.some((torrent, index) => torrent !== this.listed[index])) this.listed = next;
    return this.listed;
  }
}
