import assert from 'node:assert/strict';
import { test, type TestContext } from 'node:test';
import { createTorrentCommands, eligibleFor, type GuardedAction, type TorrentDialog } from '../src/logic/torrent_commands.ts';
import { api } from '../src/lib/api.ts';
import type { TorrentState } from '../src/lib/types.ts';
import { sampleTorrent } from './sample_torrent.ts';

const allowed = (action: GuardedAction, state: TorrentState, forced = false): boolean => eligibleFor(action, [sampleTorrent({ state, forced })]).length === 1;

test('a forced torrent can return to the queue but cannot be forced again', () => {
  assert.equal(allowed('start', 'downloading', true), true);
  assert.equal(allowed('forceStart', 'downloading', true), false);
  assert.equal(allowed('start', 'downloading'), false);
});

test('a moving torrent cannot be moved or rechecked', () => {
  assert.equal(allowed('moveData', 'moving'), false);
  assert.equal(allowed('recheck', 'moving'), false);
  assert.equal(allowed('recheck', 'finished'), true);
});

test('a finished torrent is already stopped', () => {
  assert.equal(allowed('pause', 'finished'), false);
  assert.equal(allowed('start', 'finished'), true);
});

test('only torrents with a place in the queue can change it', () => {
  const queued = sampleTorrent({ id: '1', queuePosition: 0 });
  assert.deepEqual(eligibleFor('moveInQueue', [queued, sampleTorrent({ id: '2' })]), [queued]);
});

test('moving a mixed selection leaves out torrents that are already moving', () => {
  const opened: TorrentDialog[] = [];
  const still = sampleTorrent({ id: '1' });
  createTorrentCommands([still, sampleTorrent({ id: '2', state: 'moving' })], dialog => opened.push(dialog), () => undefined).open('move');
  assert.deepEqual(opened, [{ kind: 'move', torrents: [still] }]);
});

const startMixed = (t: TestContext, forced: boolean) => {
  const start = t.mock.method(api, 'startTorrents', async () => undefined);
  const opened: TorrentDialog[] = [];
  const missing = sampleTorrent({ id: '2', state: 'error', missingFiles: true, forced: true });
  createTorrentCommands([sampleTorrent({ id: '1', state: 'paused' }), missing], dialog => opened.push(dialog), () => undefined).start(forced);
  assert.deepEqual(opened, [{ kind: 'missingFiles', torrents: [missing] }]);
  assert.deepEqual(start.mock.calls.map(call => call.arguments), [[['1'], forced]]);
};

test('starting a mixed selection asks about missing files and starts the rest', t => startMixed(t, false));
test('forcing a mixed selection asks about missing files and starts the rest', t => startMixed(t, true));

test('starting only torrents with missing files starts nothing', t => {
  const start = t.mock.method(api, 'startTorrents', async () => undefined);
  const opened: TorrentDialog[] = [];
  const missing = [sampleTorrent({ id: '1', state: 'error', missingFiles: true }), sampleTorrent({ id: '2', state: 'error', missingFiles: true })];
  createTorrentCommands(missing, dialog => opened.push(dialog), () => undefined).start(false);
  assert.deepEqual(opened, [{ kind: 'missingFiles', torrents: missing }]);
  assert.equal(start.mock.callCount(), 0);
});

test('starting torrents with all their files opens nothing', t => {
  t.mock.method(api, 'startTorrents', async () => undefined);
  const opened: TorrentDialog[] = [];
  createTorrentCommands([sampleTorrent({ state: 'paused' })], dialog => opened.push(dialog), () => undefined).start(false);
  assert.deepEqual(opened, []);
});
