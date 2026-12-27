import { useState } from 'react';
import { useSubmit } from '@/logic/use_submit';
import { api } from '@/lib/api';
import type { ExportRequest, ExportResult, TorrentId } from '@/lib/types';

export function useExportForm(ids: TorrentId[] | null) {
  const [scope, setScope] = useState<'all' | 'selected'>(ids ? 'selected' : 'all');
  const [kind, setKind] = useState<ExportRequest['kind']>(ids ? 'torrentFiles' : 'backup');
  const [backupPath, setBackupPath] = useState('');
  const [folder, setFolder] = useState('');
  const [includeSettings, setIncludeSettings] = useState(ids === null);
  const [result, setResult] = useState<ExportResult | null>(null);
  const { busy, error, submit } = useSubmit();
  const path = (kind === 'backup' ? backupPath : folder).trim();
  const exportedIds = scope === 'all' ? null : ids;
  return {
    scope, kind, backupPath, folder, includeSettings, result, busy, error, path,
    canSubmit: !busy && path !== '',
    setScope, setKind, setBackupPath, setFolder, setIncludeSettings,
    submit: () => submit(async () => setResult(await api.runExport(kind === 'backup' ? { kind, path, ids: exportedIds, includeSettings } : { kind, folder: path, ids: exportedIds }))),
  };
}
