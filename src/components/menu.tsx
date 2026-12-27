import { useEffect, useLayoutEffect, useRef, useState, type KeyboardEvent, type ReactNode } from 'react';
import { Icon } from '@/components/icon';
import type { IconName } from '@/components/icon_paths';

const EDGE = 8;

export interface MenuPosition {
  x: number;
  y: number;
}

export const below = (element: Element): MenuPosition => {
  const box = element.getBoundingClientRect();
  return { x: box.left, y: box.bottom + 4 };
};

interface MenuProps {
  label: string;
  position: MenuPosition;
  width: number;
  onClose: () => void;
  children: ReactNode;
}

export function Menu({ label, position, width, onClose, children }: MenuProps) {
  const menuRef = useRef<HTMLDivElement>(null);
  const [opener] = useState(() => document.activeElement);
  const [place, setPlace] = useState(position);

  useLayoutEffect(() => {
    const height = menuRef.current?.offsetHeight ?? 0;
    setPlace({ x: Math.max(EDGE, Math.min(position.x, window.innerWidth - width - EDGE)), y: Math.max(EDGE, Math.min(position.y, window.innerHeight - height - EDGE)) });
  }, [position, width]);
  useEffect(() => {
    menuRef.current?.querySelector<HTMLElement>('button:not(:disabled)')?.focus();
    return () => { if (opener instanceof HTMLElement && opener.isConnected) opener.focus({ preventScroll: true }); };
  }, [opener]);

  const handleKeyDown = (event: KeyboardEvent) => {
    const typing = event.target instanceof HTMLInputElement;
    if (event.key === 'Escape' || event.key === 'Tab' && !typing) {
      event.preventDefault();
      onClose();
      return;
    }
    const step = { ArrowDown: 1, ArrowRight: typing ? 0 : 1, ArrowUp: -1, ArrowLeft: typing ? 0 : -1 }[event.key];
    if (!step) return;
    event.preventDefault();
    const items = [...menuRef.current!.querySelectorAll<HTMLElement>('button:not(:disabled), input')];
    const next = items.indexOf(document.activeElement as HTMLElement) + step;
    items[(next + items.length) % items.length]?.focus();
  };
  return (
    <div className="menu-layer" onMouseDown={event => { if (event.target === event.currentTarget) onClose(); }}>
      <div ref={menuRef} role="group" aria-label={label} className="menu" style={{ left: place.x, top: place.y, width }} onKeyDown={handleKeyDown}>{children}</div>
    </div>
  );
}

interface MenuItemProps {
  icon?: IconName;
  label: string;
  shortcut?: string;
  checked?: boolean;
  disabled?: boolean;
  danger?: boolean;
  onSelect: () => void;
}

export function MenuItem({ icon, label, shortcut, checked, disabled, danger, onSelect }: MenuItemProps) {
  return (
    <button type="button" className={danger ? 'menu-item color-error' : 'menu-item'} aria-pressed={checked} disabled={disabled} onClick={onSelect}>
      {icon && <Icon name={icon} size={16} />}
      <span className="grow">{label}</span>
      {shortcut && <span className="shortcut">{shortcut}</span>}
      {checked && <Icon name="check" size={16} />}
    </button>
  );
}
