import assert from 'node:assert/strict';
import { test } from 'node:test';
import { EMPTY_SELECTION, selectByKey, selectForMenu, selectRow } from '../src/logic/row_selection.ts';

const ids = [...'abcde'];
const plain = { range: false, toggle: false };
const press = (key: string, modifiers: { ctrlKey?: boolean; shiftKey?: boolean } = {}) => ({ key, ctrlKey: false, shiftKey: false, ...modifiers });

test('a range starts at the last row chosen without shift', () => {
  const first = selectRow(ids, EMPTY_SELECTION, 1, plain);
  assert.deepEqual([...selectRow(ids, first, 3, { range: true, toggle: false }).selected], ['b', 'c', 'd']);
  assert.deepEqual([...selectRow(ids, first, 0, { range: true, toggle: false }).selected], ['a', 'b']);
});

test('toggling adds and removes a single row', () => {
  const both = selectRow(ids, selectRow(ids, EMPTY_SELECTION, 1, plain), 3, { range: false, toggle: true });
  assert.deepEqual([...both.selected], ['b', 'd']);
  assert.deepEqual([...selectRow(ids, both, 1, { range: false, toggle: true }).selected], ['d']);
});

test('opening the menu keeps a selection that holds the row', () => {
  const all = selectByKey(ids, EMPTY_SELECTION, press('a', { ctrlKey: true }), 10)!;
  assert.equal(selectForMenu(ids, all, 'c').selected.size, 5);
  assert.deepEqual([...selectForMenu(ids, selectRow(ids, EMPTY_SELECTION, 0, plain), 'c').selected], ['c']);
});

test('keys move, extend and clear the selection within the list', () => {
  const start = selectByKey(ids, EMPTY_SELECTION, press('ArrowDown'), 10)!;
  assert.deepEqual([...start.selected], ['a']);
  assert.deepEqual([...selectByKey(ids, start, press('End', { shiftKey: true }), 10)!.selected], ids);
  const moved = selectByKey(ids, start, press('ArrowDown', { ctrlKey: true }), 10)!;
  assert.deepEqual([moved.active, [...moved.selected]], ['b', ['a']]);
  assert.equal(selectByKey(ids, start, press('Escape'), 10)!.selected.size, 0);
  assert.equal(selectByKey(ids, start, press('x'), 10), null);
});
