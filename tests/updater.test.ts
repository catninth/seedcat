import assert from 'node:assert/strict';
import { test } from 'node:test';
import { createMockApi, mockOptions } from '../src/lib/mock.ts';
import { isUpdating, updateText } from '../src/logic/use_updater.ts';
import type { UpdateState } from '../src/lib/types.ts';

const state: UpdateState = { phase: 'available', current: '1.0.0', version: '1.1.0', notes: null, progress: null, error: null };

test('the text follows the phase of the update', () => {
  assert.equal(updateText(state), 'Elérhető a 1.1.0 verzió.');
  assert.equal(updateText({ ...state, phase: 'downloading', progress: 40 }), 'A 1.1.0 verzió letöltése: 40%');
  assert.equal(updateText({ ...state, phase: 'latest', version: null }), 'Ez a legfrissebb verzió.');
  assert.equal(updateText({ ...state, phase: 'error', error: 'Nincs kapcsolat.' }), 'Nincs kapcsolat.');
});

test('a new action waits for the running one', () => {
  assert.equal(isUpdating({ ...state, phase: 'installing' }), true);
  assert.equal(isUpdating(state), false);
});

test('a check reports its progress and its result', async () => {
  const api = createMockApi(mockOptions('?torrents=1'));
  const phases: string[] = [];
  await api.onUpdateState(next => phases.push(next.phase));
  await api.checkUpdate();
  assert.deepEqual(phases, ['checking', 'latest']);
});
