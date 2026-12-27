import { useState } from 'react';
import { useSubmit } from '@/logic/use_submit';
import { api } from '@/lib/api';
import type { ExportRequest, ExportResult, TorrentId } from '@/lib/types';

export function useExportForm(ids: TorrentId[] | null) {
  const [kind, setKind] = useState<ExportRequest['kind']>(ids ? 'torrentFiles' : 'backup');
  const [backupPath, setBackupPath] = useState('');
  const [folder, setFolder] = useState('');
  const [includeSettings, setIncludeSettings] = useState(ids === null);
  const [result, setResult] = useState<ExportResult | null>(null);
  const { busy, error, submit } = useSubmit();
  const path = (kind === 'backup' ? backupPath : folder).trim();
  return {
    kind, backupPath, folder, includeSettings, result, busy, error, path,
    canSubmit: !busy && path !== '',
    setKind, setBackupPath, setFolder, setIncludeSettings,
    submit: () => submit(async () => setResult(await api.runExport(kind === 'backup' ? { kind, path, ids, includeSettings } : { kind, folder: path, ids }))),
  };
}
