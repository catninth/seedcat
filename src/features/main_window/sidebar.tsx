import { useMemo } from 'react';
import { PeekingCat } from '@/components/cat';
import { Icon } from '@/components/icon';
import type { IconName } from '@/components/icon_paths';
import { countFilters, type LabelFilter, type StatusFilter } from '@/logic/filters';
import { formatInteger, formatRate } from '@/logic/format';
import { chartMaximum, chartPath } from '@/logic/rate_chart';
import { SESSION_SERIES, totalRates, type TorrentStore } from '@/logic/use_torrents';
import type { Settings } from '@/lib/types';

const STATUS_FILTERS: { value: StatusFilter; label: string; icon: IconName }[] = [
  { value: 'all', label: 'Összes', icon: 'list' },
  { value: 'downloading', label: 'Letöltés', icon: 'download' },
  { value: 'seeding', label: 'Seedelés', icon: 'upload' },
  { value: 'paused', label: 'Leállítva', icon: 'stop' },
  { value: 'error', label: 'Hiba', icon: 'warning' },
];

export interface ProgramActions {
  add: () => void;
  importTorrents: () => void;
  exportAll: () => void;
  openSetup: () => void;
  openSettings: () => void;
  toggleTheme: () => void;
}

function Traffic({ store, settings }: { store: TorrentStore; settings: Settings }) {
  const { stats, torrents, history } = store;
  const rates = stats ? { down: stats.downloadRate, up: stats.uploadRate } : totalRates(torrents);
  const samples = history.read(SESSION_SERIES);
  const maximum = chartMaximum(samples);
  const now = Date.now();
  return (
    <section aria-label="Összes forgalom" className="traffic">
      <PeekingCat awake={rates.down + rates.up > 0} />
      <div className="stack numeric" style={{ gap: 3 }}>
        <div className="rate primary color-down"><Icon name="download" size={15} /><span className="visually-hidden">Letöltés</span><strong>{formatRate(rates.down)}</strong></div>
        {settings.downloadLimit !== null && <small>korlát: {formatRate(settings.downloadLimit)}</small>}
        <div className="rate color-up"><Icon name="upload" size={15} /><span className="visually-hidden">Feltöltés</span><strong>{formatRate(rates.up)}</strong></div>
        {settings.uploadLimit !== null && <small>korlát: {formatRate(settings.uploadLimit)}</small>}
      </div>
      <svg className="sparkline" viewBox="0 0 180 38" preserveAspectRatio="none" role="img" aria-label="Az összes forgalom az utolsó 5 percben">
        {(['down', 'up'] as const).map(rate => <path key={rate} d={chartPath(samples, rate, now, maximum, 180, 38)} fill="none" stroke={`var(--${rate})`} strokeWidth="2" vectorEffect="non-scaling-stroke" />)}
      </svg>
      <div className="caption">utolsó 5 perc</div>
    </section>
  );
}

interface SidebarProps {
  store: TorrentStore;
  settings: Settings;
  theme: 'light' | 'dark';
  open: boolean;
  status: StatusFilter;
  label: LabelFilter;
  program: ProgramActions;
  onStatusChange: (status: StatusFilter) => void;
  onLabelChange: (label: LabelFilter) => void;
}

export function Sidebar({ store, settings, theme, open, status, label, program, onStatusChange, onLabelChange }: SidebarProps) {
  const counts = useMemo(() => countFilters(store.torrents), [store.torrents]);
  const themeLabel = theme === 'dark' ? 'Váltás világos témára' : 'Váltás sötét témára';
  const labels: { key: string; name: string; count: number; filter: LabelFilter; chosen: boolean }[] = [
    { key: 'all', name: 'Minden címke', count: store.torrents.length, filter: { kind: 'all' }, chosen: label.kind === 'all' },
    ...counts.labels.map(([name, count]) => ({ key: `label:${name}`, name, count, filter: { kind: 'label' as const, label: name }, chosen: label.kind === 'label' && label.label === name })),
    { key: 'none', name: 'Címke nélkül', count: counts.unlabelled, filter: { kind: 'none' }, chosen: label.kind === 'none' },
  ];
  const tools: [IconName, string, () => void][] = [
    ['import', 'Importálás', program.importTorrents],
    ['export', 'Összes exportálása', program.exportAll],
    ['wizard', 'Beállítási varázsló', program.openSetup],
    ['settings', 'Beállítások', program.openSettings],
  ];
  return (
    <nav aria-label="Szűrők és eszközök" className={open ? 'sidebar open' : 'sidebar'}>
      <div className="brand">
        <span>SeedCat</span>
        <button type="button" className="button ghost icon-only" aria-label={themeLabel} title={themeLabel} onClick={program.toggleTheme}><Icon name={theme === 'dark' ? 'sun' : 'moon'} /></button>
      </div>
      <button type="button" className="button primary tall add-button" title="Ctrl+O" onClick={program.add}><Icon name="add" size={20} />Hozzáadás</button>
      <div role="group" aria-label="Állapot" className="nav-group">
        {STATUS_FILTERS.map(filter => <button key={filter.value} type="button" className="nav-item" aria-pressed={status === filter.value} onClick={() => onStatusChange(filter.value)}><Icon name={filter.icon} size={17} /><span className="grow">{filter.label}</span><span className="muted numeric">{formatInteger(counts.statuses[filter.value])}</span></button>)}
      </div>
      <div role="group" aria-label="Címkék" className="nav-group">
        <div className="nav-title">Címkék</div>
        {labels.map(item => <button key={item.key} type="button" className="nav-item label-item" aria-pressed={item.chosen} onClick={() => onLabelChange(item.filter)}><span className="grow ellipsis" title={item.name}>{item.name}</span><span className="muted numeric">{formatInteger(item.count)}</span></button>)}
      </div>
      <div className="grow" />
      <Traffic store={store} settings={settings} />
      <div className="nav-group">
        {tools.map(([icon, name, run]) => <button key={icon} type="button" className="nav-item" onClick={run}><Icon name={icon} size={17} />{name}</button>)}
      </div>
    </nav>
  );
}
