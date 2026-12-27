import { useState } from 'react';
import { ACTIVE_LIMIT_RULES, numberText, parseNumber, PORT_RULES, RATE_RULES, SEED_HOURS_RULES, SEED_RATIO_RULES, type NumberRules } from '@/logic/number_input';
import { missingFolder, sectionOf, type SettingsSectionId } from '@/logic/settings_fields';
import type { Settings, SpeedSchedule } from '@/lib/types';

interface NumberField {
  field: keyof Settings;
  rules: NumberRules;
  read: (settings: Settings) => number | null;
  write: (settings: Settings, value: number | null) => Partial<Settings>;
  used?: (settings: Settings) => boolean;
}

const direct = (field: 'downloadLimit' | 'uploadLimit' | 'listenPort' | 'activeDownloads' | 'activeSeeds' | 'seedRatioGoal' | 'seedMinutesGoal', rules: NumberRules, used?: (settings: Settings) => boolean): NumberField =>
  ({ field, rules, used, read: settings => settings[field], write: (_, value) => ({ [field]: value }) });

const scheduled = (limit: 'downloadLimit' | 'uploadLimit'): NumberField => ({
  field: 'schedule',
  rules: RATE_RULES,
  used: settings => settings.schedule !== null,
  read: settings => settings.schedule?.[limit] ?? null,
  write: (settings, value) => ({ schedule: { ...settings.schedule!, [limit]: value } satisfies SpeedSchedule }),
});

export const NUMBER_FIELDS = {
  downloadLimit: direct('downloadLimit', RATE_RULES),
  uploadLimit: direct('uploadLimit', RATE_RULES),
  scheduledDownloadLimit: scheduled('downloadLimit'),
  scheduledUploadLimit: scheduled('uploadLimit'),
  listenPort: direct('listenPort', PORT_RULES),
  activeDownloads: direct('activeDownloads', ACTIVE_LIMIT_RULES),
  activeSeeds: direct('activeSeeds', ACTIVE_LIMIT_RULES),
  seedRatioGoal: direct('seedRatioGoal', SEED_RATIO_RULES, settings => settings.seedRatioGoal !== null),
  seedMinutesGoal: direct('seedMinutesGoal', SEED_HOURS_RULES, settings => settings.seedMinutesGoal !== null),
} satisfies Record<string, NumberField>;

export type NumberFieldId = keyof typeof NUMBER_FIELDS;
export type NumberDrafts = Partial<Record<NumberFieldId, string>>;

const FIELD_IDS = Object.keys(NUMBER_FIELDS) as NumberFieldId[];
const fieldOf = (id: NumberFieldId): NumberField => NUMBER_FIELDS[id];

export function draftText(settings: Settings, drafts: NumberDrafts, id: NumberFieldId): string {
  const { rules, read } = fieldOf(id);
  const draft = drafts[id];
  if (draft !== undefined) {
    const parsed = parseNumber(draft, rules);
    if (!parsed.valid || parsed.value === read(settings)) return draft;
  }
  return numberText(read(settings), rules);
}

export interface SettingsProblem {
  section: SettingsSectionId;
  message: string;
}

export type SettingsProblems = Partial<Record<NumberFieldId | 'downloadPath' | 'incompletePath', SettingsProblem>>;

export function settingsProblems(settings: Settings, drafts: NumberDrafts): SettingsProblems {
  const problems: SettingsProblems = {};
  const folder = missingFolder(settings);
  if (folder) problems[folder] = { section: 'folders', message: 'Adj meg egy mappát.' };
  for (const id of FIELD_IDS) {
    const { field, rules, used } = fieldOf(id);
    if (used && !used(settings)) continue;
    const parsed = parseNumber(draftText(settings, drafts, id), rules);
    if (!parsed.valid) problems[id] = { section: sectionOf(field)!, message: parsed.message };
  }
  return problems;
}

export function useNumberDrafts(settings: Settings, change: (patch: Partial<Settings>) => void) {
  const [drafts, setDrafts] = useState<NumberDrafts>({});
  return {
    problems: settingsProblems(settings, drafts),
    text: (id: NumberFieldId) => draftText(settings, drafts, id),
    type: (id: NumberFieldId, text: string) => {
      const { rules, write } = fieldOf(id);
      const parsed = parseNumber(text, rules);
      setDrafts(current => ({ ...current, [id]: text }));
      if (parsed.valid) change(write(settings, parsed.value));
    },
    discard: (...ids: NumberFieldId[]) => setDrafts(current => Object.fromEntries(Object.entries(current).filter(([id]) => ids.length > 0 && !ids.includes(id as NumberFieldId)))),
  };
}

export type NumberDraftsControl = ReturnType<typeof useNumberDrafts>;
