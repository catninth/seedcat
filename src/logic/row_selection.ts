export interface RowSelection {
  selected: ReadonlySet<string>;
  anchor: string | null;
  active: string | null;
}

export const EMPTY_SELECTION: RowSelection = { selected: new Set(), anchor: null, active: null };

export function selectRow(ids: string[], current: RowSelection, index: number, { range, toggle }: { range: boolean; toggle: boolean }): RowSelection {
  const id = ids[index];
  if (id === undefined) return current;
  const anchorIndex = current.anchor === null ? -1 : ids.indexOf(current.anchor);
  if (range && anchorIndex >= 0) {
    const span = ids.slice(Math.min(anchorIndex, index), Math.max(anchorIndex, index) + 1);
    return { ...current, active: id, selected: new Set(toggle ? [...current.selected, ...span] : span) };
  }
  if (!toggle) return { selected: new Set([id]), anchor: id, active: id };
  const selected = new Set(current.selected);
  if (!selected.delete(id)) selected.add(id);
  return { selected, anchor: id, active: id };
}

export const selectForMenu = (ids: string[], current: RowSelection, id: string): RowSelection =>
  current.selected.has(id) ? { ...current, active: id } : selectRow(ids, current, ids.indexOf(id), { range: false, toggle: false });

interface KeyPress {
  key: string;
  ctrlKey: boolean;
  shiftKey: boolean;
}

export function selectByKey(ids: string[], current: RowSelection, { key, ctrlKey, shiftKey }: KeyPress, pageRows: number): RowSelection | null {
  const activeIndex = current.active === null ? -1 : ids.indexOf(current.active);
  const page = Math.max(1, pageRows - 1);
  const targets: Record<string, number> = { ArrowDown: activeIndex + 1, ArrowUp: activeIndex - 1, PageDown: activeIndex + page, PageUp: activeIndex - page, Home: 0, End: ids.length - 1 };
  const target = targets[key];
  if (target !== undefined) {
    const index = Math.min(ids.length - 1, Math.max(0, target));
    return ctrlKey && !shiftKey ? { ...current, active: ids[index] ?? null } : selectRow(ids, current, index, { range: shiftKey, toggle: false });
  }
  if (key === ' ' && activeIndex >= 0) return selectRow(ids, current, activeIndex, { range: false, toggle: true });
  if (key === 'a' && ctrlKey) return { ...current, selected: new Set(ids) };
  return key === 'Escape' ? { ...current, selected: new Set() } : null;
}
