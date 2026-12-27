import assert from 'node:assert/strict';
import { test } from 'node:test';
import { sortRows, usableSort, type SortValue } from '../src/logic/sort_rows.ts';

const order = (values: SortValue[], descending: boolean): SortValue[] => sortRows(values, [{ id: 'value', sortValue: value => value }], { column: 'value', descending });

test('missing values stay last in both directions', () => {
  assert.deepEqual(order([null, 3, null, 0, 20], false), [0, 3, 20, null, null]);
  assert.deepEqual(order([null, 3, null, 0, 20], true), [20, 3, 0, null, null]);
});

test('names follow Hungarian order and treat digits as numbers', () => {
  assert.deepEqual(order(['resz 10', 'zebra', 'Ősz', 'resz 2', 'alma', 'olaj'], false), ['alma', 'olaj', 'Ősz', 'resz 2', 'resz 10', 'zebra']);
});

test('rows with equal values keep their order when the direction changes', () => {
  const rows = [{ id: 'a', rate: 0 }, { id: 'b', rate: 5 }, { id: 'c', rate: 0 }];
  const ids = (descending: boolean) => sortRows(rows, [{ id: 'rate', sortValue: row => row.rate }], { column: 'rate', descending }).map(row => row.id).join('');
  assert.equal(ids(false), 'acb');
  assert.equal(ids(true), 'bac');
});

test('a stored sort on a column that no longer exists leaves the list as it came', () => {
  assert.deepEqual(sortRows([3, 1, 2], [{ id: 'value', sortValue: value => value }], { column: 'removed', descending: false }), [3, 1, 2]);
});

test('a stored sort is replaced by the default when its column is gone', () => {
  const columns = [{ id: 'value', sortValue: (value: number) => value }];
  const fallback = { column: 'value', descending: true };
  assert.equal(usableSort(columns, { column: 'removed', descending: false }, fallback), fallback);
  assert.deepEqual(usableSort(columns, { column: 'value', descending: false }, fallback), { column: 'value', descending: false });
});
