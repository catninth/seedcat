import { formatRate, MISSING } from '@/logic/format';
import { clockText, ENCRYPTION_LABELS, THEME_LABELS, WEEKDAYS, type SettingsSectionId } from '@/logic/settings_fields';
import type { Settings } from '@/lib/types';

const yesNo = (value: boolean): string => value ? 'Igen' : 'Nem';
const limitText = (limit: number | null): string => limit === null ? 'Nincs korlát' : formatRate(limit);
const countText = (count: number | null): string => count === null ? 'Nincs korlát' : String(count);

export function summaryRows(settings: Settings): Record<SettingsSectionId, [string, string][]> {
  const { schedule } = settings;
  const discovery = [settings.dht && 'DHT', settings.peerExchange && 'PEX', settings.localDiscovery && 'LSD'].filter(Boolean).join(', ');
  return {
    appearance: [
      ['Téma', THEME_LABELS[settings.theme]],
      ['Indulás a Windowszal', yesNo(settings.startWithWindows)],
      ['Bezáráskor a tálcán marad', yesNo(settings.closeToTray)],
    ],
    folders: [['Letöltések', settings.downloadPath], ['Félkész letöltések', settings.incompletePath ?? settings.downloadPath]],
    speed: [
      ['Letöltés', limitText(settings.downloadLimit)],
      ['Feltöltés', limitText(settings.uploadLimit)],
      ...(schedule ? [[`${clockText(schedule.fromMinute)}–${clockText(schedule.toMinute)}, ${schedule.isoWeekdays.map(day => WEEKDAYS[day - 1]?.label).join(' ')}`, `le: ${limitText(schedule.downloadLimit)}, fel: ${limitText(schedule.uploadLimit)}`] as [string, string]] : []),
    ],
    network: [['Port', String(settings.listenPort)], ['Port megnyitása a routeren', yesNo(settings.portMapping)], ['Titkosítás', ENCRYPTION_LABELS[settings.encryption]], ['Peerek keresése', discovery || MISSING]],
    queue: [
      ['Egyszerre letöltés', countText(settings.activeDownloads)],
      ['Egyszerre seed', countText(settings.activeSeeds)],
      ['Leállás aránynál', settings.seedRatioGoal === null ? 'Nem áll le' : String(settings.seedRatioGoal).replace('.', ',')],
      ['Leállás idő után', settings.seedMinutesGoal === null ? 'Nem áll le' : `${Math.round(settings.seedMinutesGoal / 60)} óra`],
    ],
    association: [['.torrent fájlok', yesNo(settings.associateTorrentFiles)], ['Magnet linkek', yesNo(settings.associateMagnetLinks)]],
  };
}
