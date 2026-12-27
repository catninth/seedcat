import type { ReactNode, RefObject } from 'react';
import { Icon } from '@/components/icon';
import type { IconName } from '@/components/icon_paths';
import { below, type MenuPosition } from '@/components/menu';
import type { TorrentMenuKind } from '@/features/main_window/torrent_menus';
import { COMMAND_LABELS, type TorrentCommands } from '@/logic/torrent_commands';

interface ToolProps {
  icon: IconName;
  label: string;
  title?: string;
  disabled: boolean;
  onPress: (position: MenuPosition) => void;
  children?: ReactNode;
}

function Tool({ icon, label, title = label, disabled, onPress, children }: ToolProps) {
  return <button type="button" className={children ? 'button ghost' : 'button ghost icon-only'} title={title} aria-label={label} disabled={disabled} onClick={event => onPress(below(event.currentTarget))}><Icon name={icon} />{children && <span className="button-text">{children}</span>}</button>;
}

interface ToolbarProps {
  commands: TorrentCommands;
  search: string;
  searchRef: RefObject<HTMLInputElement | null>;
  onSearchChange: (search: string) => void;
  onMenu: (kind: TorrentMenuKind, position: MenuPosition) => void;
  onSidebarToggle: () => void;
}

export function Toolbar({ commands, search, searchRef, onSearchChange, onMenu, onSidebarToggle }: ToolbarProps) {
  const none = commands.targets.length === 0;
  return (
    <div className="topbar">
      <button type="button" className="button ghost icon-only sidebar-toggle" aria-label="Szűrők és eszközök" onClick={onSidebarToggle}><Icon name="menu" /></button>
      <div role="toolbar" aria-label="A kijelölt torrentek műveletei" className="toolbar">
        <Tool icon="start" label={COMMAND_LABELS.start} disabled={!commands.can('start')} onPress={() => commands.start(false)}>{COMMAND_LABELS.start}</Tool>
        <Tool icon="stop" label={COMMAND_LABELS.pause} disabled={!commands.can('pause')} onPress={commands.pause}>{COMMAND_LABELS.pause}</Tool>
        <Tool icon="priority" label="Prioritás" disabled={none} onPress={position => onMenu('priority', position)}>Prioritás</Tool>
        <Tool icon="label" label="Címke" disabled={none} onPress={position => onMenu('labels', position)}>Címke</Tool>
        <Tool icon="reorder" label="Mozgatás a sorban" disabled={!commands.can('moveInQueue')} onPress={position => onMenu('queue', position)}>Sorrend</Tool>
        <Tool icon="limit" label="Sebességkorlát" disabled={none} onPress={() => commands.open('limits')}>Korlát</Tool>
        <Tool icon="trash" label="Eltávolítás a listából" title="Eltávolítás a listából (Del)" disabled={none} onPress={() => commands.remove(false)}>Eltávolítás</Tool>
        <Tool icon="more" label="További műveletek" title="További műveletek (Shift+F10)" disabled={none} onPress={position => onMenu('actions', position)} />
      </div>
      <div className="search">
        <div>
          <span className="icon-box"><Icon name="search" /></span>
          <input ref={searchRef} type="text" className="field" aria-label="Keresés név szerint" autoComplete="off" spellCheck={false} placeholder="Keresés (Ctrl+F)" value={search} onChange={event => onSearchChange(event.target.value)} />
          {search && <button type="button" className="button ghost icon-only" aria-label="Keresés törlése" onClick={() => { onSearchChange(''); searchRef.current?.focus(); }}><Icon name="close" size={16} /></button>}
        </div>
      </div>
    </div>
  );
}
