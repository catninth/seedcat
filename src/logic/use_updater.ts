import { useEffect, useState } from 'react';
import { runAction } from '@/logic/notify_error';
import { api } from '@/lib/api';
import type { UpdatePhase, UpdateState } from '@/lib/types';

const BUSY: ReadonlySet<UpdatePhase> = new Set(['checking', 'downloading', 'installing']);

export const isUpdating = (state: UpdateState): boolean => BUSY.has(state.phase);

export function updateText({ phase, version, progress, error }: UpdateState): string {
  if (phase === 'checking') return 'Frissítés keresése…';
  if (phase === 'downloading') return progress === null ? `A ${version} verzió letöltése…` : `A ${version} verzió letöltése: ${progress}%`;
  if (phase === 'installing') return 'Telepítés, a program újraindul…';
  if (phase === 'error') return error ?? 'A frissítés nem sikerült.';
  if (version) return `Elérhető a ${version} verzió.`;
  return phase === 'latest' ? 'Ez a legfrissebb verzió.' : '';
}

export function useUpdater() {
  const [state, setState] = useState<UpdateState | null>(null);
  useEffect(() => {
    let active = true;
    let unsubscribe: (() => void) | undefined;
    const connect = async () => {
      const stop = await api.onUpdateState(next => { if (active) setState(next); });
      if (!active) {
        stop();
        return;
      }
      unsubscribe = stop;
      const snapshot = await api.updateState();
      if (active) setState(current => current ?? snapshot);
    };
    runAction(connect());
    return () => { active = false; unsubscribe?.(); };
  }, []);
  return { state, check: () => runAction(api.checkUpdate()), install: () => runAction(api.installUpdate()) };
}

export type UpdaterControl = ReturnType<typeof useUpdater>;
