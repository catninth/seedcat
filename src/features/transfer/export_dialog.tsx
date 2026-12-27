import { useEffect } from 'react';
import { PathField, Segmented, SwitchRow } from '@/components/controls';
import { Dialog, DialogFooter, DialogHeader } from '@/components/dialog';
import { Icon } from '@/components/icon';
import { formatInteger } from '@/logic/format';
import { useExportForm } from '@/logic/use_export_form';
import type { TorrentId } from '@/lib/types';

export function ExportDialog({ ids, onClose, notify }: { ids: TorrentId[] | null; onClose: () => void; notify: (text: string) => void }) {
  const form = useExportForm(ids);
  const { result, path } = form;
  const complete = result !== null && result.skipped.length === 0;
  useEffect(() => {
    if (!complete) return;
    notify(`Exportálva ide: ${path}`);
    onClose();
  }, [complete]);
  const backup = form.kind === 'backup';
  return (
    <Dialog label="Exportálás" width={620} step={result ? 'result' : 'form'} onClose={onClose}>
      <DialogHeader title="Exportálás" onClose={onClose} />
      {result ? (
        <>
          <div role="alert" className="dialog-body stack" style={{ gap: 12 }}>
            <p className="dialog-lead"><strong>{formatInteger(result.exported)} torrent exportálva, {formatInteger(result.skipped.length)} kimaradt.</strong> {backup ? 'A mentés a csak v2-es torrenteket nem támogatja:' : 'A fájllistájuk még nem érkezett meg:'}</p>
            <ul className="boxed boxed-list">{result.skipped.map((name, index) => <li key={index}>{name}</li>)}</ul>
          </div>
          <DialogFooter><button type="button" className="button primary" onClick={onClose}>Bezárás</button></DialogFooter>
        </>
      ) : (
        <>
          <div className="dialog-body settings-group">
            <div><div className="field-label">Melyik torrentek?</div><Segmented label="Melyik torrentek?" options={[{ value: 'all', label: 'Az összes' }, { value: 'selected', label: ids ? `${formatInteger(ids.length)} kijelölt` : 'Nincs kijelölés', disabled: !ids }]} value={form.scope} onChange={form.setScope} /></div>
            <div role="group" aria-label="Mi készüljön?" className="two-columns">
              <button type="button" className="choice card" aria-pressed={backup} onClick={() => form.setKind('backup')}><Icon name="export" size={22} /><strong>Biztonsági mentés</strong><span>Egyetlen fájl, amelyből minden visszaállítható.</span></button>
              <button type="button" className="choice card" aria-pressed={!backup} onClick={() => form.setKind('torrentFiles')}><Icon name="file" size={22} /><strong>.torrent fájlok</strong><span>Külön fájlok egy mappában, más programhoz is.</span></button>
            </div>
            {backup && <SwitchRow label="A beállítások is kerüljenek bele" checked={form.includeSettings} onChange={form.setIncludeSettings} />}
            {backup
              ? <PathField key="backup" kind="saveBackup" label="Mentés helye" value={form.backupPath} onChange={form.setBackupPath} />
              : <PathField key="folder" kind="folder" label="Mentés helye" value={form.folder} onChange={form.setFolder} />}
            <div className="callout"><span className="icon-box"><Icon name="lock" size={20} /></span><p><strong>Ne add tovább másnak.</strong> A privát torrentek fájljai a személyes azonosítódat is tartalmazzák.</p></div>
          </div>
          <DialogFooter error={form.error}>
            <button type="button" className="button" onClick={onClose}>Mégse</button>
            <button type="button" className="button primary" disabled={!form.canSubmit} onClick={form.submit}>Exportálás</button>
          </DialogFooter>
        </>
      )}
    </Dialog>
  );
}
