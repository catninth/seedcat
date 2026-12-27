import assert from 'node:assert/strict';
import { test } from 'node:test';
import { advanceTorrent, createMockApi, createMockTorrents, mockOptions, reorderQueue } from '../src/lib/mock.ts';
import type { QueueMove } from '../src/lib/types.ts';

test('mock torrents keep unique ids and consistent progress', () => {
  const torrents = createMockTorrents(500);
  assert.equal(new Set(torrents.map(torrent => torrent.id)).size, 500);
  assert.ok(torrents.every(torrent => torrent.completedBytes <= torrent.wantedBytes));
});

test('a downloading mock torrent advances until it seeds', () => {
  let torrent = createMockTorrents(3)[2]!;
  const before = torrent.completedBytes;
  torrent = advanceTorrent(torrent, 1, false);
  assert.ok(torrent.completedBytes > before);
  torrent = advanceTorrent({ ...torrent, completedBytes: torrent.wantedBytes - 1 }, 2, false);
  assert.equal(torrent.state, 'seeding');
  assert.equal(torrent.completedBytes, torrent.wantedBytes);
});

test('queue moves keep the order of the selected torrents', () => {
  const move = (selected: string, direction: QueueMove) => reorderQueue([...'abcde'], new Set(selected), direction).join('');
  assert.equal(move('bd', 'top'), 'bdace');
  assert.equal(move('bd', 'bottom'), 'acebd');
  assert.equal(move('bd', 'up'), 'badce');
  assert.equal(move('ab', 'up'), 'abcde');
  assert.equal(move('de', 'down'), 'abcde');
  assert.equal(move('bc', 'down'), 'adbce');
});

test('the address of the page sets the size of the sample list', () => {
  assert.equal(mockOptions('?torrents=500').torrents, 500);
  assert.equal(mockOptions('?torrents=sok').torrents, 60);
  assert.equal(mockOptions('').torrents, 60);
});

test('only a requested download brings back a mock torrent with missing files', async () => {
  const mock = createMockApi(mockOptions('?torrents=3&missing=1'));
  const last = async () => (await mock.listTorrents()).at(-1)!;
  const { id, missingFiles } = await last();
  assert.equal(missingFiles, true);
  await mock.startTorrents([id], true);
  await mock.recheckTorrents([id]);
  assert.equal((await last()).state, 'error');
  await mock.downloadMissingFiles([id]);
  assert.deepEqual([(await last()).state, (await last()).missingFiles, (await last()).error], ['queued', false, null]);
});
