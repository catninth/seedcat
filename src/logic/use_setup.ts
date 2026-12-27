import { useState } from 'react';
import { runAction } from '@/logic/notify_error';
import { SETTINGS_SECTIONS } from '@/logic/settings_fields';
import type { ImportOutcome } from '@/logic/use_import';
import { useSubmit } from '@/logic/use_submit';
import { api } from '@/lib/api';
import type { Settings } from '@/lib/types';

export const SETUP_STEPS = [...SETTINGS_SECTIONS, { id: 'import', title: 'Importálás' }, { id: 'summary', title: 'Összegzés' }] as const;
const IMPORT_INDEX = SETUP_STEPS.findIndex(step => step.id === 'import');

interface SetupOptions {
  initial: Settings;
  onPreview: (patch: Partial<Settings>) => void;
  onFinish: (settings: Settings) => Promise<void>;
}

export function useSetup({ initial, onPreview, onFinish }: SetupOptions) {
  const [index, setIndex] = useState(0);
  const [furthest, setFurthest] = useState(initial.setupCompleted ? SETUP_STEPS.length - 1 : 0);
  const [settings, setSettings] = useState(initial);
  const [imported, setImported] = useState<number | null>(null);
  const { busy, error, submit } = useSubmit();
  const step = SETUP_STEPS[index]!;

  const show = (next: number) => {
    setIndex(next);
    setFurthest(current => Math.max(current, next));
  };
  const change = (patch: Partial<Settings>) => {
    setSettings(current => ({ ...current, ...patch }));
    onPreview(patch);
  };
  return {
    step, index, furthest, settings, imported, busy, error, show, change,
    skip: () => {
      if ('fields' in step) change(Object.fromEntries(step.fields.map(field => [field, initial[field]])) as Partial<Settings>);
      show(index + 1);
    },
    finish: () => submit(() => onFinish({ ...settings, setupCompleted: true })),
    handleImported: ({ imported: count, complete, settingsImported }: ImportOutcome) => {
      const advance = () => {
        setImported(count);
        if (!complete) return;
        setIndex(current => current === IMPORT_INDEX ? IMPORT_INDEX + 1 : current);
        setFurthest(IMPORT_INDEX + 1);
      };
      if (settingsImported) runAction(api.getSettings().then(change).finally(advance));
      else advance();
    },
  };
}
