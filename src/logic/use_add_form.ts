import { useMemo, useState } from 'react';
import { wantedBytes, withPriority } from '@/logic/file_nodes';
import { useFreeSpace } from '@/logic/free_space';
import { useSubmit } from '@/logic/use_submit';
import { api } from '@/lib/api';
import type { FilePriority, TorrentPreview, TorrentPriority } from '@/lib/types';

export function useAddForm(preview: TorrentPreview, defaultPath: string) {
  const [files, setFiles] = useState(preview.files);
  const [savePath, setSavePath] = useState(defaultPath);
  const [priority, setPriority] = useState<TorrentPriority>('normal');
  const [labels, setLabels] = useState<string[]>([]);
  const [start, setStart] = useState(true);
  const { busy, error, submit } = useSubmit();
  const freeBytes = useFreeSpace(savePath);
  const selectedBytes = useMemo(() => wantedBytes(files), [files]);
  const selectedCount = files.filter(file => file.priority !== 'skip').length;
  const setPriorities = (indexes: number[], next: FilePriority) => setFiles(current => withPriority(current, indexes, next));
  return {
    files, savePath, priority, labels, start, busy, error, freeBytes, selectedBytes, selectedCount,
    missingBytes: freeBytes === null ? 0 : Math.max(0, selectedBytes - freeBytes),
    canSubmit: !busy && !preview.alreadyAdded && savePath.trim() !== '' && selectedCount > 0,
    setSavePath, setPriority, setLabels, setStart, setPriorities,
    selectAll: () => setPriorities(files.filter(file => file.priority === 'skip').map(file => file.index), 'normal'),
    selectNone: () => setPriorities(files.map(file => file.index), 'skip'),
    submit: () => submit(() => api.addTorrent({ previewId: preview.id, savePath: savePath.trim(), filePriorities: files.map(file => file.priority), priority, labels, start })),
  };
}
