import type { ImportItem, ImportProblem } from '@/lib/types';

export const PROBLEM_LABELS: Record<ImportProblem, string> = {
  missingTorrent: 'Hiányzik a .torrent fájl',
  missingData: 'Nem találhatók a letöltött fájlok',
  sizeMismatch: 'Eltér a fájlok mérete',
  unreadable: 'Nem olvasható',
  alreadyAdded: 'Már a listában van',
};

export type ImportChoices = ReadonlyMap<string, boolean>;

export const isImportable = ({ problem }: ImportItem, overwriteExisting: boolean): boolean =>
  problem === null || (problem === 'alreadyAdded' && overwriteExisting);

const isPreselected = (item: ImportItem): boolean => item.problem === null && !item.writesOutsideSavePath;

export const isChosen = (item: ImportItem, choices: ImportChoices, overwriteExisting: boolean): boolean =>
  isImportable(item, overwriteExisting) && (choices.get(item.key) ?? isPreselected(item));

export function itemNotice(item: ImportItem): string | null {
  const notices = [
    item.problem && PROBLEM_LABELS[item.problem],
    item.writesOutsideSavePath && 'A mappáján kívül is ír',
    !item.problem && item.needsFullCheck && 'Teljes ellenőrzés kell',
  ].filter(Boolean);
  return notices.join(', ') || null;
}
