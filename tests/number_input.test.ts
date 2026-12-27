import assert from 'node:assert/strict';
import { test } from 'node:test';
import { numberText, parseNumber, PORT_RULES, RATE_RULES, SEED_RATIO_RULES } from '../src/logic/number_input.ts';

test('an empty limit means no limit while a required number refuses it', () => {
  assert.deepEqual(parseNumber(' ', RATE_RULES), { valid: true, value: null });
  assert.equal(parseNumber('', PORT_RULES).valid, false);
});

test('numbers are scaled for storage and shown in the unit of the field', () => {
  assert.deepEqual(parseNumber('0,5', RATE_RULES), { valid: true, value: 512 * 1024 });
  assert.equal(numberText(512 * 1024, RATE_RULES), '0,5');
  assert.deepEqual(parseNumber('1,25', SEED_RATIO_RULES), { valid: true, value: 1.25 });
  assert.equal(numberText(1.25, SEED_RATIO_RULES), '1,25');
});

test('a limit is stored as whole bytes and the smallest one stays editable', () => {
  assert.deepEqual(parseNumber('0,01', RATE_RULES), { valid: true, value: 10_486 });
  assert.equal(parseNumber(numberText(1024, RATE_RULES), RATE_RULES).valid, true);
  assert.deepEqual(parseNumber('0', RATE_RULES), { valid: false, message: 'Legalább 0,001 értékű számot adj meg.' });
});

test('a port outside its range names the allowed range', () => {
  assert.deepEqual(parseNumber('70000', PORT_RULES), { valid: false, message: '1 és 65535 közötti egész számot adj meg.' });
  assert.equal(parseNumber('12x', PORT_RULES).valid, false);
});
