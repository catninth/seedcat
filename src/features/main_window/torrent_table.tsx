import { memo, useCallback, useId, useMemo, useRef, useState, type KeyboardEvent, type MouseEvent, type PointerEvent } from 'react';
import { Checkbox, Progress } from '@/components/controls';
import { Spacer } from '@/components/data_table';
import { Icon, LabelledIcon } from '@/components/icon';
import type { IconName } from '@/components/icon_paths';
import { below, Menu, type MenuPosition } from '@/components/menu';
import { useVirtualRows } from '@/components/virtual_rows';
import { DEFAULT_TORRENT_SORT, TORRENT_COLUMNS } from '@/logic/columns';
import { formatShortDate } from '@/logic/format';
import { selectByKey, selectForMenu, selectRow, type RowSelection } from '@/logic/row_selection';
import { sortRows, usableSort, type Sort } from '@/logic/sort_rows';
import { useStoredState } from '@/logic/stored_state';
import { runTorrentKey } from '@/logic/use_shortcuts';
import type { TorrentCommands } from '@/logic/torrent_commands';
import { torrentProgress } from '@/logic/torrent_progress';
import { STATUS_LABELS, torrentStatus, unfinishedPercent, type ListedTorrent, type TorrentStatus } from '@/logic/torrent_status';

const ROW_HEIGHT = 47;
const HEADER_HEIGHT = 36;
const EDGE_COLUMN = 40;
const MIN_WIDTH = 44;

const WIDTHS: Record<string, number> = { name: 184, status: 164, size: 72, down: 80, up: 80, eta: 82, ratio: 56, queue: 46, seeds: 64, peers: 64, labels: 70, priority: 72, added: 90, completed: 84, uploaded: 80, seedTime: 84, path: 170 };
const NUMERIC = new Set(['size', 'down', 'up', 'eta', 'ratio', 'queue', 'seeds', 'peers', 'uploaded', 'seedTime']);
const STATUS_LOOKS: Record<TorrentStatus, { icon: IconName; color: string }> = {
  downloading: { icon: 'download', color: 'color-down' },
  waitingForData: { icon: 'waiting', color: '' },
  fetchingMetadata: { icon: 'list', color: '' },
  checking: { icon: 'checking', color: '' },
  moving: { icon: 'move', color: '' },
  queuedToDownload: { icon: 'queue', color: 'color-muted' },
  queuedToSeed: { icon: 'queue', color: 'color-muted' },
  seeding: { icon: 'upload', color: 'color-up' },
  finished: { icon: 'check', color: 'color-up' },
  paused: { icon: 'stop', color: 'color-muted' },
  error: { icon: 'warning', color: 'color-error' },
};
const STOPPED: ReadonlySet<TorrentStatus> = new Set(['paused', 'finished', 'error']);

type TorrentColumn = typeof TORRENT_COLUMNS[number];

function StatusCell({ torrent }: { torrent: ListedTorrent }) {
  const status = torrentStatus(torrent);
  const { icon, color } = STATUS_LOOKS[status];
  const text = torrent.error ?? STATUS_LABELS[status];
  const percent = unfinishedPercent(torrent);
  return (
    <>
      <div className={`status-line ${color}`}>
        <Icon name={icon} size={15} />
        <span className="ellipsis" title={text}>{text}</span>
        {torrent.forced && !STOPPED.has(status) && <LabelledIcon name="forced" size={12} label="Kényszerített indítás" className="forced" />}
      </div>
      {percent && <div className="status-progress"><Progress fraction={torrentProgress(torrent)} tone={status === 'error' ? 'error' : status === 'downloading' ? 'down' : undefined} /><span>{percent}</span></div>}
    </>
  );
}

function TorrentCell({ column, torrent }: { column: TorrentColumn; torrent: ListedTorrent }) {
  if (column.id === 'name') {
    return <div className="torrent-name"><span className="ellipsis" title={torrent.name}>{torrent.name}</span>{torrent.private && <LabelledIcon name="lock" size={14} label="Privát torrent" className="icon-box muted" />}</div>;
  }
  if (column.id === 'status') return <StatusCell torrent={torrent} />;
  const text = column.text(torrent);
  const date = column.id === 'added' ? torrent.addedAt : column.id === 'completed' ? torrent.completedAt : null;
  const color = column.id === 'down' ? 'color-down' : column.id === 'up' ? 'color-up' : '';
  return <div className={`ellipsis ${color}`} title={text}>{date === null ? text : formatShortDate(date)}</div>;
}

interface TorrentRowProps {
  torrent: ListedTorrent;
  domId: string;
  index: number;
  columns: TorrentColumn[];
  selected: boolean;
  active: boolean;
  onPress: (id: string, event: MouseEvent) => void;
  onToggle: (id: string) => void;
  onOpen: () => void;
}

const TorrentRow = memo(({ torrent, domId, index, columns, selected, active, onPress, onToggle, onOpen }: TorrentRowProps) => (
  <tr role="row" id={domId} data-torrent={torrent.id} aria-rowindex={index + 2} aria-selected={selected} className={active ? 'torrent-row active' : 'torrent-row'} onMouseDown={event => onPress(torrent.id, event)} onDoubleClick={onOpen}>
    <td role="gridcell" className="check-cell" onMouseDown={event => { if (event.button === 0) event.stopPropagation(); }} onDoubleClick={event => event.stopPropagation()}><Checkbox checked={selected} label={torrent.name} tabIndex={-1} onChange={() => onToggle(torrent.id)} /></td>
    {columns.map(column => <td key={column.id} role="gridcell" className={NUMERIC.has(column.id) ? 'end' : undefined}><TorrentCell column={column} torrent={torrent} /></td>)}
    <td role="presentation" />
  </tr>
));

interface TableLayout {
  widths: Record<string, number>;
  visible: Record<string, boolean>;
  sort: Sort;
}

interface TorrentTableProps {
  torrents: ListedTorrent[];
  selection: RowSelection;
  commands: TorrentCommands;
  onSelectionChange: (selection: RowSelection) => void;
  onMenu: (position: MenuPosition) => void;
}

export function TorrentTable({ torrents, selection, commands, onSelectionChange, onMenu }: TorrentTableProps) {
  const tableId = useId();
  const gridRef = useRef<HTMLDivElement>(null);
  const [layout, setLayout] = useStoredState<TableLayout>('table.torrents', { widths: {}, visible: {}, sort: DEFAULT_TORRENT_SORT });
  const [columnsMenu, setColumnsMenu] = useState<MenuPosition | null>(null);
  const isVisible = (column: TorrentColumn) => column.id === 'name' || (layout.visible[column.id] ?? !column.hidden);
  const columns = useMemo(() => TORRENT_COLUMNS.filter(isVisible), [layout.visible]);
  const width = (column: TorrentColumn) => layout.widths[column.id] ?? WIDTHS[column.id]!;
  const sort = usableSort(TORRENT_COLUMNS, layout.sort, DEFAULT_TORRENT_SORT)!;
  const rows = useMemo(() => sortRows(torrents, TORRENT_COLUMNS, sort), [torrents, sort]);
  const ids = useMemo(() => rows.map(torrent => torrent.id), [rows]);
  const { first, last, before, after, pageRows, reveal } = useVirtualRows(gridRef, rows.length, ROW_HEIGHT, HEADER_HEIGHT);
  const selectedCount = commands.targets.length;

  const latest = useRef({ ids, selection, commands, onSelectionChange });
  latest.current = { ids, selection, commands, onSelectionChange };
  const press = useCallback((id: string, event: MouseEvent) => {
    const { ids: order, selection: current, onSelectionChange: change } = latest.current;
    change(event.button === 2 ? selectForMenu(order, current, id) : selectRow(order, current, order.indexOf(id), { range: event.shiftKey, toggle: event.ctrlKey }));
  }, []);
  const toggle = useCallback((id: string) => {
    const { ids: order, selection: current, onSelectionChange: change } = latest.current;
    change(selectRow(order, current, order.indexOf(id), { range: false, toggle: true }));
  }, []);
  const openFolder = useCallback(() => latest.current.commands.openFolder(), []);

  const handleKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    if (event.target !== event.currentTarget) return;
    if (runTorrentKey(commands, event)) {
      event.preventDefault();
      return;
    }
    const next = selectByKey(ids, selection, event, pageRows);
    if (!next) return;
    event.preventDefault();
    onSelectionChange(next);
    if (next.active !== selection.active) reveal(next.active === null ? -1 : ids.indexOf(next.active));
  };
  const handleContextMenu = (event: MouseEvent<HTMLDivElement>) => {
    event.preventDefault();
    if ((event.target as Element).closest('[data-torrent]')) {
      gridRef.current?.focus({ preventScroll: true });
      onMenu({ x: event.clientX, y: event.clientY });
      return;
    }
    if (event.button === 2 || !selectedCount) return;
    const row = document.getElementById(`${tableId}${selection.active}`);
    const box = (row ?? event.currentTarget).getBoundingClientRect();
    onMenu({ x: box.left + 60, y: row ? box.bottom : box.top + HEADER_HEIGHT });
  };
  const clearOnBlank = (event: MouseEvent<HTMLDivElement>) => {
    if (event.target === event.currentTarget && event.nativeEvent.offsetX < event.currentTarget.clientWidth && event.nativeEvent.offsetY < event.currentTarget.clientHeight) onSelectionChange({ ...selection, selected: new Set() });
  };
  const resize = (column: TorrentColumn, event: PointerEvent<HTMLSpanElement>) => {
    event.preventDefault();
    const handle = event.currentTarget;
    const startX = event.clientX;
    const startWidth = handle.parentElement!.offsetWidth;
    handle.setPointerCapture(event.pointerId);
    handle.onpointermove = move => setLayout(current => ({ ...current, widths: { ...current.widths, [column.id]: Math.max(MIN_WIDTH, Math.round(startWidth + move.clientX - startX)) } }));
    handle.onlostpointercapture = () => { handle.onpointermove = null; };
  };
  const sortBy = (column: string) => setLayout(current => ({ ...current, sort: { column, descending: sort.column === column && !sort.descending } }));

  return (
    <>
      <div ref={gridRef} role="grid" tabIndex={0} className="grid" aria-label="Torrentlista" aria-multiselectable="true" aria-rowcount={rows.length + 1} aria-activedescendant={selection.active !== null && ids.indexOf(selection.active) >= first && ids.indexOf(selection.active) < last ? `${tableId}${selection.active}` : undefined} onKeyDown={handleKeyDown} onContextMenu={handleContextMenu} onMouseDown={clearOnBlank}>
        <table role="presentation" className="table torrent-table" style={{ minWidth: columns.reduce((sum, column) => sum + width(column), 2 * EDGE_COLUMN) }}>
          <colgroup><col style={{ width: EDGE_COLUMN }} />{columns.map(column => <col key={column.id} style={{ width: column.id === 'name' ? undefined : width(column) }} />)}<col style={{ width: EDGE_COLUMN }} /></colgroup>
          <thead role="rowgroup">
            <tr role="row" aria-rowindex={1}>
              <th role="columnheader" className="check-cell"><Checkbox checked={selectedCount === 0 ? false : selectedCount === rows.length ? true : 'indeterminate'} label="Mind kijelölése" onChange={() => onSelectionChange({ ...selection, selected: new Set(selectedCount === rows.length ? [] : ids) })} /></th>
              {columns.map(column => {
                const direction = sort.column === column.id ? sort.descending ? 'descending' : 'ascending' : undefined;
                return (
                  <th key={column.id} role="columnheader" aria-sort={direction} className={NUMERIC.has(column.id) ? 'end' : undefined}>
                    <button type="button" className="sort" title={column.header} onClick={() => sortBy(column.id)}><span className="ellipsis">{column.header}</span>{direction && <span aria-hidden="true">{direction === 'ascending' ? '↑' : '↓'}</span>}</button>
                    <span aria-hidden="true" className="resize" onPointerDown={event => resize(column, event)} />
                  </th>
                );
              })}
              <th role="columnheader"><button type="button" className="button ghost icon-only small" aria-label="Oszlopok megjelenítése" title="Oszlopok" onClick={event => setColumnsMenu(below(event.currentTarget))}><Icon name="columns" size={16} /></button></th>
            </tr>
          </thead>
          <tbody role="rowgroup">
            <Spacer height={before} columns={columns.length + 2} />
            {rows.slice(first, last).map((torrent, index) => <TorrentRow key={torrent.id} torrent={torrent} domId={`${tableId}${torrent.id}`} index={first + index} columns={columns} selected={selection.selected.has(torrent.id)} active={selection.active === torrent.id} onPress={press} onToggle={toggle} onOpen={openFolder} />)}
            <Spacer height={after} columns={columns.length + 2} />
          </tbody>
        </table>
      </div>
      {columnsMenu && (
        <Menu label="Látható oszlopok" position={columnsMenu} width={220} onClose={() => setColumnsMenu(null)}>
          <div className="menu-title">Látható oszlopok</div>
          {TORRENT_COLUMNS.slice(1).map(column => <div key={column.id} className="menu-line"><Checkbox checked={isVisible(column)} label={column.header} onChange={() => setLayout(current => ({ ...current, visible: { ...current.visible, [column.id]: !isVisible(column) } }))} /><span>{column.header}</span></div>)}
        </Menu>
      )}
    </>
  );
}
