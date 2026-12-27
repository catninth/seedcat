import { useLayoutEffect, useSyncExternalStore } from 'react';
import type { Theme } from '@/lib/types';

export const PALETTES = [
  { id: 'default', name: 'Borostyán', color: '#ffc02e' },
  { id: 'mint', name: 'Macskamenta', color: '#5fd6b4' },
  { id: 'lavender', name: 'Levendula', color: '#b9a5ff' },
  { id: 'sky', name: 'Égkék', color: '#8cc4ff' },
] as const;

export const findPalette = (id: string) => PALETTES.find(palette => palette.id === id) ?? PALETTES[0];

const systemDark = window.matchMedia('(prefers-color-scheme: dark)');
const watchSystem = (changed: () => void) => {
  systemDark.addEventListener('change', changed);
  return () => systemDark.removeEventListener('change', changed);
};

export function useAppliedTheme(theme: Theme, palette: string): 'light' | 'dark' {
  const prefersDark = useSyncExternalStore(watchSystem, () => systemDark.matches);
  const applied = theme === 'system' ? prefersDark ? 'dark' : 'light' : theme;
  useLayoutEffect(() => {
    document.documentElement.dataset.theme = applied;
    document.documentElement.dataset.palette = findPalette(palette).id;
  }, [applied, palette]);
  return applied;
}
