import assert from 'node:assert/strict';
import { test } from 'node:test';
import { sortRows } from '../src/logic/sort_rows.ts';
import { statusSortValue, statusText, unfinishedPercent, type ListedTorrent } from '../src/logic/torrent_status.ts';
import { sampleTorrent } from './sample_torrent.ts';

const listed = (patch: Partial<ListedTorrent>): ListedTorrent => ({ ...sampleTorrent(patch), waitingForData: patch.waitingForData ?? false });
const complete = { completedBytes: 1000 };

test('a queued torrent tells what it is waiting for', () => {
  assert.equal(statusText(listed({ state: 'queued' })), 'Letöltéshez sorban áll');
  assert.equal(statusText(listed({ state: 'queued', ...complete })), 'Seedhez sorban áll');
  assert.equal(statusText(listed({ state: 'seeding', ...complete })), 'Seedelés');
});

test('a stopped torrent is done once it is complete', () => {
  assert.equal(statusText(listed({ state: 'paused' })), 'Leállítva');
  assert.equal(statusText(listed({ state: 'paused', ...complete })), 'Kész');
  assert.equal(statusText(listed({ state: 'finished', ...complete })), 'Kész');
});

test('a forced start is shown only while the torrent runs', () => {
  assert.equal(statusText(listed({ forced: true })), 'Letöltés, kényszerítve');
  assert.equal(statusText(listed({ forced: true, waitingForData: true })), 'Adatra vár, kényszerítve');
  assert.equal(statusText(listed({ forced: true, state: 'paused' })), 'Leállítva');
});

test('an error replaces the name of the state', () => {
  assert.equal(statusText(listed({ state: 'seeding', forced: true, error: 'A célmappa nem írható.', ...complete })), 'A célmappa nem írható.');
  assert.equal(statusText(listed({ state: 'error' })), 'Hiba');
});

test('the percentage is left out when the torrent is complete or its size is unknown', () => {
  assert.equal(unfinishedPercent(listed({ completedBytes: 983 })), '98,3%');
  assert.equal(unfinishedPercent(listed({ completedBytes: 999.9 })), '99,9%');
  assert.equal(unfinishedPercent(listed(complete)), null);
  assert.equal(unfinishedPercent(listed({ state: 'fetchingMetadata', wantedBytes: 0, completedBytes: 0 })), null);
});

test('missing files hide the percentage while other errors keep it', () => {
  assert.equal(unfinishedPercent(listed({ state: 'error', error: 'Hiányoznak fájlok.', missingFiles: true, completedBytes: 0 })), null);
  assert.equal(unfinishedPercent(listed({ state: 'error', error: 'A célmappa nem írható.', completedBytes: 0 })), '0,0%');
});

test('rows are ordered by status and by progress within a status', () => {
  const rows = [
    listed({ id: 'seeding', state: 'seeding', ...complete }),
    listed({ id: 'late', completedBytes: 900 }),
    listed({ id: 'seedQueue', state: 'queued', ...complete }),
    listed({ id: 'early', completedBytes: 100 }),
    listed({ id: 'downloadQueue', state: 'queued', completedBytes: 950 }),
  ];
  const sorted = sortRows(rows, [{ id: 'status', sortValue: statusSortValue }], { column: 'status', descending: false });
  assert.deepEqual(sorted.map(row => row.id), ['early', 'late', 'downloadQueue', 'seeding', 'seedQueue']);
});
