import { useEffect, useRef, useState } from 'react';
import { errorMessage, runAction } from '@/logic/notify_error';
import { RateHistory } from '@/logic/rate_history';
import type { ListedTorrent } from '@/logic/torrent_status';
import { TorrentListing } from '@/logic/torrent_listing';
import { api } from '@/lib/api';
import type { SessionStats, TorrentSummary, TorrentUpdate } from '@/lib/types';

export const SESSION_SERIES = '';

export interface TorrentStore {
  torrents: ListedTorrent[];
  stats: SessionStats | null;
  loaded: boolean;
  error: string | null;
  history: RateHistory;
}

const mergeUpdate = (torrents: ReadonlyMap<string, TorrentSummary>, update: TorrentUpdate): Map<string, TorrentSummary> => {
  const next = new Map(torrents);
  update.changed.forEach(torrent => next.set(torrent.id, torrent));
  update.removed.forEach(id => next.delete(id));
  return next;
};

export const totalRates = (torrents: TorrentSummary[]): { down: number; up: number } => torrents.reduce((sum, torrent) => ({ down: sum.down + torrent.downloadRate, up: sum.up + torrent.uploadRate }), { down: 0, up: 0 });

export function useTorrents(): TorrentStore {
  const [torrents, setTorrents] = useState<ListedTorrent[]>([]);
  const [stats, setStats] = useState<SessionStats | null>(null);
  const [loaded, setLoaded] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [history] = useState(() => new RateHistory());
  const latest = useRef({ torrents, stats });
  latest.current = { torrents, stats };

  useEffect(() => {
    let active = true;
    let unsubscribe: (() => void) | undefined;
    let current: Map<string, TorrentSummary> | null = null;
    const early: TorrentUpdate[] = [];
    const listing = new TorrentListing();
    const show = () => { if (current) setTorrents(listing.update(current.values(), Date.now())); };
    const receive = (update: TorrentUpdate) => {
      if (!active) return;
      setStats(update.stats);
      if (!current) {
        early.push(update);
        return;
      }
      if (!update.changed.length && !update.removed.length) return;
      current = mergeUpdate(current, update);
      show();
    };
    const load = async () => {
      const stop = await api.onUpdate(receive);
      if (!active) {
        stop();
        return;
      }
      unsubscribe = stop;
      runAction(api.sessionStats().then(initial => { if (active) setStats(current => current ?? initial); }));
      const listed = await api.listTorrents();
      if (!active) return;
      current = early.reduce(mergeUpdate, new Map(listed.map(torrent => [torrent.id, torrent])));
      show();
      setLoaded(true);
    };
    load().catch((reason: unknown) => { if (active) setError(errorMessage(reason)); });
    const timer = setInterval(show, 1000);
    return () => { active = false; clearInterval(timer); unsubscribe?.(); };
  }, []);

  useEffect(() => {
    const timer = setInterval(() => {
      const time = Date.now();
      const { torrents: rows, stats: session } = latest.current;
      const total = session ? { down: session.downloadRate, up: session.uploadRate } : totalRates(rows);
      history.record(SESSION_SERIES, { time, ...total });
      rows.forEach(torrent => history.record(torrent.id, { time, down: torrent.downloadRate, up: torrent.uploadRate }));
    }, 1000);
    return () => clearInterval(timer);
  }, [history]);

  return { torrents, stats, loaded, error, history };
}
