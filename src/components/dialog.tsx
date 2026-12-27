import { useEffect, useRef, useState, type CSSProperties, type KeyboardEvent, type ReactNode } from 'react';
import { Icon } from '@/components/icon';

const focusReturnTarget = (opener: Element | null): HTMLElement | null => {
  const usable = opener instanceof HTMLElement && opener.isConnected && opener !== document.body && !opener.closest('.menu') && !(opener as HTMLButtonElement).disabled;
  return usable ? opener : document.querySelector<HTMLElement>('[role=grid]');
};

interface DialogProps {
  label: string;
  width: number;
  height?: number;
  step?: string;
  className?: string;
  onClose?: () => void;
  children: ReactNode;
}

export function Dialog({ label, width, height, step, className = '', onClose, children }: DialogProps) {
  const panelRef = useRef<HTMLDivElement>(null);
  const [opener] = useState(() => document.activeElement);
  useEffect(() => {
    const panel = panelRef.current;
    (panel?.querySelector<HTMLElement>('[data-autofocus]') ?? panel)?.focus();
  }, [step]);
  useEffect(() => () => focusReturnTarget(opener)?.focus({ preventScroll: true }), [opener]);
  const handleKeyDown = (event: KeyboardEvent) => {
    if (event.key !== 'Escape' || !onClose) return;
    event.stopPropagation();
    onClose();
  };
  const size = { '--dialog-width': `${width}px`, '--dialog-height': height && `${height}px` } as CSSProperties;
  return (
    <div className="scrim" onKeyDown={handleKeyDown}>
      <div ref={panelRef} role="dialog" aria-modal="true" aria-label={label} tabIndex={-1} className={`dialog ${className}`} style={size}>{children}</div>
    </div>
  );
}

export function DialogHeader({ title, onClose }: { title: string; onClose: () => void }) {
  return (
    <header className="dialog-header">
      <h1>{title}</h1>
      <button type="button" className="button ghost icon-only" aria-label="Bezárás" onClick={onClose}><Icon name="close" /></button>
    </header>
  );
}

export function DialogFooter({ error, children }: { error?: string | null; children: ReactNode }) {
  return <footer className="dialog-footer">{error && <p role="alert" className="field-error">{error}</p>}{children}</footer>;
}
