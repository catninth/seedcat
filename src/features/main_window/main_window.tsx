import { useCallback, useDeferredValue, useMemo, useRef, useState } from 'react';
import { SleepingCat } from '@/components/cat';
import { Icon } from '@/components/icon';
import type { MenuPosition } from '@/components/menu';
import { DetailsPanel, type DetailTab } from '@/features/main_window/details_panel';
import { Sidebar, type ProgramActions } from '@/features/main_window/sidebar';
import { Toolbar } from '@/features/main_window/toolbar';
import { TorrentMenu, type TorrentMenuKind } from '@/features/main_window/torrent_menus';
import { TorrentTable } from '@/features/main_window/torrent_table';
import { UpdateNotice } from '@/features/update/update_notice';
import { filterTorrents, labelsOf, usableLabelFilter, type LabelFilter, type StatusFilter } from '@/logic/filters';
import { formatBytes, formatInteger } from '@/logic/format';
import { EMPTY_SELECTION, type RowSelection } from '@/logic/row_selection';
import { useStoredState } from '@/logic/stored_state';
import { createTorrentCommands, eligibleFor, type TorrentDialog } from '@/logic/torrent_commands';
import { useGlobalShortcuts } from '@/logic/use_shortcuts';
import type { TorrentStore } from '@/logic/use_torrents';
import type { UpdaterControl } from '@/logic/use_updater';
import type { Settings, TorrentId, TorrentSource } from '@/lib/types';

interface MainWindowProps {
  store: TorrentStore;
  settings: Settings;
  theme: 'light' | 'dark';
  updater: UpdaterControl;
  blocked: boolean;
  unreadableCount: number;
  program: Omit<ProgramActions, 'add'>;
  onUnreadableDismiss: () => void;
  onAdd: (source: TorrentSource | null) => void;
  onExport: (ids: TorrentId[]) => void;
  onDialog: (dialog: TorrentDialog) => void;
}

export function MainWindow({ store, settings, theme, updater, blocked, unreadableCount, program, onUnreadableDismiss, onAdd, onExport, onDialog }: MainWindowProps) {
  const { torrents, stats, loaded, error } = store;
  const [status, setStatus] = useState<StatusFilter>('all');
  const [chosenLabel, setChosenLabel] = useState<LabelFilter>({ kind: 'all' });
  const [search, setSearch] = useState('');
  const [selection, setSelection] = useState<RowSelection>(EMPTY_SELECTION);
  const [menu, setMenu] = useState<{ kind: TorrentMenuKind; position: MenuPosition } | null>(null);
  const [sidebarOpen, setSidebarOpen] = useState(false);
  const [detailsOpen, setDetailsOpen] = useStoredState('details.open', true);
  const [detailsHeight, setDetailsHeight] = useStoredState('details.height', 290);
  const [tab, setTab] = useStoredState<DetailTab>('details.tab', 'files');
  const searchRef = useRef<HTMLInputElement>(null);
  const deferredSearch = useDeferredValue(search);

  const labels = useMemo(() => labelsOf(torrents), [torrents]);
  const label = usableLabelFilter(chosenLabel, labels, loaded);
  const visible = useMemo(() => filterTorrents(torrents, status, label, deferredSearch), [torrents, status, label, deferredSearch]);
  const selected = useMemo(() => visible.filter(torrent => selection.selected.has(torrent.id)), [visible, selection.selected]);
  const missing = useMemo(() => eligibleFor('missingFiles', torrents), [torrents]);
  const commands = createTorrentCommands(selected, onDialog, onExport);

  const focusSearch = useCallback(() => searchRef.current?.select(), []);
  useGlobalShortcuts({ enabled: !blocked && !menu, openAdd: onAdd, focusSearch });

  const add = () => onAdd(null);
  const inSidebar = <Arguments extends unknown[]>(action: (...values: Arguments) => void) => (...values: Arguments) => { setSidebarOpen(false); action(...values); };
  const clearFilters = () => {
    setStatus('all');
    setChosenLabel({ kind: 'all' });
    setSearch('');
  };
  const counted = selected.length ? selected : torrents;
  const totalBytes = counted.reduce((sum, torrent) => sum + torrent.wantedBytes, 0);

  return (
    <div className="app" inert={blocked}>
      <Sidebar store={store} settings={settings} theme={theme} open={sidebarOpen} status={status} label={label} program={{ add: inSidebar(add), importTorrents: inSidebar(program.importTorrents), exportAll: inSidebar(program.exportAll), openSetup: inSidebar(program.openSetup), openSettings: inSidebar(program.openSettings), toggleTheme: program.toggleTheme }} onStatusChange={inSidebar(setStatus)} onLabelChange={inSidebar(setChosenLabel)} />
      <main className="main">
        <Toolbar commands={commands} search={search} searchRef={searchRef} onSearchChange={setSearch} onMenu={(kind, position) => setMenu({ kind, position })} onSidebarToggle={() => setSidebarOpen(open => !open)} />
        <UpdateNotice updater={updater} />
        {missing.length > 0 && (
          <div role="status" className="notice error">
            <span className="icon-box"><Icon name="warning" /></span>
            <strong className="text">{formatInteger(missing.length)} torrent fájljai hiányoznak.</strong>
            <button type="button" className="button small" onClick={() => onDialog({ kind: 'missingFiles', torrents: missing })}>Megnézem</button>
          </div>
        )}
        {unreadableCount > 0 && (
          <div role="status" className="notice">
            <span className="icon-box"><Icon name="info" /></span>
            <span className="text"><strong>{formatInteger(unreadableCount)} torrentet nem sikerült betölteni.</strong> A letöltött fájlok megmaradtak, a torrenteket add hozzá újra.</span>
            <button type="button" className="button ghost icon-only small" aria-label="Figyelmeztetés bezárása" onClick={onUnreadableDismiss}><Icon name="close" size={16} /></button>
          </div>
        )}
        <div className="list-area">
          {error ? (
            <div role="alert" className="placeholder"><span className="icon-box color-error"><Icon name="warning" size={40} /></span><h1>A torrentlista nem tölthető be</h1><p>{error}</p></div>
          ) : !loaded ? <div role="status" className="placeholder muted">Betöltés…</div> : !torrents.length ? (
            <div className="placeholder">
              <SleepingCat />
              <h1>Még nincs torrented</h1>
              <p>Húzz ide egy .torrent fájlt, illessz be egy magnet linket a Ctrl+V billentyűkkel, vagy hozd át a régi listádat.</p>
              <div className="row wrap">
                <button type="button" className="button primary tall" onClick={add}><Icon name="add" />Torrent hozzáadása</button>
                <button type="button" className="button tall" onClick={program.importTorrents}><Icon name="import" />Importálás</button>
              </div>
            </div>
          ) : !visible.length ? (
            <div role="status" className="placeholder"><span className="icon-box muted"><Icon name="search" size={36} /></span><h1>Nincs találat</h1><button type="button" className="button primary" onClick={clearFilters}>Szűrők törlése</button></div>
          ) : <TorrentTable torrents={visible} selection={selection} commands={commands} onSelectionChange={setSelection} onMenu={position => setMenu({ kind: 'actions', position })} />}
        </div>
        {detailsOpen && torrents.length > 0 && <DetailsPanel store={store} selected={selected} tab={tab} height={detailsHeight} onTabChange={setTab} onHeightChange={setDetailsHeight} onClose={() => setDetailsOpen(false)} />}
        <footer className="footer">
          <strong>{formatInteger(counted.length)} {selected.length ? 'kijelölve' : 'torrent'}, {formatBytes(totalBytes)}</strong>
          <span className="grow" />
          {stats && settings.dht && <span>{formatInteger(stats.dhtNodes)} DHT-csomópont</span>}
          {stats && (stats.listenPort === null ? <span className="color-error">A {settings.listenPort}-es port nem nyílt meg</span> : <span>Port: {stats.listenPort}</span>)}
          <button type="button" className="button ghost" aria-pressed={detailsOpen} onClick={() => setDetailsOpen(open => !open)}><Icon name="panel" size={16} />Részletek</button>
        </footer>
      </main>
      {menu && selected.length > 0 && <TorrentMenu key={menu.kind} kind={menu.kind} position={menu.position} commands={commands} labels={labels} onClose={() => setMenu(null)} onKindChange={kind => setMenu({ ...menu, kind })} />}
    </div>
  );
}
