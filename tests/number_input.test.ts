import assert from 'node:assert/strict';
import { test } from 'node:test';
import { numberText, parseNumber, PORT_RULES, RATE_RULES, SEED_RATIO_RULES } from '../src/logic/number_input.ts';

test('an empty limit means no limit while a required number refuses it', () => {
  assert.deepEqual(parseNumber(' ', RATE_RULES), { valid: true, value: null });
  assert.equal(parseNumber('', PORT_RULES).valid, false);
});

test('numbers are scaled for storage and shown in the unit of the field', () => {
  assert.deepEqual(parseNumber('512', RATE_RULES), { valid: true, value: 512 * 1024 });
  assert.equal(numberText(512 * 1024, RATE_RULES), '512');
  assert.deepEqual(parseNumber('1,25', SEED_RATIO_RULES), { valid: true, value: 1.25 });
  assert.equal(numberText(1.25, SEED_RATIO_RULES), '1,25');
});

test('a port outside its range names the allowed range', () => {
  assert.deepEqual(parseNumber('70000', PORT_RULES), { valid: false, message: '1 és 65535 közötti egész számot adj meg.' });
  assert.equal(parseNumber('12x', PORT_RULES).valid, false);
});
