import { useEffect } from 'react';
import { isMagnet } from '@/logic/torrent_source';
import type { TorrentCommands } from '@/logic/torrent_commands';
import type { TorrentSource } from '@/lib/types';

interface GlobalShortcuts {
  enabled: boolean;
  openAdd: (source: TorrentSource | null) => void;
  focusSearch: () => void;
}

export function useGlobalShortcuts({ enabled, openAdd, focusSearch }: GlobalShortcuts): void {
  useEffect(() => {
    if (!enabled) return;
    const paste = (event: ClipboardEvent) => {
      const uri = event.clipboardData?.getData('text').trim() ?? '';
      if (event.target instanceof HTMLInputElement || !isMagnet(uri)) return;
      event.preventDefault();
      openAdd({ kind: 'magnet', uri });
    };
    const press = (event: KeyboardEvent) => {
      if (!event.ctrlKey || (event.key !== 'o' && event.key !== 'f')) return;
      event.preventDefault();
      if (event.key === 'o') openAdd(null);
      else focusSearch();
    };
    window.addEventListener('paste', paste);
    window.addEventListener('keydown', press);
    return () => {
      window.removeEventListener('paste', paste);
      window.removeEventListener('keydown', press);
    };
  }, [enabled, openAdd, focusSearch]);
}

export function runTorrentKey(commands: TorrentCommands, { key, ctrlKey, shiftKey }: Pick<KeyboardEvent, 'key' | 'ctrlKey' | 'shiftKey'>): boolean {
  if (key === 'Delete') commands.remove(shiftKey);
  else if (ctrlKey && key === 'ArrowUp') commands.moveInQueue('up');
  else if (ctrlKey && key === 'ArrowDown') commands.moveInQueue('down');
  else if (key === 'Enter') commands.openFolder();
  else return false;
  return true;
}
