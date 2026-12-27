import { useState, type FormEvent, type ReactNode } from 'react';
import { PathField, Progress, TextField } from '@/components/controls';
import { Dialog, DialogFooter } from '@/components/dialog';
import { Icon } from '@/components/icon';
import { formatBytes, formatInteger } from '@/logic/format';
import { useFreeSpace } from '@/logic/free_space';
import { numberText, parseNumber, RATE_RULES } from '@/logic/number_input';
import { sharedValue } from '@/logic/shared_value';
import type { TorrentDialog } from '@/logic/torrent_commands';
import { useSubmit } from '@/logic/use_submit';
import { api } from '@/lib/api';
import type { TorrentLimits, TorrentSummary } from '@/lib/types';

interface TorrentDialogProps {
  torrents: TorrentSummary[];
  onClose: () => void;
}

const idsOf = (torrents: TorrentSummary[]): string[] => torrents.map(torrent => torrent.id);
const sumOf = (torrents: TorrentSummary[], read: (torrent: TorrentSummary) => number): number => torrents.reduce((sum, torrent) => sum + read(torrent), 0);
const subject = (torrents: TorrentSummary[]): string => torrents.length === 1 ? torrents[0]!.name : `${formatInteger(torrents.length)} torrent`;

function useAction(onClose: () => void) {
  const { busy, error, submit } = useSubmit();
  return { busy, error, run: async (action: () => Promise<void>) => { if (await submit(action)) onClose(); } };
}

function FormDialog({ title, torrents, disabled, error, action, onSubmit, onClose, children }: TorrentDialogProps & { title: string; disabled: boolean; error: string | null; action: string; onSubmit: () => void; children: ReactNode }) {
  const submit = (event: FormEvent) => {
    event.preventDefault();
    if (!disabled) onSubmit();
  };
  return (
    <Dialog label={title} width={520} onClose={onClose}>
      <form className="stack" style={{ minHeight: 0 }} onSubmit={submit}>
        <div className="dialog-body plain">
          <div><h1>{title}</h1><div className="ellipsis muted" style={{ marginTop: 4 }} title={subject(torrents)}>{subject(torrents)}</div></div>
          {children}
        </div>
        <DialogFooter error={error}>
          <button type="button" className="button" onClick={onClose}>Mégse</button>
          <button type="submit" className="button primary" disabled={disabled}>{action}</button>
        </DialogFooter>
      </form>
    </Dialog>
  );
}

function RemoveDialog({ torrents, trashData, onClose }: TorrentDialogProps & { trashData: boolean }) {
  const { busy, error, run } = useAction(onClose);
  const count = torrents.length;
  const title = trashData
    ? count > 1 ? `${formatInteger(count)} torrent és a fájljaik eltávolítása` : 'Torrent és fájljainak eltávolítása'
    : count > 1 ? `${formatInteger(count)} torrent eltávolítása a listából` : 'Eltávolítás a listából';
  return (
    <Dialog label={title} width={520} onClose={onClose}>
      <div className="dialog-body plain">
        <h1>{title}</h1>
        <ul className="boxed boxed-list" style={{ maxHeight: 150 }}>{torrents.map(torrent => <li key={torrent.id}><strong className="grow">{torrent.name}</strong><span className="muted">{formatBytes(torrent.completedBytes)}</span></li>)}</ul>
        {trashData ? (
          <div className="callout error"><span className="icon-box"><Icon name="trash" size={20} /></span><p className="dialog-lead"><strong>{formatBytes(sumOf(torrents, torrent => torrent.completedBytes))} adat a Lomtárba kerül.</strong> Onnan még visszaállíthatod, amíg ki nem üríted.</p></div>
        ) : <p className="dialog-lead"><strong>A letöltött fájlok megmaradnak</strong> a mappájukban.</p>}
      </div>
      <DialogFooter error={error}>
        <button type="button" data-autofocus className="button" onClick={onClose}>Mégse</button>
        <button type="button" className={trashData ? 'button danger' : 'button primary'} disabled={busy} onClick={() => run(() => api.removeTorrents(idsOf(torrents), trashData))}>{trashData ? <><Icon name="trash" />Fájlok a Lomtárba</> : 'Eltávolítás a listából'}</button>
      </DialogFooter>
    </Dialog>
  );
}

function MoveDialog({ torrents, onClose }: TorrentDialogProps) {
  const [path, setPath] = useState(sharedValue(torrents, torrent => torrent.savePath) ?? '');
  const { busy, error, run } = useAction(onClose);
  const freeBytes = useFreeSpace(path);
  const neededBytes = sumOf(torrents, torrent => torrent.completedBytes);
  const target = path.trim();
  const unchanged = torrents.every(torrent => torrent.savePath === target);
  return (
    <FormDialog title="Áthelyezés" action="Áthelyezés" torrents={torrents} disabled={busy || !target || unchanged} error={error} onSubmit={() => run(() => api.moveTorrentData(idsOf(torrents), target))} onClose={onClose}>
      <PathField autoFocus kind="folder" label="Új mappa" value={path} onChange={setPath} />
      <div className="stack" style={{ gap: 8 }}>
        {freeBytes !== null && <Progress fraction={freeBytes ? neededBytes / freeBytes : 1} tone={neededBytes > freeBytes ? 'error' : 'accent'} />}
        <div className="row wrap" style={{ justifyContent: 'space-between' }}><span><strong>{formatBytes(neededBytes)}</strong> áthelyezendő</span>{freeBytes !== null && <span className={neededBytes > freeBytes && !unchanged ? 'color-error' : undefined}><strong>{formatBytes(freeBytes)}</strong> szabad az új helyen</span>}</div>
      </div>
    </FormDialog>
  );
}

function useLimitField(torrents: TorrentSummary[], read: (torrent: TorrentSummary) => number | null) {
  const [text, setText] = useState<string | null>(null);
  const mixed = torrents.some(torrent => read(torrent) !== read(torrents[0]!));
  const shown = text ?? numberText(sharedValue(torrents, read), RATE_RULES);
  const parsed = parseNumber(shown, RATE_RULES);
  return {
    valid: parsed.valid,
    limitOf: (torrent: TorrentSummary) => text !== null && parsed.valid ? parsed.value : read(torrent),
    field: { value: shown, placeholder: mixed && text === null ? 'eltérő értékek' : 'nincs korlát', error: parsed.valid ? null : parsed.message, onChange: setText },
  };
}

function LimitsDialog({ torrents, onClose }: TorrentDialogProps) {
  const download = useLimitField(torrents, torrent => torrent.downloadLimit);
  const upload = useLimitField(torrents, torrent => torrent.uploadLimit);
  const { busy, error, run } = useAction(onClose);
  const save = () => run(async () => {
    const groups = Map.groupBy(torrents, torrent => JSON.stringify({ downloadLimit: download.limitOf(torrent), uploadLimit: upload.limitOf(torrent) }));
    for (const [limits, members] of groups) await api.setTorrentLimits(idsOf(members), JSON.parse(limits) as TorrentLimits);
  });
  return (
    <FormDialog title="Sebességkorlát" action="Beállítás" torrents={torrents} disabled={busy || !download.valid || !upload.valid} error={error} onSubmit={save} onClose={onClose}>
      <div className="two-columns">
        <TextField autoFocus label="Letöltés, MB/s" {...download.field} />
        <TextField label="Feltöltés, MB/s" {...upload.field} />
      </div>
    </FormDialog>
  );
}

function MissingFilesDialog({ torrents, onClose }: TorrentDialogProps) {
  const { busy, error, run } = useAction(onClose);
  const several = torrents.length > 1;
  return (
    <Dialog label="Hiányoznak a letöltött fájlok" width={620} onClose={onClose}>
      <div className="dialog-body plain">
        <h1>Hiányoznak a letöltött fájlok</h1>
        <p className="dialog-lead">{several ? 'Ezeknek a torrenteknek' : 'Ennek a torrentnek'} a fájljai nincsenek a helyükön. Ha külső meghajtón vannak, csatlakoztasd, majd indítsd újra a SeedCatet.</p>
        <ul className="boxed boxed-list" style={{ maxHeight: 220 }}>{torrents.map(torrent => <li key={torrent.id}><span className="icon-box color-error"><Icon name="warning" size={20} /></span><div className="grow"><strong>{torrent.name}</strong><div className="muted">{torrent.savePath}</div></div></li>)}</ul>
      </div>
      <DialogFooter error={error}>
        <button type="button" data-autofocus className="button ghost at-start" onClick={onClose}>Később döntök</button>
        <button type="button" className="button" disabled={busy} onClick={() => run(() => api.removeTorrents(idsOf(torrents), false))}>Eltávolítás a listából</button>
        <button type="button" className="button primary" disabled={busy} onClick={() => run(() => api.downloadMissingFiles(idsOf(torrents)))}><Icon name="download" />Hiányzó részek letöltése</button>
      </DialogFooter>
    </Dialog>
  );
}

export function TorrentDialogView({ request, onClose }: { request: TorrentDialog; onClose: () => void }) {
  const { torrents } = request;
  if (request.kind === 'remove') return <RemoveDialog torrents={torrents} trashData={request.trashData} onClose={onClose} />;
  if (request.kind === 'move') return <MoveDialog torrents={torrents} onClose={onClose} />;
  if (request.kind === 'limits') return <LimitsDialog torrents={torrents} onClose={onClose} />;
  return <MissingFilesDialog torrents={torrents} onClose={onClose} />;
}
