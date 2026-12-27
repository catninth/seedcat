import { useMemo, type ReactNode } from 'react';
import { Checkbox, PathField, SwitchRow } from '@/components/controls';
import { DataTable, type ColumnLook } from '@/components/data_table';
import { DialogFooter } from '@/components/dialog';
import { Icon } from '@/components/icon';
import type { TextColumn } from '@/logic/columns';
import { formatBytes, formatInteger } from '@/logic/format';
import { isImportable, itemNotice, PROBLEM_LABELS } from '@/logic/import_selection';
import { useImportPreview, useImportSource, type ImportOutcome } from '@/logic/use_import';
import type { ImportItem, ImportPreview, ImportSource } from '@/lib/types';

const COLUMNS: TextColumn<ImportItem>[] = [
  { id: 'name', header: 'Név', text: item => item.name, sortValue: item => item.name },
  { id: 'size', header: 'Méret', text: item => formatBytes(item.totalBytes), sortValue: item => item.totalBytes },
  { id: 'folder', header: 'Mappa', text: item => item.savePath, sortValue: item => item.savePath },
  { id: 'notice', header: 'Megjegyzés', text: item => itemNotice(item) ?? 'Rendben', sortValue: item => itemNotice(item) ?? '' },
];
const LOOKS: Record<string, ColumnLook<ImportItem>> = {
  name: { width: 34, cell: item => <strong>{item.name}</strong> },
  size: { width: 11, end: true },
  folder: { width: 28 },
  notice: { width: 27, cell: item => <span className={item.problem && item.problem !== 'alreadyAdded' || item.writesOutsideSavePath ? 'color-error' : 'muted'}>{COLUMNS[3]!.text(item)}</span> },
};

interface PanelButtons {
  source?: ReactNode;
  preview?: ReactNode;
  result?: ReactNode;
}

interface ImportPanelProps {
  buttons: PanelButtons;
  onImported: (outcome: ImportOutcome) => void;
}

function PreviewStep({ source, initial, buttons, onBack, onImported }: ImportPanelProps & { source: ImportSource; initial: ImportPreview; onBack: () => void }) {
  const form = useImportPreview(source, initial, onImported);
  const { preview, choices, chosen, overwriteExisting, replacements, result } = form;
  const chosenKeys = useMemo(() => new Set(chosen.map(item => item.key)), [chosen, choices]);
  const editReplacement = (index: number, patch: { from?: string; to?: string }) => form.setReplacements(replacements.map((item, position) => position === index ? { ...item, ...patch } : item));

  if (result) {
    return (
      <>
        <div className="dialog-body settings-group">
          <p role="status" className="dialog-lead"><strong>{formatInteger(result.imported)} torrent átjött.</strong>{result.imported > 0 && ' Leállítva várnak, amíg el nem indítod őket.'}</p>
          {result.skipped > 0 && <p>{formatInteger(result.skipped)} torrent már a listában volt.</p>}
          {result.failed.length > 0 && <div><strong>Kimaradt:</strong><ul className="boxed boxed-list" style={{ marginTop: 8 }}>{result.failed.map((item, index) => <li key={index}><span className="icon-box color-error"><Icon name="warning" /></span><div className="grow"><strong>{item.name}</strong><div className="muted">{PROBLEM_LABELS[item.problem]}</div></div></li>)}</ul></div>}
        </div>
        <DialogFooter>{buttons.result}</DialogFooter>
      </>
    );
  }
  return (
    <>
      <div className="dialog-body stack" style={{ gap: 14 }}>
        {preview.utorrentRunning && <div role="status" className="callout" style={{ alignItems: 'center' }}><span className="icon-box"><Icon name="warning" size={20} /></span><span className="grow"><strong>A uTorrent még fut.</strong> Zárd be, hogy a legfrissebb állapot kerüljön át.</span><button type="button" className="button small" disabled={form.busy} onClick={form.refresh}><Icon name="refresh" size={16} />Újraolvasás</button></div>}
        <div className="row">
          <strong className="grow">{formatInteger(chosen.length)} / {formatInteger(preview.items.length)} torrent kiválasztva</strong>
          <button type="button" className="button ghost tiny" onClick={() => form.chooseAll(true)}>Mind</button>
          <button type="button" className="button ghost tiny" onClick={() => form.chooseAll(false)}>Egyik sem</button>
        </div>
        <div style={{ position: 'relative', flex: '1 0 200px' }}>
          <DataTable label="Importálható torrentek" className="table-frame full-frame" columns={COLUMNS} looks={LOOKS} rows={preview.items} rowId={item => item.key} minWidth={720} leading={item => <Checkbox checked={chosenKeys.has(item.key)} label={item.name} disabled={!isImportable(item, overwriteExisting)} onChange={() => form.choose(item.key, !chosenKeys.has(item.key))} />} />
        </div>
        {form.outsideCount > 0 && <p><strong>{formatInteger(form.outsideCount)} torrent a saját mappáján kívülre is ír.</strong> Csak akkor válaszd ki, ha megbízol a forrásában.</p>}
        <div>
          <div style={{ marginBottom: 8 }}><strong>Mappacsere</strong> <span className="muted">ha a fájlok azóta máshová kerültek</span></div>
          <div className="stack" style={{ gap: 8 }}>
            {replacements.map((item, index) => (
              <div key={index} className="row">
                <input type="text" className="field" aria-label="Régi útvonal" placeholder="Régi útvonal" value={item.from} onChange={event => editReplacement(index, { from: event.target.value })} />
                <span aria-hidden="true">→</span>
                <input type="text" className="field" aria-label="Új útvonal" placeholder="Új útvonal" value={item.to} onChange={event => editReplacement(index, { to: event.target.value })} />
                <button type="button" className="button ghost icon-only" aria-label="Csere törlése" onClick={() => form.setReplacements(replacements.filter((_, position) => position !== index))}><Icon name="close" size={16} /></button>
              </div>
            ))}
            <button type="button" className="button ghost tiny" style={{ alignSelf: 'flex-start' }} onClick={() => form.setReplacements([...replacements, { from: '', to: '' }])}><Icon name="add" size={16} />{replacements.length ? 'Újabb csere' : 'Csere megadása'}</button>
          </div>
        </div>
        <SwitchRow label="A listában lévők felülírása" checked={overwriteExisting} onChange={form.setOverwriteExisting} />
        {preview.containsSettings && <SwitchRow label="A mentésben lévő beállítások átvétele" checked={form.importSettings} onChange={form.setImportSettings} />}
      </div>
      <DialogFooter error={form.error}>
        <button type="button" className="button ghost at-start" onClick={onBack}>Vissza</button>
        {buttons.preview}
        <button type="button" className="button primary" disabled={!form.canSubmit} onClick={form.submit}>{form.relocating ? 'Ellenőrzés…' : `${formatInteger(chosen.length)} torrent importálása`}</button>
      </DialogFooter>
    </>
  );
}

export function ImportPanel({ buttons, onImported }: ImportPanelProps) {
  const form = useImportSource();
  if (form.loaded) return <PreviewStep source={form.loaded.source} initial={form.loaded.preview} buttons={buttons} onBack={form.back} onImported={onImported} />;
  const utorrent = form.kind === 'utorrent';
  return (
    <>
      <div className="dialog-body settings-group">
        <div role="group" aria-label="Honnan?" className="two-columns">
          <button type="button" className="choice card" aria-pressed={utorrent} onClick={() => form.setKind('utorrent')}><Icon name="import" size={24} /><strong>uTorrent</strong><span>A listád és a letöltött fájljaid helye átjön.</span></button>
          <button type="button" className="choice card" aria-pressed={!utorrent} onClick={() => form.setKind('backup')}><Icon name="file" size={24} /><strong>SeedCat biztonsági mentés</strong><span>Egy korábban exportált mentés.</span></button>
        </div>
        {utorrent
          ? <PathField key="utorrent" kind="folder" label="Adatmappa (elhagyható)" placeholder="Üresen a uTorrent szokásos mappája" value={form.folder} onChange={form.setFolder} />
          : <PathField key="backup" kind="openBackup" label="A mentés helye" value={form.backup} onChange={form.setBackup} />}
      </div>
      <DialogFooter error={form.error}>
        {buttons.source}
        <button type="button" className="button primary" disabled={!form.canSubmit} onClick={form.submit}>{form.busy ? 'Beolvasás…' : 'Lista beolvasása'}</button>
      </DialogFooter>
    </>
  );
}
