import { createMockTorrents } from '../src/lib/mock.ts';
import type { TorrentSummary } from '../src/lib/types.ts';

export const sampleTorrent = (patch: Partial<TorrentSummary>): TorrentSummary => ({
  ...createMockTorrents(1)[0]!,
  id: 'a'.repeat(40), name: 'minta', state: 'downloading', error: null, missingFiles: false, forced: false, labels: [], queuePosition: null, wantedBytes: 1000, completedBytes: 400,
  ...patch,
});
