import { useEffect, useMemo } from 'react';
import { ToastRegion, useToast } from '@/components/toast';
import { useAppliedTheme } from '@/components/theme';
import { AddDialog } from '@/features/add_torrent/add_dialog';
import { MainWindow } from '@/features/main_window/main_window';
import { SettingsDialog } from '@/features/settings/settings_dialog';
import { SetupWizard } from '@/features/setup/setup_wizard';
import { TorrentDialogView } from '@/features/torrent_dialogs/torrent_dialogs';
import { ExportDialog } from '@/features/transfer/export_dialog';
import { ImportDialog } from '@/features/transfer/import_dialog';
import { labelsOf } from '@/logic/filters';
import { runAction, setErrorReporter } from '@/logic/notify_error';
import { useApp } from '@/logic/use_app';
import { useTorrents } from '@/logic/use_torrents';
import { useUpdater } from '@/logic/use_updater';

export function App() {
  const app = useApp();
  const store = useTorrents();
  const updater = useUpdater();
  const { toast, notify, dismiss } = useToast();
  const { settings, shownSettings, dialog, openDialog, closeDialog } = app;
  const theme = useAppliedTheme(shownSettings?.theme ?? 'system', shownSettings?.palette ?? '');
  const knownLabels = useMemo(() => labelsOf(store.torrents), [store.torrents]);
  useEffect(() => setErrorReporter(notify), [notify]);
  useEffect(() => {
    const keepFieldMenusOnly = (event: MouseEvent) => { if (!(event.target instanceof HTMLInputElement)) event.preventDefault(); };
    window.addEventListener('contextmenu', keepFieldMenusOnly);
    return () => window.removeEventListener('contextmenu', keepFieldMenusOnly);
  }, []);

  if (!settings || !shownSettings) {
    return app.error ? <div role="alert" className="placeholder full-screen"><h1>A beállítások nem tölthetők be</h1><p>{app.error}</p><button type="button" className="button primary" onClick={app.retry}>Újra</button></div> : <div role="status" className="placeholder full-screen muted">Betöltés…</div>;
  }
  const toggleTheme = () => runAction(app.saveSettings({ ...settings, theme: theme === 'dark' ? 'light' : 'dark' }));
  const shownDialog = app.setupOpen ? undefined : dialog;
  return (
    <>
      <MainWindow store={store} settings={settings} theme={theme} updater={updater} blocked={app.setupOpen || shownDialog !== undefined} unreadableCount={app.unreadableCount} onUnreadableDismiss={app.dismissUnreadable} program={{ importTorrents: () => openDialog({ kind: 'import' }), exportAll: () => openDialog({ kind: 'export', ids: null }), openSetup: app.openSetup, openSettings: () => openDialog({ kind: 'settings' }), toggleTheme }} onAdd={source => openDialog({ kind: 'add', source })} onExport={ids => openDialog({ kind: 'export', ids })} onDialog={request => openDialog({ kind: 'torrent', request })} />
      {app.setupOpen && <SetupWizard initial={settings} onPreview={app.preview} onFinish={app.finishSetup} onClose={app.cancelSetup} />}
      {shownDialog?.kind === 'add' && <AddDialog key={shownDialog.key} source={shownDialog.source} defaultPath={settings.downloadPath} knownLabels={knownLabels} onClose={closeDialog} />}
      {shownDialog?.kind === 'import' && <ImportDialog key={shownDialog.key} notify={notify} onSettingsImported={app.reloadSettings} onClose={closeDialog} />}
      {shownDialog?.kind === 'export' && <ExportDialog key={shownDialog.key} ids={shownDialog.ids} notify={notify} onClose={closeDialog} />}
      {shownDialog?.kind === 'settings' && <SettingsDialog key={shownDialog.key} initial={settings} updater={updater} onPreview={app.preview} onSave={app.saveSettings} onClose={closeDialog} />}
      {shownDialog?.kind === 'torrent' && <TorrentDialogView key={shownDialog.key} request={shownDialog.request} onClose={closeDialog} />}
      <ToastRegion toast={toast} onDismiss={dismiss} />
    </>
  );
}
