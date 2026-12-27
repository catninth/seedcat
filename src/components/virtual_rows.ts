import { useCallback, useLayoutEffect, useState, type RefObject } from 'react';

const OVERSCAN = 6;

interface VirtualRows {
  first: number;
  last: number;
  before: number;
  after: number;
  pageRows: number;
  reveal: (index: number) => void;
}

export function useVirtualRows(scrollRef: RefObject<HTMLElement | null>, count: number, rowHeight: number, headerHeight: number): VirtualRows {
  const [view, setView] = useState({ first: 0, rows: 30 });
  useLayoutEffect(() => {
    const element = scrollRef.current;
    if (!element) return;
    const measure = () => {
      const first = Math.floor(element.scrollTop / rowHeight);
      const rows = Math.ceil(element.clientHeight / rowHeight) + 1;
      setView(current => current.first === first && current.rows === rows ? current : { first, rows });
    };
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(element);
    element.addEventListener('scroll', measure, { passive: true });
    return () => { observer.disconnect(); element.removeEventListener('scroll', measure); };
  }, [scrollRef, rowHeight, count]);

  const reveal = useCallback((index: number) => {
    const element = scrollRef.current;
    if (!element || index < 0) return;
    const top = index * rowHeight;
    const visible = element.clientHeight - headerHeight;
    if (top < element.scrollTop) element.scrollTop = top;
    else if (top + rowHeight > element.scrollTop + visible) element.scrollTop = top + rowHeight - visible;
  }, [scrollRef, rowHeight, headerHeight]);

  const first = Math.max(0, Math.min(view.first, count - view.rows) - OVERSCAN);
  const last = Math.min(count, Math.max(0, Math.min(view.first, count)) + view.rows + OVERSCAN);
  return { first, last, before: first * rowHeight, after: (count - last) * rowHeight, pageRows: Math.max(1, view.rows - 2), reveal };
}
