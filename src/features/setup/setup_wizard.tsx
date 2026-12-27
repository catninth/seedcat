import { Dialog, DialogFooter } from '@/components/dialog';
import { Icon } from '@/components/icon';
import { findPalette } from '@/components/theme';
import { SectionFields } from '@/features/settings/settings_fields';
import { ImportPanel } from '@/features/transfer/import_panel';
import { formatInteger } from '@/logic/format';
import { NUMBER_FIELDS, useNumberDrafts, type NumberFieldId } from '@/logic/number_drafts';
import { summaryRows } from '@/logic/summary_rows';
import { SETUP_STEPS, useSetup } from '@/logic/use_setup';
import type { Settings } from '@/lib/types';

const LEADS: Record<typeof SETUP_STEPS[number]['id'], string> = {
  appearance: 'Később bármit átállíthatsz.',
  folders: 'Hová kerüljenek a letöltött fájlok?',
  speed: 'Mennyit használhat a SeedCat az internetedből?',
  network: 'Az alapértékek a legtöbb helyen jól működnek.',
  queue: 'Mennyi fusson egyszerre, és meddig ossza meg, amit letöltöttél?',
  association: 'Mit nyisson meg a Windows a SeedCattel?',
  import: 'Volt már másik torrentprogramod? Hozd át a listádat.',
  summary: 'Nézd át, és ha minden jó, mehet.',
};

function Summary({ settings, imported, onEdit }: { settings: Settings; imported: number | null; onEdit: (index: number) => void }) {
  const rows = summaryRows(settings);
  const groups = SETUP_STEPS.flatMap((step, index): { title: string; index: number; rows: [string, string][] }[] => {
    if (step.id === 'summary') return [];
    if (step.id === 'import') return [{ title: step.title, index, rows: [['Áthozott torrentek', imported === null ? 'Kihagyva' : formatInteger(imported)]] }];
    return [{ title: step.title, index, rows: step.id === 'appearance' ? [...rows.appearance, ['Színtéma', findPalette(settings.palette).name]] : rows[step.id] }];
  });
  return (
    <div className="summary">
      {groups.map(group => (
        <section key={group.title}>
          <header><strong>{group.title}</strong><button type="button" className="button ghost tiny" aria-label={`${group.title} módosítása`} onClick={() => onEdit(group.index)}>Módosítás</button></header>
          <dl>{group.rows.map(([term, value]) => <div key={term}><dt>{term}</dt><dd>{value}</dd></div>)}</dl>
        </section>
      ))}
    </div>
  );
}

interface SetupWizardProps {
  initial: Settings;
  onPreview: (patch: Partial<Settings>) => void;
  onFinish: (settings: Settings) => Promise<void>;
  onClose?: () => void;
}

export function SetupWizard({ initial, onPreview, onFinish, onClose }: SetupWizardProps) {
  const setup = useSetup({ initial, onPreview, onFinish });
  const { step, index, furthest, settings, imported, change, show } = setup;
  const drafts = useNumberDrafts(settings, change);
  const problems = Object.values(drafts.problems);
  const blocked = 'fields' in step && problems.some(problem => problem.section === step.id);
  const skip = () => {
    if ('fields' in step) {
      const fields: readonly string[] = step.fields;
      drafts.discard(...(Object.keys(NUMBER_FIELDS) as NumberFieldId[]).filter(id => fields.includes(NUMBER_FIELDS[id].field)));
    }
    setup.skip();
  };
  const back = index > 0 && <button type="button" className="button ghost at-start" onClick={() => show(index - 1)}>Vissza</button>;
  const skipButton = <button type="button" className="button" onClick={skip}>Kihagyás</button>;
  const importStep = SETUP_STEPS.findIndex(item => item.id === 'import');
  return (
    <Dialog label="Beállítási varázsló" width={960} height={690} step={step.id} onClose={onClose}>
      <div className="side-layout wizard">
        <nav aria-label="Lépések">
          <div className="wizard-title wide">{initial.setupCompleted ? 'Beállítási varázsló' : 'Üdv a SeedCatben!'}</div>
          {SETUP_STEPS.map((item, position) => <button key={item.id} type="button" className="nav-item" aria-label={item.title} aria-current={position === index ? 'step' : undefined} disabled={position > furthest || blocked && position !== index} onClick={() => show(position)}><span className="step-number">{position < index ? <Icon name="check" size={14} /> : position + 1}</span><span className={position > furthest ? 'grow wide muted' : 'grow wide'}>{item.title}</span></button>)}
        </nav>
        <div className="wizard-main">
          <header className="dialog-header">
            <div className="grow"><h1 tabIndex={-1} data-autofocus>{step.title}</h1><p>{LEADS[step.id]}</p></div>
            {onClose && <button type="button" className="button ghost icon-only" aria-label="Bezárás" onClick={onClose}><Icon name="close" /></button>}
          </header>
          <div className="import-host" hidden={step.id !== 'import'} style={{ display: step.id === 'import' ? undefined : 'none' }}>
            {furthest >= importStep && <ImportPanel buttons={{ source: <>{back}{skipButton}</>, preview: skipButton, result: <><button type="button" className="button ghost at-start" onClick={() => show(index - 1)}>Vissza</button><button type="button" className="button primary" onClick={() => show(importStep + 1)}>Tovább</button></> }} onImported={setup.handleImported} />}
          </div>
          {step.id !== 'import' && (
            <>
              <div key={step.id} className="dialog-body">{'fields' in step ? <SectionFields section={step.id} settings={settings} drafts={drafts} onChange={change} /> : <Summary settings={settings} imported={imported} onEdit={show} />}</div>
              <DialogFooter error={setup.error}>
                {back}
                {'fields' in step ? (
                  <>{skipButton}<button type="button" className="button primary" disabled={blocked} onClick={() => show(index + 1)}>Tovább</button></>
                ) : <button type="button" className="button primary" disabled={setup.busy || problems.length > 0} onClick={setup.finish}>{initial.setupCompleted ? 'Mentés' : 'Kezdjük!'}</button>}
              </DialogFooter>
            </>
          )}
        </div>
      </div>
    </Dialog>
  );
}
