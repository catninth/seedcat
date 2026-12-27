const UNITS = ['B', 'KB', 'MB', 'GB', 'TB', 'PB'];
const numberFormats = [0, 1, 2].map(digits => new Intl.NumberFormat('hu-HU', { minimumFractionDigits: digits, maximumFractionDigits: digits }));
const integer = new Intl.NumberFormat('hu-HU', { maximumFractionDigits: 0 });
const dateTime = new Intl.DateTimeFormat('hu-HU', { year: 'numeric', month: '2-digit', day: '2-digit', hour: '2-digit', minute: '2-digit' });

export const MISSING = '–';

export const formatInteger = (value: number): string => integer.format(value);

export function formatBytes(bytes: number): string {
  let unit = 0;
  let value = bytes;
  while (value >= 999.5 && unit < UNITS.length - 1) {
    value /= 1024;
    unit += 1;
  }
  const digits = unit === 0 || value >= 99.95 ? 0 : value >= 9.995 ? 1 : 2;
  return `${numberFormats[digits]!.format(value)} ${UNITS[unit]}`;
}

export const formatRate = (bytesPerSecond: number): string => `${formatBytes(bytesPerSecond)}/s`;

export const formatPercent = (fraction: number): string => {
  const percent = Math.floor(Math.min(1, Math.max(0, fraction)) * 1000) / 10;
  return `${numberFormats[percent === 100 ? 0 : 1]!.format(percent)}%`;
};

export const formatRatio = (ratio: number | null): string => ratio === null ? MISSING : numberFormats[2]!.format(ratio);

export function formatDuration(seconds: number): string {
  const total = Math.max(0, Math.round(seconds));
  const days = Math.floor(total / 86_400);
  const hours = Math.floor((total % 86_400) / 3600);
  const minutes = Math.floor((total % 3600) / 60);
  if (days >= 100) return `${integer.format(days)} nap`;
  if (days) return hours ? `${days} nap ${hours} ó` : `${days} nap`;
  if (hours) return minutes ? `${hours} ó ${minutes} p` : `${hours} ó`;
  if (minutes) return total % 60 ? `${minutes} p ${total % 60} mp` : `${minutes} p`;
  return `${total} mp`;
}

export const formatDate = (epochSeconds: number): string => dateTime.format(epochSeconds * 1000);

export const collator = new Intl.Collator('hu', { numeric: true, sensitivity: 'base' });
