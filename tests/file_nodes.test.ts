import assert from 'node:assert/strict';
import { test } from 'node:test';
import { buildFileNodes, flattenFileNodes, toggledPriority, wantedBytes, withPriority } from '../src/logic/file_nodes.ts';
import type { FilePriority, TorrentFile } from '../src/lib/types.ts';

const files = (entries: [string, FilePriority][]): TorrentFile[] => entries.map(([path, priority], position) => ({ index: position * 10, path, sizeBytes: 100, completedBytes: 25, priority }));
const mixed = files([['a/x/1', 'high'], ['a/x/2', 'skip'], ['a/3', 'low'], ['b', 'normal']]);

test('a folder shows the combined state of everything below it', () => {
  const [folder] = buildFileNodes(mixed);
  assert.deepEqual(folder!.totals, { sizeBytes: 300, progress: 0.25, checked: 'indeterminate', priority: null });
  assert.deepEqual(buildFileNodes(files([['a/1', 'skip'], ['a/2', 'skip']]))[0]!.totals, { sizeBytes: 200, progress: 1, checked: false, priority: 'skip' });
});

test('skipped files do not count toward the progress or priority of their folder', () => {
  const [folder] = buildFileNodes(files([['a/1', 'high'], ['a/2', 'skip']]).map(file => file.priority === 'skip' ? { ...file, completedBytes: 0 } : file));
  assert.deepEqual(folder!.totals, { sizeBytes: 200, progress: 0.25, checked: 'indeterminate', priority: 'high' });
});

test('ticking a partly selected folder keeps the chosen priorities', () => {
  const [folder] = buildFileNodes(mixed);
  const { indexes, priority } = toggledPriority(folder!);
  assert.deepEqual(withPriority(mixed, indexes, priority).map(file => file.priority), ['high', 'normal', 'low', 'normal']);
});

test('unticking a full folder skips only its own files', () => {
  const selected = files([['a/1', 'high'], ['a/2', 'low'], ['ab/3', 'normal']]);
  const { indexes, priority } = toggledPriority(buildFileNodes(selected)[0]!);
  const next = withPriority(selected, indexes, priority);
  assert.deepEqual(next.map(file => file.priority), ['skip', 'skip', 'normal']);
  assert.equal(wantedBytes(next), 100);
});

test('a file and a folder with the same name stay separate rows', () => {
  const nodes = buildFileNodes(files([['minta/1', 'normal'], ['minta', 'normal'], ['minta', 'normal']]));
  assert.equal(new Set(nodes.map(node => node.path)).size, 3);
});

test('closing a folder hides its whole subtree and nothing else', () => {
  const nodes = buildFileNodes(mixed);
  assert.deepEqual(flattenFileNodes(nodes, new Set(['a/'])).map(node => node.name), ['a', 'b']);
  assert.deepEqual(flattenFileNodes(nodes, new Set(['a/x/'])).map(node => node.name), ['a', 'x', '3', 'b']);
});
