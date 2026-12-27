import { useState } from 'react';
import { Checkbox, Segmented } from '@/components/controls';
import { Icon } from '@/components/icon';
import type { IconName } from '@/components/icon_paths';
import { Menu, MenuItem, type MenuPosition } from '@/components/menu';
import { COMMAND_LABELS, type TorrentCommands } from '@/logic/torrent_commands';
import { PRIORITY_LABELS } from '@/logic/columns';
import { formatInteger } from '@/logic/format';
import { sharedValue } from '@/logic/shared_value';
import type { QueueMove, TorrentPriority } from '@/lib/types';

const PRIORITIES = (Object.entries(PRIORITY_LABELS) as [TorrentPriority, string][]).map(([value, label]) => ({ value, label }));
const QUEUE_MOVES: { move: QueueMove; label: string; icon: IconName; shortcut?: string }[] = [
  { move: 'top', label: 'Legelőre', icon: 'toTop' },
  { move: 'up', label: 'Előrébb', icon: 'higher', shortcut: 'Ctrl+Fel' },
  { move: 'down', label: 'Hátrébb', icon: 'lower', shortcut: 'Ctrl+Le' },
  { move: 'bottom', label: 'Leghátra', icon: 'toBottom' },
];

export type TorrentMenuKind = 'actions' | 'priority' | 'queue' | 'labels';

export const selectionTitle = (targets: { name: string }[]): string => targets.length === 1 ? targets[0]!.name : `${formatInteger(targets.length)} kijelölt torrent`;

interface TorrentMenuProps {
  position: MenuPosition;
  commands: TorrentCommands;
  onClose: () => void;
}

function ActionsMenu({ commands, position, onClose, onLabels }: TorrentMenuProps & { onLabels: () => void }) {
  const run = (action: () => void) => () => { onClose(); action(); };
  const single = commands.targets.length === 1;
  return (
    <Menu label="A torrent műveletei" position={position} width={300} onClose={onClose}>
      <div className="menu-title ellipsis" title={selectionTitle(commands.targets)}>{selectionTitle(commands.targets)}</div>
      <MenuItem icon="start" label={COMMAND_LABELS.start} disabled={!commands.can('start')} onSelect={run(() => commands.start(false))} />
      <MenuItem icon="forced" label="Kényszerített indítás" disabled={!commands.can('forceStart')} onSelect={run(() => commands.start(true))} />
      <MenuItem icon="stop" label={COMMAND_LABELS.pause} disabled={!commands.can('pause')} onSelect={run(commands.pause)} />
      <div className="menu-line"><span className="grow">Prioritás</span><Segmented compact label="Prioritás" options={PRIORITIES} value={sharedValue(commands.targets, torrent => torrent.priority)} onChange={priority => run(() => commands.setPriority(priority))()} /></div>
      <div className="menu-line" style={{ gap: 2 }}>
        <span className="grow">Sorban</span>
        {QUEUE_MOVES.map(({ move, label, icon }) => <button key={move} type="button" className="button ghost icon-only small" aria-label={label} title={label} disabled={!commands.can('moveInQueue')} onClick={() => commands.moveInQueue(move)}><Icon name={icon} size={16} /></button>)}
      </div>
      <div className="menu-separator" />
      <MenuItem icon="label" label="Címke…" onSelect={onLabels} />
      <MenuItem icon="limit" label="Sebességkorlát…" onSelect={run(() => commands.open('limits'))} />
      <MenuItem icon="refresh" label="Tracker frissítése" disabled={!commands.can('reannounce')} onSelect={run(commands.reannounce)} />
      <MenuItem icon="checking" label="Újraellenőrzés" disabled={!commands.can('recheck')} onSelect={run(commands.recheck)} />
      <div className="menu-separator" />
      <MenuItem icon="folder" label="Mappa megnyitása" shortcut="Enter" disabled={!single} onSelect={run(commands.openFolder)} />
      <MenuItem icon="move" label="Áthelyezés…" disabled={!commands.can('moveData')} onSelect={run(() => commands.open('move'))} />
      <MenuItem icon="export" label="Exportálás…" onSelect={run(commands.exportTorrents)} />
      <MenuItem icon="warning" label="Hiányzó fájlok…" disabled={!commands.can('missingFiles')} onSelect={run(() => commands.open('missingFiles'))} />
      <div className="menu-separator" />
      <MenuItem icon="close" label="Eltávolítás a listából" shortcut="Del" onSelect={run(() => commands.remove(false))} />
      <MenuItem icon="trash" label="Eltávolítás adatokkal" shortcut="Shift+Del" danger onSelect={run(() => commands.remove(true))} />
    </Menu>
  );
}

function LabelsMenu({ commands, position, labels, onClose }: TorrentMenuProps & { labels: string[] }) {
  const [text, setText] = useState('');
  const total = commands.targets.length;
  const create = () => {
    const label = text.trim();
    if (!label) return;
    commands.setLabel(label, true);
    setText('');
  };
  return (
    <Menu label="Címke" position={position} width={270} onClose={onClose}>
      {labels.map(label => {
        const count = commands.targets.filter(torrent => torrent.labels.includes(label)).length;
        return (
          <div key={label} className="menu-line">
            <Checkbox checked={count === 0 ? false : count === total ? true : 'indeterminate'} label={label} onChange={() => commands.setLabel(label, count < total)} />
            <span className="grow ellipsis" title={label}>{label}</span>
            {count > 0 && count < total && <span className="muted">{formatInteger(total)} közül {formatInteger(count)}</span>}
          </div>
        );
      })}
      <form className="menu-form" onSubmit={event => { event.preventDefault(); create(); }}>
        <input type="text" className="field" aria-label="Új címke neve" placeholder="Új címke" value={text} onChange={event => setText(event.target.value)} />
        <button type="submit" className="button">Hozzáad</button>
      </form>
    </Menu>
  );
}

export function TorrentMenu({ kind, labels, onKindChange, ...menu }: TorrentMenuProps & { kind: TorrentMenuKind; labels: string[]; onKindChange: (kind: TorrentMenuKind) => void }) {
  const { commands, onClose } = menu;
  if (kind === 'actions') return <ActionsMenu {...menu} onLabels={() => onKindChange('labels')} />;
  if (kind === 'labels') return <LabelsMenu {...menu} labels={labels} />;
  if (kind === 'priority') {
    const current = sharedValue(commands.targets, torrent => torrent.priority);
    return <Menu label="Prioritás" position={menu.position} width={170} onClose={onClose}>{PRIORITIES.map(({ value, label }) => <MenuItem key={value} label={label} checked={value === current} onSelect={() => { onClose(); commands.setPriority(value); }} />)}</Menu>;
  }
  return <Menu label="Mozgatás a sorban" position={menu.position} width={230} onClose={onClose}>{QUEUE_MOVES.map(({ move, label, icon, shortcut }) => <MenuItem key={move} icon={icon} label={label} shortcut={shortcut} onSelect={() => { onClose(); commands.moveInQueue(move); }} />)}</Menu>;
}
