import { useEffect, useState } from 'react';
import { isChosen, type ImportChoices } from '@/logic/import_selection';
import { errorMessage } from '@/logic/notify_error';
import { useSubmit } from '@/logic/use_submit';
import { api } from '@/lib/api';
import type { ImportPreview, ImportResult, ImportSource, PathReplacement } from '@/lib/types';

const RELOCATE_DELAY = 400;

export interface ImportOutcome {
  imported: number;
  complete: boolean;
  settingsImported: boolean;
}

export const importOutcome = ({ imported, skipped, failed }: ImportResult, settingsImported: boolean): ImportOutcome =>
  ({ imported, complete: skipped === 0 && failed.length === 0, settingsImported });

export const filledReplacements = (replacements: PathReplacement[]): PathReplacement[] =>
  replacements.map(({ from, to }) => ({ from: from.trim(), to: to.trim() })).filter(({ from, to }) => from && to);

export function useImportSource() {
  const [kind, setKind] = useState<ImportSource['kind']>('utorrent');
  const [folder, setFolder] = useState('');
  const [backup, setBackup] = useState('');
  const [loaded, setLoaded] = useState<{ source: ImportSource; preview: ImportPreview } | null>(null);
  const { busy, error, submit } = useSubmit();
  const source: ImportSource = kind === 'utorrent' ? { kind, folder: folder.trim() || null } : { kind, path: backup.trim() };
  return {
    kind, folder, backup, loaded, busy, error,
    canSubmit: !busy && (kind === 'utorrent' || backup.trim() !== ''),
    setKind, setFolder, setBackup,
    submit: () => submit(async () => setLoaded({ source, preview: await api.previewImport(source) })),
    back: () => setLoaded(null),
  };
}

export function useImportPreview(source: ImportSource, initial: ImportPreview, onImported: (outcome: ImportOutcome) => void) {
  const [preview, setPreview] = useState(initial);
  const [overwriteExisting, setOverwriteExisting] = useState(false);
  const [importSettings, setImportSettings] = useState(false);
  const [replacements, setReplacements] = useState<PathReplacement[]>([]);
  const [choices, setChoices] = useState<ImportChoices>(new Map());
  const [result, setResult] = useState<ImportResult | null>(null);
  const [relocateError, setRelocateError] = useState<string | null>(null);
  const [appliedReplacements, setAppliedReplacements] = useState('[]');
  const { busy, error, submit } = useSubmit();
  const { token } = preview;
  const activeReplacements = JSON.stringify(filledReplacements(replacements));
  const outdated = activeReplacements !== appliedReplacements;
  const chosen = preview.items.filter(item => isChosen(item, choices, overwriteExisting));

  useEffect(() => {
    if (!outdated) return;
    let current = true;
    const timer = setTimeout(() => {
      api.relocateImport(token, JSON.parse(activeReplacements) as PathReplacement[]).then(
        next => {
          if (!current) return;
          setAppliedReplacements(activeReplacements);
          setPreview(next);
          setRelocateError(null);
        },
        (reason: unknown) => { if (current) setRelocateError(errorMessage(reason)); },
      );
    }, RELOCATE_DELAY);
    return () => { current = false; clearTimeout(timer); };
  }, [activeReplacements, outdated, token]);

  return {
    preview, overwriteExisting, importSettings, replacements, choices, chosen, result, busy,
    error: error ?? relocateError,
    relocating: outdated && relocateError === null,
    problemCount: preview.items.filter(item => item.problem !== null).length,
    outsideCount: preview.items.filter(item => item.writesOutsideSavePath).length,
    canSubmit: !busy && !outdated && chosen.length > 0,
    setOverwriteExisting, setImportSettings, setReplacements,
    choose: (key: string, value: boolean) => setChoices(current => new Map(current).set(key, value)),
    chooseAll: (value: boolean) => setChoices(new Map(preview.items.map(item => [item.key, value]))),
    refresh: () => submit(async () => {
      const next = await api.previewImport(source);
      const pathReplacements = filledReplacements(replacements);
      const relocated = pathReplacements.length ? await api.relocateImport(next.token, pathReplacements) : next;
      setAppliedReplacements(JSON.stringify(pathReplacements));
      setRelocateError(null);
      setPreview(relocated);
    }),
    submit: () => submit(async () => {
      const next = await api.runImport({ token, keys: chosen.map(item => item.key), pathReplacements: filledReplacements(replacements), overwriteExisting, importSettings });
      setResult(next);
      onImported(importOutcome(next, importSettings));
    }),
  };
}
