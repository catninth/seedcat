import { useState, type FormEvent } from 'react';
import { CatHead } from '@/components/cat';
import { PathField, Segmented, SwitchRow, TextField } from '@/components/controls';
import { Dialog, DialogFooter, DialogHeader } from '@/components/dialog';
import { FileTree } from '@/components/file_tree';
import { Icon } from '@/components/icon';
import { PRIORITY_LABELS } from '@/logic/columns';
import { formatBytes, formatInteger } from '@/logic/format';
import { runAction } from '@/logic/notify_error';
import { INVALID_SOURCE, parseSource } from '@/logic/torrent_source';
import { useAddForm } from '@/logic/use_add_form';
import { usePreview } from '@/logic/use_preview';
import { api } from '@/lib/api';
import type { TorrentPreview, TorrentPriority, TorrentSource } from '@/lib/types';

const FORM_ID = 'add-torrent';
const PRIORITIES = (Object.entries(PRIORITY_LABELS) as [TorrentPriority, string][]).map(([value, label]) => ({ value, label }));

function SourceStep({ error, onLoad, onClose }: { error: string | null; onLoad: (source: TorrentSource) => void; onClose: () => void }) {
  const [text, setText] = useState('');
  const [invalid, setInvalid] = useState(false);
  const submit = (event: FormEvent) => {
    event.preventDefault();
    const source = parseSource(text);
    if (source) onLoad(source);
    else setInvalid(true);
  };
  const browse = () => runAction(api.pickPath('torrent').then(path => { if (path !== null) onLoad({ kind: 'file', path }); }));
  return (
    <>
      <div className="dialog-body">
        <form id={FORM_ID} className="settings-group" onSubmit={submit}>
          <div className="drop-hint"><span className="icon-box"><Icon name="file" size={38} /></span><strong>Húzd ide a .torrent fájlt</strong><button type="button" className="button" onClick={browse}><Icon name="folder" />Tallózás</button></div>
          <TextField autoFocus label="vagy illeszd be a magnet linket, illetve a fájl útvonalát" placeholder="magnet:?xt=urn:btih:…" value={text} error={invalid ? INVALID_SOURCE : error} onChange={value => { setText(value); setInvalid(false); }} />
        </form>
      </div>
      <DialogFooter>
        <button type="button" className="button" onClick={onClose}>Mégse</button>
        <button type="submit" form={FORM_ID} className="button primary">Tovább</button>
      </DialogFooter>
    </>
  );
}

function LabelsField({ known, chosen, onChange }: { known: string[]; chosen: string[]; onChange: (labels: string[]) => void }) {
  const [text, setText] = useState('');
  const create = () => {
    const label = text.trim();
    if (label && !chosen.includes(label)) onChange([...chosen, label]);
    setText('');
  };
  const labels = [...new Set([...known, ...chosen])];
  return (
    <div role="group" aria-label="Címkék">
      <div className="field-label">Címkék</div>
      <div className="row wrap" style={{ gap: 6 }}>
        {labels.map(label => <button key={label} type="button" className="choice pill" aria-pressed={chosen.includes(label)} onClick={() => onChange(chosen.includes(label) ? chosen.filter(item => item !== label) : [...chosen, label])}>{label}</button>)}
        <input type="text" className="pill-input" aria-label="Új címke, Enterrel hozzáadva" placeholder="Új címke" value={text} onChange={event => setText(event.target.value)} onBlur={create} onKeyDown={event => {
          if (event.key !== 'Enter') return;
          event.preventDefault();
          create();
        }} />
      </div>
    </div>
  );
}

function FormStep({ preview, defaultPath, knownLabels, onAdded, onClose }: { preview: TorrentPreview; defaultPath: string; knownLabels: string[]; onAdded: () => void; onClose: () => void }) {
  const form = useAddForm(preview, defaultPath);
  const submit = async (event: FormEvent) => {
    event.preventDefault();
    if (form.canSubmit && await form.submit()) onAdded();
  };
  return (
    <>
      <form id={FORM_ID} className="dialog-body" onSubmit={submit}>
        <div className="row wrap" style={{ alignItems: 'stretch', gap: '20px 28px' }}>
          <div className="stack" style={{ flex: '3 1 400px', minWidth: 0, gap: 10 }}>
            <div className="row">
              <strong className="grow">{formatInteger(form.selectedCount)} / {formatInteger(form.files.length)} fájl, {formatBytes(form.selectedBytes)}</strong>
              <button type="button" className="button ghost tiny" onClick={form.selectAll}>Mind</button>
              <button type="button" className="button ghost tiny" onClick={form.selectNone}>Egyik sem</button>
            </div>
            <FileTree className="table-frame" maxHeight={330} files={form.files} onPriorityChange={form.setPriorities} />
            {form.selectedCount === 0 && <p role="alert" className="field-error">Válassz ki legalább egy fájlt.</p>}
            <div className="muted" style={{ overflowWrap: 'anywhere' }}>{preview.private ? 'Privát torrent.' : 'Nyilvános torrent.'}{preview.comment && ` Megjegyzés: ${preview.comment}`}</div>
          </div>
          <div className="stack" style={{ flex: '2 1 290px', minWidth: 0, gap: 16 }}>
            <div>
              <PathField kind="folder" label="Célmappa" value={form.savePath} onChange={form.setSavePath} />
              {form.freeBytes !== null && <div role="status" style={{ marginTop: 6 }}>{form.missingBytes > 0 ? <strong className="color-error">Kevés a hely: {formatBytes(form.freeBytes)} szabad, {formatBytes(form.missingBytes)} hiányzik</strong> : <span className="muted">{formatBytes(form.freeBytes)} szabad hely</span>}</div>}
            </div>
            <div><div className="field-label">Prioritás</div><Segmented label="Prioritás" options={PRIORITIES} value={form.priority} onChange={form.setPriority} /></div>
            <LabelsField known={knownLabels} chosen={form.labels} onChange={form.setLabels} />
            <SwitchRow label="Letöltés indítása azonnal" checked={form.start} onChange={form.setStart} />
          </div>
        </div>
      </form>
      <DialogFooter error={form.error}>
        <button type="button" className="button" onClick={onClose}>Mégse</button>
        <button type="submit" form={FORM_ID} className="button primary" disabled={!form.canSubmit}><Icon name="add" />Hozzáadás</button>
      </DialogFooter>
    </>
  );
}

export function AddDialog({ source, defaultPath, knownLabels, onClose }: { source: TorrentSource | null; defaultPath: string; knownLabels: string[]; onClose: () => void }) {
  const { state, load, discard, keep } = usePreview(source);
  const close = () => { discard(); onClose(); };
  const existing = state.step === 'ready' && state.preview.alreadyAdded;
  return (
    <Dialog label="Torrent hozzáadása" width={820} step={state.step} onClose={close}>
      <DialogHeader title={state.step === 'ready' && !existing ? state.preview.name : 'Torrent hozzáadása'} onClose={close} />
      {state.step === 'source' && <SourceStep error={state.error} onLoad={load} onClose={close} />}
      {state.step === 'loading' && (
        <>
          <div role="status" className="dialog-body centered"><CatHead size={84} />{state.source.kind === 'magnet' ? <><strong>Fájllista lekérése…</strong><p>Magnet linknél a fájlok listája a többi felhasználótól érkezik. Ez néha egy-két percig tart.</p></> : <strong>Betöltés…</strong>}</div>
          <DialogFooter><button type="button" className="button" onClick={discard}>Megszakítás</button></DialogFooter>
        </>
      )}
      {existing && (
        <>
          <div role="status" className="dialog-body centered"><Icon name="check" size={34} /><strong>Ez a torrent már a listádban van</strong><p>{state.preview.name}</p></div>
          <DialogFooter><button type="button" className="button primary" onClick={close}>Rendben</button></DialogFooter>
        </>
      )}
      {state.step === 'ready' && !existing && <FormStep key={state.preview.id} preview={state.preview} defaultPath={defaultPath} knownLabels={knownLabels} onAdded={() => { keep(); onClose(); }} onClose={close} />}
    </Dialog>
  );
}
