import assert from 'node:assert/strict';
import { test } from 'node:test';
import { filterTorrents, statusGroup } from '../src/logic/filters.ts';
import { sampleTorrent } from './sample_torrent.ts';

const complete = { completedBytes: 1000 };

test('each state belongs to the filter that describes it', () => {
  assert.equal(statusGroup(sampleTorrent({ state: 'downloading', forced: true })), 'downloading');
  assert.equal(statusGroup(sampleTorrent({ state: 'seeding', forced: true, ...complete })), 'seeding');
  assert.equal(statusGroup(sampleTorrent({ state: 'finished', ...complete })), 'paused');
  assert.equal(statusGroup(sampleTorrent({ state: 'moving' })), 'downloading');
  assert.equal(statusGroup(sampleTorrent({ state: 'moving', ...complete })), 'seeding');
  assert.equal(statusGroup(sampleTorrent({ state: 'queued', ...complete })), 'seeding');
});

test('a torrent seeding with every file skipped is not a download', () => {
  assert.equal(statusGroup(sampleTorrent({ state: 'seeding', wantedBytes: 0, completedBytes: 0 })), 'seeding');
});

test('a failed move is found under errors although the torrent keeps running', () => {
  assert.equal(statusGroup(sampleTorrent({ state: 'seeding', error: 'A célmappa nem írható.', ...complete })), 'error');
});

test('search needs every word in any order and ignores accented capitals', () => {
  const torrents = [sampleTorrent({ name: 'ŐSZI Gyűjtemény 2026' }), sampleTorrent({ name: 'Gyűjtemény 2025' })];
  assert.deepEqual(filterTorrents(torrents, 'all', { kind: 'all' }, ' 2026  őszi ').map(torrent => torrent.name), ['ŐSZI Gyűjtemény 2026']);
});

test('status, label and search narrow the list together', () => {
  const torrents = [
    sampleTorrent({ id: '1', labels: ['Film'], state: 'paused' }),
    sampleTorrent({ id: '2', labels: ['Film'] }),
    sampleTorrent({ id: '3', labels: ['Filmzene'] }),
    sampleTorrent({ id: '4' }),
  ];
  const ids = (...filter: [Parameters<typeof filterTorrents>[1], Parameters<typeof filterTorrents>[2]]) => filterTorrents(torrents, ...filter, 'minta').map(torrent => torrent.id);
  assert.deepEqual(ids('downloading', { kind: 'label', label: 'Film' }), ['2']);
  assert.deepEqual(ids('all', { kind: 'none' }), ['4']);
});
