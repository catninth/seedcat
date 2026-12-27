export interface NumberRules {
  scale?: number;
  decimals?: number;
  min?: number;
  max?: number;
  required?: boolean;
}

export type ParsedNumber = { valid: true; value: number | null } | { valid: false; message: string };

export const RATE_RULES: NumberRules = { scale: 1024, min: 1 };
export const PORT_RULES: NumberRules = { min: 1, max: 65_535, required: true };
export const ACTIVE_LIMIT_RULES: NumberRules = { min: 1 };
export const SEED_RATIO_RULES: NumberRules = { decimals: 2 };
export const SEED_HOURS_RULES: NumberRules = { min: 1, scale: 60 };

const rangeMessage = (min: number, max: number, decimals: number): string => {
  const kind = decimals ? 'számot' : 'egész számot';
  if (max < Number.MAX_SAFE_INTEGER) return `${min} és ${max} közötti ${kind} adj meg.`;
  return `Legalább ${min} értékű ${kind} adj meg.`;
};

export function parseNumber(text: string, { scale = 1, decimals = 0, min = 0, max = Number.MAX_SAFE_INTEGER, required = false }: NumberRules): ParsedNumber {
  const trimmed = text.trim();
  const parsed = Number(trimmed.replace(',', '.'));
  const pattern = decimals ? /^\d+([.,]\d*)?$/ : /^\d+$/;
  const valid = trimmed ? pattern.test(trimmed) && parsed >= min && parsed <= max : !required;
  if (!valid) return { valid, message: rangeMessage(min, max, decimals) };
  return { valid, value: trimmed ? Math.round(parsed * scale * 10 ** decimals) / 10 ** decimals : null };
}

export const numberText = (value: number | null, { scale = 1, decimals = 0 }: NumberRules): string =>
  value === null ? '' : String(Number((value / scale).toFixed(decimals))).replace('.', ',');
