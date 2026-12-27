import assert from 'node:assert/strict';
import { test } from 'node:test';
import { chartMaximum, chartPath, rateAt } from '../src/logic/rate_chart.ts';

const now = 1_000_000;
const samples = [{ time: now - 10_000, down: 300, up: 0 }, { time: now, down: 1500 * 1024, up: 200 }];

test('the top of the chart is a round value above every sample', () => {
  assert.equal(chartMaximum([]), 1024);
  assert.equal(chartMaximum(samples), 2 * 1024 ** 2);
  assert.equal(chartMaximum([{ time: now, down: 600 * 1024, up: 0 }]), 1024 ** 2);
});

test('the line starts at zero and ends at the latest sample', () => {
  assert.match(chartPath(samples, 'down', now, chartMaximum(samples), 300, 100), /^M0 99\.0H290\.0L.*L300\.0 [\d.]+$/);
  assert.equal(chartPath([], 'up', now, 1024, 300, 100), 'M0 99.0H300');
});

test('a moment without a sample has no traffic', () => {
  assert.deepEqual(rateAt(samples, now - 1000), { down: 1500 * 1024, up: 200 });
  assert.deepEqual(rateAt(samples, now - 100_000), { down: 0, up: 0 });
});
