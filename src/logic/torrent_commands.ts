import { runAction } from '@/logic/notify_error';
import { api } from '@/lib/api';
import type { QueueMove, TorrentPriority, TorrentSummary } from '@/lib/types';

export type TorrentDialog =
  | { kind: 'remove'; torrents: TorrentSummary[]; trashData: boolean }
  | { kind: 'move'; torrents: TorrentSummary[] }
  | { kind: 'limits'; torrents: TorrentSummary[] }
  | { kind: 'label'; torrents: TorrentSummary[] }
  | { kind: 'missingFiles'; torrents: TorrentSummary[] };

export interface TorrentCommands {
  targets: TorrentSummary[];
  can: (action: GuardedAction) => boolean;
  start: (forced: boolean) => void;
  pause: () => void;
  recheck: () => void;
  reannounce: () => void;
  openFolder: () => void;
  setPriority: (priority: TorrentPriority) => void;
  moveInQueue: (move: QueueMove) => void;
  setLabel: (label: string, present: boolean) => void;
  open: (kind: 'move' | 'limits' | 'label' | 'missingFiles') => void;
  remove: (trashData: boolean) => void;
  exportTorrents: () => void;
}

export async function changeLabel(torrents: TorrentSummary[], label: string, present: boolean): Promise<void> {
  const groups = new Map<string, { ids: string[]; labels: string[] }>();
  for (const torrent of torrents) {
    if (torrent.labels.includes(label) === present) continue;
    const labels = present ? [...torrent.labels, label] : torrent.labels.filter(item => item !== label);
    const key = JSON.stringify(labels);
    const group = groups.get(key) ?? { ids: [], labels };
    group.ids.push(torrent.id);
    groups.set(key, group);
  }
  await Promise.all([...groups.values()].map(({ ids, labels }) => api.setTorrentLabels(ids, labels)));
}

export const COMMAND_LABELS = { start: 'Indítás', pause: 'Leállítás' };

type Eligibility = (torrent: TorrentSummary) => boolean;

const isBusy: Eligibility = ({ state }) => state === 'checking' || state === 'moving' || state === 'fetchingMetadata';
const isStopped: Eligibility = ({ state }) => state === 'paused' || state === 'finished';

const ELIGIBLE = {
  start: torrent => torrent.forced || isStopped(torrent) || torrent.state === 'error',
  forceStart: torrent => !torrent.forced || torrent.missingFiles,
  pause: torrent => !isStopped(torrent),
  recheck: torrent => !isBusy(torrent),
  reannounce: torrent => !isStopped(torrent) && torrent.state !== 'error',
  moveInQueue: torrent => torrent.queuePosition !== null,
  moveData: torrent => torrent.state !== 'moving',
  missingFiles: torrent => torrent.missingFiles,
} satisfies Record<string, Eligibility>;

export type GuardedAction = keyof typeof ELIGIBLE;

export const eligibleFor = (action: GuardedAction, torrents: TorrentSummary[]): TorrentSummary[] => torrents.filter(ELIGIBLE[action]);

export function createTorrentCommands(targets: TorrentSummary[], openDialog: (dialog: TorrentDialog) => void, exportIds: (ids: string[]) => void): TorrentCommands {
  const ids = targets.map(torrent => torrent.id);
  const run = (action: () => Promise<void>) => { if (ids.length) runAction(action()); };
  const runGuarded = (name: GuardedAction, action: (ids: string[]) => Promise<void>) => {
    const eligible = eligibleFor(name, targets).map(torrent => torrent.id);
    if (eligible.length) runAction(action(eligible));
  };
  const open: TorrentCommands['open'] = kind => {
    const torrents = kind === 'move' ? eligibleFor('moveData', targets) : kind === 'missingFiles' ? eligibleFor('missingFiles', targets) : targets;
    if (torrents.length) openDialog({ kind, torrents });
  };
  return {
    targets,
    can: action => eligibleFor(action, targets).length > 0,
    start: forced => {
      const startable = eligibleFor(forced ? 'forceStart' : 'start', targets).filter(torrent => !torrent.missingFiles).map(torrent => torrent.id);
      if (startable.length) runAction(api.startTorrents(startable, forced));
      open('missingFiles');
    },
    pause: () => runGuarded('pause', api.pauseTorrents),
    recheck: () => runGuarded('recheck', api.recheckTorrents),
    reannounce: () => runGuarded('reannounce', api.reannounceTorrents),
    openFolder: () => { if (ids.length === 1) runAction(api.openTorrentFolder(ids[0]!)); },
    setPriority: priority => run(() => api.setTorrentPriority(ids, priority)),
    moveInQueue: move => runGuarded('moveInQueue', eligible => api.moveInQueue(eligible, move)),
    setLabel: (label, present) => run(() => changeLabel(targets, label, present)),
    open,
    remove: trashData => { if (ids.length) openDialog({ kind: 'remove', torrents: targets, trashData }); },
    exportTorrents: () => { if (ids.length) exportIds(ids); },
  };
}
