import { useCallback, useEffect, useRef, useState } from 'react';
import { withPriority } from '@/logic/file_nodes';
import { errorMessage, runAction } from '@/logic/notify_error';
import { api } from '@/lib/api';
import type { FilePriority, TorrentDetails, TorrentSummary } from '@/lib/types';

export function useTorrentDetails(torrent: TorrentSummary | null, enabled: boolean) {
  const [details, setDetails] = useState<TorrentDetails | null>(null);
  const [error, setError] = useState<{ id: string; message: string } | null>(null);
  const latestRequest = useRef(0);
  const shownRequest = useRef(0);
  useEffect(() => {
    if (!torrent || !enabled) return;
    const { id } = torrent;
    const request = ++latestRequest.current;
    api.torrentDetails(id).then(
      next => {
        if (request < shownRequest.current) return;
        shownRequest.current = request;
        setDetails(next);
        setError(null);
      },
      (reason: unknown) => { if (request === latestRequest.current) setError({ id, message: errorMessage(reason) }); },
    );
  }, [torrent, enabled]);
  const setFilePriorities = useCallback((indexes: number[], priority: FilePriority) => {
    if (!torrent) return;
    const { id } = torrent;
    runAction(api.setFilePriorities(id, indexes, priority).then(() => setDetails(current => current?.id === id ? { ...current, files: withPriority(current.files, indexes, priority) } : current)));
  }, [torrent]);
  return { details: details?.id === torrent?.id ? details : null, error: error && error.id === torrent?.id ? error.message : null, setFilePriorities };
}
