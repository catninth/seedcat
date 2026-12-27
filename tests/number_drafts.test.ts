import assert from 'node:assert/strict';
import { test } from 'node:test';
import { createMockApi, mockOptions } from '../src/lib/mock.ts';
import { draftText, settingsProblems } from '../src/logic/number_drafts.ts';

const settings = await createMockApi(mockOptions('?torrents=1')).getSettings();

test('typed text stays as written while it means the saved value', () => {
  const limited = { ...settings, downloadLimit: 1024 ** 2 };
  assert.equal(draftText(limited, { downloadLimit: '1,0' }, 'downloadLimit'), '1,0');
  assert.equal(draftText({ ...limited, downloadLimit: 2 * 1024 ** 2 }, { downloadLimit: '1,0' }, 'downloadLimit'), '2');
});

test('an invalid draft stays visible and names its section', () => {
  const drafts = { listenPort: '70000' };
  assert.equal(draftText(settings, drafts, 'listenPort'), '70000');
  assert.equal(settingsProblems(settings, drafts).listenPort?.section, 'network');
});

test('fields of a switched off option cannot block saving', () => {
  const drafts = { scheduledUploadLimit: '-1', seedRatioGoal: '' };
  assert.deepEqual(settingsProblems({ ...settings, schedule: null, seedRatioGoal: null }, drafts), {});
  assert.equal(settingsProblems({ ...settings, seedRatioGoal: 2 }, drafts).seedRatioGoal?.section, 'queue');
});

test('an empty folder is reported in its section', () => {
  assert.equal(settingsProblems({ ...settings, incompletePath: ' ' }, {}).incompletePath?.section, 'folders');
});
