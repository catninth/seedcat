import assert from 'node:assert/strict';
import { test } from 'node:test';
import { isChosen, itemNotice } from '../src/logic/import_selection.ts';
import type { ImportItem } from '../src/lib/types.ts';

const item = (patch: Partial<ImportItem> = {}): ImportItem => ({ key: 'a', name: 'minta', savePath: 'D:\\Minta', totalBytes: 1, uploadedBytes: 0, seedingSeconds: 0, needsFullCheck: false, writesOutsideSavePath: false, problem: null, ...patch });
const none = new Map<string, boolean>();

test('a torrent writing outside its folder is chosen only by the user', () => {
  const outside = item({ writesOutsideSavePath: true });
  assert.equal(isChosen(outside, none, false), false);
  assert.equal(isChosen(outside, new Map([['a', true]]), false), true);
  assert.match(itemNotice(outside)!, /mappáján kívül/);
});

test('replacing the folder selects the torrent once its files are found', () => {
  assert.equal(isChosen(item({ problem: 'missingData' }), none, false), false);
  assert.equal(isChosen(item(), none, false), true);
});

test('a choice made by the user survives a folder replacement', () => {
  assert.equal(isChosen(item(), new Map([['a', false]]), false), false);
});

test('a torrent the import would reject cannot be chosen', () => {
  for (const problem of ['missingData', 'sizeMismatch', 'missingTorrent', 'unreadable'] as const) {
    assert.equal(isChosen(item({ problem }), new Map([['a', true]]), true), false, problem);
  }
});

test('a listed torrent needs both overwriting and an explicit choice', () => {
  const listed = item({ problem: 'alreadyAdded' });
  assert.equal(isChosen(listed, new Map([['a', true]]), false), false);
  assert.equal(isChosen(listed, none, true), false);
  assert.equal(isChosen(listed, new Map([['a', true]]), true), true);
});
