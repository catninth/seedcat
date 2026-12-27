import type { KeyboardEvent, PointerEvent, ReactNode } from 'react';
import { DataTable, type ColumnLook } from '@/components/data_table';
import { FileTree } from '@/components/file_tree';
import { Icon, LabelledIcon } from '@/components/icon';
import { RateChart } from '@/features/main_window/rate_chart';
import { PEER_COLUMNS, TRACKER_COLUMNS } from '@/logic/columns';
import { formatBytes, formatDate, formatDuration, formatInteger, formatPercent, formatRate, formatRatio, MISSING } from '@/logic/format';
import { torrentProgress, torrentRatio } from '@/logic/torrent_progress';
import { statusText, type ListedTorrent } from '@/logic/torrent_status';
import { useTorrentDetails } from '@/logic/use_torrent_details';
import { SESSION_SERIES, type TorrentStore } from '@/logic/use_torrents';
import type { Peer, TorrentDetails, Tracker } from '@/lib/types';

const TABS = [
  { id: 'files', label: 'Fájlok' },
  { id: 'info', label: 'Info' },
  { id: 'peers', label: 'Peerek' },
  { id: 'trackers', label: 'Trackerek' },
  { id: 'chart', label: 'Grafikon' },
] as const;
export type DetailTab = typeof TABS[number]['id'];

const MIN_HEIGHT = 160;
const MAX_HEIGHT = 560;
const KEY_STEP = 20;

const PEER_LOOKS: Record<string, ColumnLook<Peer>> = {
  address: { width: 22, cell: peer => <span className="row">{peer.encrypted && <LabelledIcon name="lock" size={14} label="Titkosított kapcsolat" className="icon-box color-up" />}<span className="ellipsis">{peer.address}</span></span> },
  client: { width: 20 },
  progress: { width: 12, end: true },
  down: { width: 12, end: true },
  up: { width: 12, end: true },
  downloaded: { width: 11, end: true },
  uploaded: { width: 11, end: true },
};
const TRACKER_LOOKS: Record<string, ColumnLook<Tracker>> = {
  url: { width: 38 },
  status: { width: 30, cell: tracker => <span className={tracker.status === 'error' ? 'color-error' : undefined}>{TRACKER_COLUMNS[1]!.text(tracker)}</span> },
  next: { width: 14 },
  seeds: { width: 9, end: true },
  peers: { width: 9, end: true },
};

const limitText = (limit: number | null): string => limit === null ? 'nincs' : formatRate(limit);

function InfoView({ torrent, details }: { torrent: ListedTorrent; details: TorrentDetails }) {
  const groups: [string, string][][] = [
    [
      ['Állapot', statusText(torrent)],
      ['Készültség', formatPercent(torrentProgress(torrent))],
      ['Letöltve', formatBytes(torrent.downloadedBytes)],
      ['Feltöltve', formatBytes(torrent.uploadedBytes)],
      ['Arány', formatRatio(torrentRatio(torrent))],
      ['Eldobott adat', formatBytes(details.wastedBytes)],
      ['Seedidő', formatDuration(torrent.seedingSeconds)],
    ],
    [
      ['Teljes méret', torrent.totalBytes ? formatBytes(torrent.totalBytes) : MISSING],
      ['Darabok', details.pieceCount ? `${formatInteger(details.pieceCount)} × ${formatBytes(details.pieceBytes)}` : MISSING],
      ['Letöltési korlát', limitText(torrent.downloadLimit)],
      ['Feltöltési korlát', limitText(torrent.uploadLimit)],
      ['Célmappa', torrent.savePath],
      ['Privát', torrent.private ? 'igen' : 'nem'],
      ['Hozzáadva', formatDate(torrent.addedAt)],
      ['Elkészült', torrent.completedAt === null ? MISSING : formatDate(torrent.completedAt)],
    ],
    [
      ['Létrehozva', details.createdAt === null ? MISSING : formatDate(details.createdAt)],
      ['Készítő', details.createdBy || MISSING],
      ['Megjegyzés', details.comment || MISSING],
      ['Azonosító', torrent.id],
    ],
  ];
  return <div className="info">{groups.map(rows => <dl key={rows[0]![0]}>{rows.map(([term, value]) => <div key={term}><dt>{term}</dt><dd>{value}</dd></div>)}</dl>)}</div>;
}

function Message({ title, text }: { title: string; text?: string }) {
  return <div role="status" className="details-message"><strong>{title}</strong>{text && <span className="muted">{text}</span>}</div>;
}

interface DetailsPanelProps {
  store: TorrentStore;
  selected: ListedTorrent[];
  tab: DetailTab;
  height: number;
  onTabChange: (tab: DetailTab) => void;
  onHeightChange: (height: number) => void;
  onClose: () => void;
}

export function DetailsPanel({ store, selected, tab, height, onTabChange, onHeightChange, onClose }: DetailsPanelProps) {
  const torrent = selected.length === 1 ? selected[0]! : null;
  const { details, error, setFilePriorities } = useTorrentDetails(torrent, tab !== 'chart');
  const setHeight = (next: number) => onHeightChange(Math.round(Math.max(MIN_HEIGHT, Math.min(MAX_HEIGHT, next))));

  const resizeByKey = (event: KeyboardEvent) => {
    if (event.key !== 'ArrowUp' && event.key !== 'ArrowDown') return;
    event.preventDefault();
    setHeight(height + (event.key === 'ArrowUp' ? KEY_STEP : -KEY_STEP));
  };
  const resizeByPointer = (event: PointerEvent<HTMLButtonElement>) => {
    const handle = event.currentTarget;
    const startY = event.clientY;
    const startHeight = handle.parentElement!.offsetHeight;
    handle.setPointerCapture(event.pointerId);
    handle.onpointermove = move => setHeight(startHeight + startY - move.clientY);
    handle.onlostpointercapture = () => { handle.onpointermove = null; };
  };
  const selectTabByKey = (event: KeyboardEvent) => {
    const step = event.key === 'ArrowRight' ? 1 : event.key === 'ArrowLeft' ? -1 : 0;
    if (!step) return;
    event.preventDefault();
    const next = TABS[(TABS.findIndex(item => item.id === tab) + step + TABS.length) % TABS.length]!;
    onTabChange(next.id);
    document.getElementById(`tab-${next.id}`)?.focus();
  };

  const content = (): ReactNode => {
    if (tab === 'chart') return <RateChart history={store.history} series={torrent?.id ?? SESSION_SERIES} />;
    if (!torrent) return selected.length ? <Message title={`${formatInteger(selected.length)} torrent van kijelölve`} text="A részletekhez egyetlen torrentet jelölj ki." /> : <Message title="Nincs kijelölt torrent" />;
    if (error) return <Message title="A részletek nem tölthetők be" text={error} />;
    if (!details) return <Message title="Betöltés…" />;
    if (tab === 'info') return <InfoView torrent={torrent} details={details} />;
    if (tab === 'peers') return details.peers.length ? <DataTable label="Peerek" columns={PEER_COLUMNS} looks={PEER_LOOKS} rows={details.peers} rowId={peer => peer.address} minWidth={820} /> : <Message title="Nincs kapcsolódó peer" />;
    if (tab === 'trackers') return details.trackers.length ? <DataTable label="Trackerek" columns={TRACKER_COLUMNS} looks={TRACKER_LOOKS} rows={details.trackers} rowId={tracker => tracker.maskedUrl} minWidth={820} /> : <Message title="Ennek a torrentnek nincs trackere" />;
    if (!details.files.length) return <Message title="A fájllista még nem érkezett meg" />;
    return <FileTree key={torrent.id} withProgress files={details.files} onPriorityChange={setFilePriorities} />;
  };
  return (
    <section aria-label="Részletek" className="details" style={{ height }}>
      <button type="button" className="details-resize" aria-label="A részletek magassága, állítás a fel és le nyíllal" onKeyDown={resizeByKey} onPointerDown={resizeByPointer} />
      <div className="details-header">
        <div role="tablist" aria-label="Részletek" onKeyDown={selectTabByKey}>{TABS.map(item => <button key={item.id} id={`tab-${item.id}`} type="button" role="tab" className="nav-item" aria-selected={item.id === tab} aria-controls="details-content" tabIndex={item.id === tab ? 0 : -1} onClick={() => onTabChange(item.id)}>{item.label}</button>)}</div>
        <span className="grow ellipsis muted" style={{ padding: '0 10px', textAlign: 'right' }} title={torrent?.name}>{torrent ? torrent.name : tab === 'chart' ? 'Az összes forgalom' : ''}</span>
        <button type="button" className="button ghost icon-only small" aria-label="Részletek elrejtése" title="Részletek elrejtése" onClick={onClose}><Icon name="close" size={16} /></button>
      </div>
      <div id="details-content" role="tabpanel" aria-labelledby={`tab-${tab}`} className="details-body">{content()}</div>
    </section>
  );
}
