import assert from 'node:assert/strict';
import { test } from 'node:test';
import { formatBytes, formatDuration, formatPercent, formatRate, formatShortDate } from '../src/logic/format.ts';

test('sizes switch unit before they need a fourth digit', () => {
  assert.equal(formatBytes(0), '0 B');
  assert.equal(formatBytes(999), '999 B');
  assert.equal(formatBytes(1000), '0,98 KB');
  assert.equal(formatBytes(1024 ** 2 * 1.5), '1,50 MB');
  assert.equal(formatBytes(1024 ** 3 * 15.25), '15,3 GB');
  assert.equal(formatBytes(1024 ** 4 * 250), '250 TB');
});

test('rounding never adds a digit to a size', () => {
  assert.equal(formatBytes(1024 * 9.996), '10,0 KB');
  assert.equal(formatBytes(1024 * 99.96), '100 KB');
  assert.equal(formatBytes(1024 * 999.7), '0,98 MB');
});

test('rates carry the time unit', () => {
  assert.equal(formatRate(2048), '2,00 KB/s');
});

test('an unfinished torrent never shows one hundred percent', () => {
  assert.equal(formatPercent(0.99999), '99,9%');
  assert.equal(formatPercent(1), '100%');
});

test('durations keep the two largest units', () => {
  assert.equal(formatDuration(59.6), '1 p');
  assert.equal(formatDuration(86_400 + 3600), '1 nap 1 ó');
  assert.equal(formatDuration(3600 * 5), '5 ó');
});

test('recent dates are named and older ones keep what tells them apart', () => {
  const at = (...parts: [number, number, number, number]) => new Date(...parts).getTime();
  const now = at(2026, 0, 2, 12);
  assert.match(formatShortDate(at(2026, 0, 2, 9) / 1000, now), /^ma 0?9:00$/);
  assert.equal(formatShortDate(at(2026, 0, 1, 23) / 1000, now), 'tegnap');
  assert.match(formatShortDate(at(2025, 11, 24, 9) / 1000, now), /2025/);
});
