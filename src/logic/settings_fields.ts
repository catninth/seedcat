import type { Encryption, Settings, SpeedSchedule, Theme } from '@/lib/types';

export const WEEKDAYS = ['H', 'K', 'Sze', 'Cs', 'P', 'Szo', 'V'].map((label, index) => ({ value: index + 1, label }));
export const WEEKDAY_NAMES = ['Hétfő', 'Kedd', 'Szerda', 'Csütörtök', 'Péntek', 'Szombat', 'Vasárnap'];
export const ENCRYPTION_LABELS: Record<Encryption, string> = { preferred: 'Előnyben részesítve', required: 'Kötelező', disabled: 'Kikapcsolva' };
export const THEME_LABELS: Record<Theme, string> = { system: 'Rendszer', light: 'Világos', dark: 'Sötét' };
export const DEFAULT_SCHEDULE: SpeedSchedule = { fromMinute: 8 * 60, toMinute: 16 * 60, isoWeekdays: [1, 2, 3, 4, 5], downloadLimit: 2048 * 1024, uploadLimit: 512 * 1024 };

export const SETTINGS_SECTIONS = [
  { id: 'appearance', title: 'Megjelenés és indulás', fields: ['theme', 'palette', 'startWithWindows', 'closeToTray'] },
  { id: 'folders', title: 'Mappák', fields: ['downloadPath', 'incompletePath'] },
  { id: 'speed', title: 'Sebesség és időzítés', fields: ['downloadLimit', 'uploadLimit', 'schedule'] },
  { id: 'network', title: 'Hálózat', fields: ['listenPort', 'portMapping', 'encryption', 'dht', 'peerExchange', 'localDiscovery'] },
  { id: 'queue', title: 'Sor és seedcél', fields: ['activeDownloads', 'activeSeeds', 'seedRatioGoal', 'seedMinutesGoal'] },
  { id: 'association', title: 'Társítás', fields: ['associateTorrentFiles', 'associateMagnetLinks'] },
] as const satisfies { id: string; title: string; fields: (keyof Settings)[] }[];

export type SettingsSectionId = typeof SETTINGS_SECTIONS[number]['id'];

export const clockText = (minute: number): string => `${String(Math.floor(minute / 60)).padStart(2, '0')}:${String(minute % 60).padStart(2, '0')}`;

export const clockMinute = (text: string): number | null => {
  const match = /^(\d{2}):(\d{2})/.exec(text);
  return match ? Number(match[1]) * 60 + Number(match[2]) : null;
};

export const withWeekdays = (schedule: SpeedSchedule, days: number[]): SpeedSchedule =>
  days.length ? { ...schedule, isoWeekdays: days.toSorted((left, right) => left - right) } : schedule;

export const suggestedIncompletePath = (downloadPath: string): string => `${downloadPath.replace(/[\\/]+$/, '')}\\Félkész`;

export const randomPort = (): number => 49_152 + Math.floor(Math.random() * 16_384);

export const missingFolder = (settings: Settings): 'downloadPath' | 'incompletePath' | null => {
  if (!settings.downloadPath.trim()) return 'downloadPath';
  return settings.incompletePath !== null && !settings.incompletePath.trim() ? 'incompletePath' : null;
};

export const sectionOf = (field: keyof Settings): SettingsSectionId | null =>
  SETTINGS_SECTIONS.find(section => (section.fields as readonly (keyof Settings)[]).includes(field))?.id ?? null;
