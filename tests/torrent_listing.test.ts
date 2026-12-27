import assert from 'node:assert/strict';
import { test } from 'node:test';
import { DATA_PAUSE_MS, TorrentListing } from '../src/logic/torrent_listing.ts';
import { sampleTorrent } from './sample_torrent.ts';

const moving = sampleTorrent({ downloadRate: 100 });
const still = sampleTorrent({ downloadRate: 0 });

test('a short pause in the data is not shown but a lasting one is', () => {
  const listing = new TorrentListing();
  const waiting = (torrent: typeof moving, now: number) => listing.update([torrent], now)[0]!.waitingForData;
  assert.equal(waiting(moving, 0), false);
  assert.equal(waiting(still, 1000), false);
  assert.equal(waiting(still, DATA_PAUSE_MS - 1), false);
  assert.equal(waiting(still, DATA_PAUSE_MS), true);
  assert.equal(waiting(moving, DATA_PAUSE_MS + 1000), false);
  assert.equal(waiting(still, DATA_PAUSE_MS + 2000), false);
});

test('a download that never received data waits from the start', () => {
  assert.equal(new TorrentListing().update([still], 0)[0]!.waitingForData, true);
});

test('only a running download can wait for data', () => {
  const listing = new TorrentListing();
  listing.update([moving], 0);
  assert.equal(listing.update([sampleTorrent({ state: 'queued', downloadRate: 0 })], DATA_PAUSE_MS)[0]!.waitingForData, false);
  assert.equal(listing.update([still], DATA_PAUSE_MS + 1000)[0]!.waitingForData, true);
});

test('an unchanged list keeps its identity and a changed one keeps its unchanged rows', () => {
  const listing = new TorrentListing();
  const other = sampleTorrent({ id: 'b'.repeat(40), state: 'paused' });
  const first = listing.update([moving, other], 0);
  assert.equal(listing.update([moving, other], 1000), first);
  const second = listing.update([still, other], 2000);
  assert.notEqual(second, first);
  assert.equal(second[1], first[1]);
  assert.equal(listing.update([still], 3000).length, 1);
});
