import { useCallback, useEffect, useState } from 'react';
import { errorMessage, runAction } from '@/logic/notify_error';
import type { TorrentDialog } from '@/logic/torrent_commands';
import { api } from '@/lib/api';
import type { Settings, TorrentId, TorrentSource } from '@/lib/types';

export type DialogRequest =
  | { kind: 'add'; source: TorrentSource | null }
  | { kind: 'import' }
  | { kind: 'export'; ids: TorrentId[] | null }
  | { kind: 'settings' }
  | { kind: 'torrent'; request: TorrentDialog };
export type OpenDialog = DialogRequest & { key: string };

export function useApp() {
  const [settings, setSettings] = useState<Settings | null>(null);
  const [previewed, setPreviewed] = useState<Partial<Settings> | null>(null);
  const [setupOpen, setSetupOpen] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [dialogs, setDialogs] = useState<OpenDialog[]>([]);
  const [unreadableCount, setUnreadableCount] = useState(0);

  const preview = useCallback((patch: Partial<Settings> | null) => setPreviewed(current => patch && { ...current, ...patch }), []);
  const openDialog = useCallback((request: DialogRequest) => setDialogs(current => [...current, { ...request, key: crypto.randomUUID() }]), []);
  const closeDialog = useCallback(() => setDialogs(current => current.slice(1)), []);

  useEffect(() => {
    let active = true;
    let unsubscribe: (() => void) | undefined;
    runAction(api.onOpenRequest(source => { if (active) openDialog({ kind: 'add', source }); }).then(stop => {
      if (active) unsubscribe = stop;
      else stop();
    }));
    return () => { active = false; unsubscribe?.(); };
  }, [openDialog]);

  const load = useCallback(() => {
    setError(null);
    api.getSettings().then(loaded => {
      setSettings(loaded);
      if (!loaded.setupCompleted) setSetupOpen(true);
    }, (reason: unknown) => setError(errorMessage(reason)));
  }, []);
  useEffect(load, [load]);
  useEffect(() => runAction(api.unreadableTorrents().then(ids => setUnreadableCount(ids.length))), []);

  const saveSettings = async (next: Settings) => {
    await api.saveSettings(next);
    setSettings(next);
  };
  const closeSetup = () => {
    preview(null);
    setSetupOpen(false);
  };
  return {
    settings,
    shownSettings: settings && { ...settings, ...previewed },
    error,
    retry: load,
    preview,
    saveSettings,
    reloadSettings: () => runAction(api.getSettings().then(setSettings)),
    dialog: dialogs[0],
    openDialog,
    closeDialog,
    unreadableCount,
    dismissUnreadable: () => setUnreadableCount(0),
    setupOpen,
    openSetup: () => setSetupOpen(true),
    cancelSetup: settings?.setupCompleted ? closeSetup : undefined,
    finishSetup: async (next: Settings) => {
      await saveSettings(next);
      closeSetup();
    },
  };
}
