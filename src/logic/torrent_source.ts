import type { TorrentSource } from '@/lib/types';

export const isMagnet = (text: string): boolean => /^magnet:\?/i.test(text.trim());

export const INVALID_SOURCE = 'Ez nem magnet link és nem .torrent fájl útvonala.';

export function parseSource(text: string): TorrentSource | null {
  const value = text.trim();
  if (isMagnet(value)) return { kind: 'magnet', uri: value };
  return /\.torrent$/i.test(value) ? { kind: 'file', path: value } : null;
}
