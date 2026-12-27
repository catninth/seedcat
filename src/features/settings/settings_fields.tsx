import { CatHead } from '@/components/cat';
import { PathField, Segmented, SwitchRow, TextField } from '@/components/controls';
import { PALETTES, findPalette } from '@/components/theme';
import { formatBytes } from '@/logic/format';
import { useFreeSpace } from '@/logic/free_space';
import type { NumberDraftsControl, NumberFieldId } from '@/logic/number_drafts';
import { clockMinute, clockText, DEFAULT_SCHEDULE, ENCRYPTION_LABELS, randomPort, suggestedIncompletePath, THEME_LABELS, WEEKDAY_NAMES, WEEKDAYS, withWeekdays, type SettingsSectionId } from '@/logic/settings_fields';
import type { Encryption, Settings, SpeedSchedule, Theme } from '@/lib/types';

const DEFAULT_RATIO_GOAL = 2;
const DEFAULT_MINUTES_GOAL = 48 * 60;

const optionsOf = <Value extends string>(labels: Record<Value, string>) => (Object.entries(labels) as [Value, string][]).map(([value, label]) => ({ value, label }));

interface FieldsProps {
  settings: Settings;
  drafts: NumberDraftsControl;
  onChange: (patch: Partial<Settings>) => void;
}

function NumberField({ drafts, id, label, placeholder }: { drafts: NumberDraftsControl; id: NumberFieldId; label: string; placeholder?: string }) {
  return <TextField label={label} placeholder={placeholder} value={drafts.text(id)} error={drafts.problems[id]?.message} onChange={text => drafts.type(id, text)} />;
}

function AppearanceFields({ settings, onChange }: FieldsProps) {
  const current = findPalette(settings.palette).id;
  return (
    <div className="settings-group">
      <div><div className="field-label">Téma</div><Segmented<Theme> label="Téma" options={optionsOf(THEME_LABELS)} value={settings.theme} onChange={theme => onChange({ theme })} /></div>
      <div>
        <div className="field-label">Színtéma</div>
        <div role="group" aria-label="Színtéma" className="row wrap">{PALETTES.map(palette => <button key={palette.id} type="button" className="choice swatch" aria-pressed={palette.id === current} onClick={() => onChange({ palette: palette.id })}><CatHead size={28} eyes={palette.color} outlined />{palette.name}</button>)}</div>
      </div>
      <SwitchRow label="Indulás a Windowszal" hint="Ablak nélkül, a tálcán indul." checked={settings.startWithWindows} onChange={startWithWindows => onChange({ startWithWindows })} />
      <SwitchRow label="Bezáráskor a tálcán marad" hint="A letöltések az ablak bezárása után is folytatódnak." checked={settings.closeToTray} onChange={closeToTray => onChange({ closeToTray })} />
    </div>
  );
}

function FolderFields({ settings, drafts, onChange }: FieldsProps) {
  const freeBytes = useFreeSpace(settings.downloadPath);
  return (
    <div className="settings-group">
      <div>
        <PathField kind="folder" label="Letöltések mappája" value={settings.downloadPath} error={drafts.problems.downloadPath?.message} onChange={downloadPath => onChange({ downloadPath })} />
        {freeBytes !== null && <div className="muted" style={{ marginTop: 4 }}>{formatBytes(freeBytes)} szabad hely</div>}
      </div>
      <SwitchRow label="Külön mappa a félkész letöltéseknek" hint="A kész torrentek innen kerülnek a letöltések közé." checked={settings.incompletePath !== null} onChange={separate => onChange({ incompletePath: separate ? suggestedIncompletePath(settings.downloadPath) : null })} />
      {settings.incompletePath !== null && <PathField kind="folder" label="Félkész letöltések mappája" value={settings.incompletePath} error={drafts.problems.incompletePath?.message} onChange={incompletePath => onChange({ incompletePath })} />}
    </div>
  );
}

function ScheduleFields({ schedule, drafts, onChange }: { schedule: SpeedSchedule; drafts: NumberDraftsControl; onChange: (schedule: SpeedSchedule) => void }) {
  const timeField = (label: string, field: 'fromMinute' | 'toMinute') => (
    <label className="row"><strong>{label}</strong><input type="time" className="field time-field" value={clockText(schedule[field])} onChange={event => {
      const minute = clockMinute(event.target.value);
      if (minute !== null) onChange({ ...schedule, [field]: minute });
    }} /></label>
  );
  const toggleDay = (day: number) => onChange(withWeekdays(schedule, schedule.isoWeekdays.includes(day) ? schedule.isoWeekdays.filter(value => value !== day) : [...schedule.isoWeekdays, day]));
  return (
    <div className="settings-group nested">
      <div className="row wrap" style={{ gap: '8px 16px' }}>{timeField('Mettől', 'fromMinute')}{timeField('Meddig', 'toMinute')}</div>
      <div role="group" aria-label="Napok" className="row wrap" style={{ gap: 6 }}>{WEEKDAYS.map(({ value, label }) => <button key={value} type="button" className="choice day" aria-label={WEEKDAY_NAMES[value - 1]} aria-pressed={schedule.isoWeekdays.includes(value)} onClick={() => toggleDay(value)}>{label}</button>)}</div>
      <div className="two-columns">
        <NumberField drafts={drafts} id="scheduledDownloadLimit" label="Letöltés ekkor, MB/s" placeholder="nincs korlát" />
        <NumberField drafts={drafts} id="scheduledUploadLimit" label="Feltöltés ekkor, MB/s" placeholder="nincs korlát" />
      </div>
    </div>
  );
}

function SpeedFields({ settings, drafts, onChange }: FieldsProps) {
  return (
    <div className="settings-group">
      <div className="two-columns">
        <NumberField drafts={drafts} id="downloadLimit" label="Letöltési korlát, MB/s" placeholder="nincs korlát" />
        <NumberField drafts={drafts} id="uploadLimit" label="Feltöltési korlát, MB/s" placeholder="nincs korlát" />
      </div>
      <SwitchRow label="Más korlát megadott időben" hint="Például munkaidőben kevesebbet használ." checked={settings.schedule !== null} onChange={scheduled => { drafts.discard('scheduledDownloadLimit', 'scheduledUploadLimit'); onChange({ schedule: scheduled ? DEFAULT_SCHEDULE : null }); }} />
      {settings.schedule && <ScheduleFields schedule={settings.schedule} drafts={drafts} onChange={schedule => onChange({ schedule })} />}
    </div>
  );
}

function NetworkFields({ settings, drafts, onChange }: FieldsProps) {
  const useRandomPort = () => {
    drafts.discard('listenPort');
    onChange({ listenPort: randomPort() });
  };
  return (
    <div className="settings-group">
      <div className="row" style={{ alignItems: 'flex-end' }}><div className="narrow-field"><NumberField drafts={drafts} id="listenPort" label="Port" /></div><button type="button" className="button field-height" onClick={useRandomPort}>Véletlen port</button></div>
      <SwitchRow label="Port megnyitása a routeren" hint="Több felhasználó tud hozzád kapcsolódni." checked={settings.portMapping} onChange={portMapping => onChange({ portMapping })} />
      <div><div className="field-label">Titkosítás</div><Segmented<Encryption> label="Titkosítás" options={optionsOf(ENCRYPTION_LABELS)} value={settings.encryption} onChange={encryption => onChange({ encryption })} /></div>
      <div className="settings-group separated">
        <div><strong>Források keresése nyilvános torrentekhez</strong><div className="muted">Privát torrenteknél ezek mindig kikapcsolva maradnak.</div></div>
        <SwitchRow label="DHT" hint="Központi tracker nélkül is talál felhasználókat." checked={settings.dht} onChange={dht => onChange({ dht })} />
        <SwitchRow label="PEX" hint="A kapcsolódó felhasználók ajánlanak továbbiakat." checked={settings.peerExchange} onChange={peerExchange => onChange({ peerExchange })} />
        <SwitchRow label="LSD" hint="A helyi hálózaton is keres." checked={settings.localDiscovery} onChange={localDiscovery => onChange({ localDiscovery })} />
      </div>
    </div>
  );
}

function QueueFields({ settings, drafts, onChange }: FieldsProps) {
  return (
    <div className="settings-group">
      <div className="two-columns">
        <NumberField drafts={drafts} id="activeDownloads" label="Egyszerre futó letöltések" placeholder="nincs korlát" />
        <NumberField drafts={drafts} id="activeSeeds" label="Egyszerre futó seedek" placeholder="nincs korlát" />
      </div>
      <SwitchRow label="Seedelés leállítása aránynál" hint="A 2-es arány azt jelenti, hogy kétszer annyit adtál, mint kaptál." checked={settings.seedRatioGoal !== null} onChange={stop => { drafts.discard('seedRatioGoal'); onChange({ seedRatioGoal: stop ? DEFAULT_RATIO_GOAL : null }); }} />
      {settings.seedRatioGoal !== null && <div className="narrow-field"><NumberField drafts={drafts} id="seedRatioGoal" label="Arány" /></div>}
      <SwitchRow label="Seedelés leállítása idő után" checked={settings.seedMinutesGoal !== null} onChange={stop => { drafts.discard('seedMinutesGoal'); onChange({ seedMinutesGoal: stop ? DEFAULT_MINUTES_GOAL : null }); }} />
      {settings.seedMinutesGoal !== null && <div className="narrow-field"><NumberField drafts={drafts} id="seedMinutesGoal" label="Óra" /></div>}
    </div>
  );
}

function AssociationFields({ settings, onChange }: FieldsProps) {
  return (
    <div className="settings-group">
      <SwitchRow label=".torrent fájlok megnyitása SeedCattel" checked={settings.associateTorrentFiles} onChange={associateTorrentFiles => onChange({ associateTorrentFiles })} />
      <SwitchRow label="Magnet linkek megnyitása SeedCattel" checked={settings.associateMagnetLinks} onChange={associateMagnetLinks => onChange({ associateMagnetLinks })} />
    </div>
  );
}

const SECTION_FIELDS = { appearance: AppearanceFields, folders: FolderFields, speed: SpeedFields, network: NetworkFields, queue: QueueFields, association: AssociationFields } satisfies Record<SettingsSectionId, (props: FieldsProps) => unknown>;

export function SectionFields({ section, ...fields }: FieldsProps & { section: SettingsSectionId }) {
  const Fields = SECTION_FIELDS[section];
  return <Fields {...fields} />;
}
