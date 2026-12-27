import { useCallback, useEffect, useRef, useState } from 'react';
import { errorMessage, runAction } from '@/logic/notify_error';
import { api } from '@/lib/api';
import type { TorrentPreview, TorrentSource } from '@/lib/types';

export type PreviewState =
  | { step: 'source'; error: string | null }
  | { step: 'loading'; source: TorrentSource }
  | { step: 'ready'; source: TorrentSource; preview: TorrentPreview };

export function usePreview(initialSource: TorrentSource | null) {
  const [state, setState] = useState<PreviewState>({ step: 'source', error: null });
  const pending = useRef<TorrentSource | null>(null);

  const load = useCallback((source: TorrentSource) => {
    pending.current = source;
    setState({ step: 'loading', source });
    api.previewTorrent(source).then(
      preview => { if (pending.current === source) setState({ step: 'ready', source, preview }); },
      (reason: unknown) => {
        if (pending.current !== source) return;
        pending.current = null;
        setState({ step: 'source', error: errorMessage(reason) });
      },
    );
  }, []);
  const discard = useCallback(() => {
    const source = pending.current;
    pending.current = null;
    if (source) runAction(api.cancelPreview(source));
    setState({ step: 'source', error: null });
  }, []);
  const keep = useCallback(() => { pending.current = null; }, []);

  useEffect(() => {
    if (initialSource) load(initialSource);
    return () => { if (initialSource && pending.current === initialSource) discard(); };
  }, [initialSource, load, discard]);

  return { state, load, discard, keep };
}
