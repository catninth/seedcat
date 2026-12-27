import { useState } from 'react';
import { Dialog, DialogFooter, DialogHeader } from '@/components/dialog';
import { Icon, LabelledIcon } from '@/components/icon';
import type { IconName } from '@/components/icon_paths';
import { SectionFields } from '@/features/settings/settings_fields';
import { UpdateRow } from '@/features/update/update_row';
import { useNumberDrafts } from '@/logic/number_drafts';
import { SETTINGS_SECTIONS, type SettingsSectionId } from '@/logic/settings_fields';
import { useSubmit } from '@/logic/use_submit';
import type { UpdaterControl } from '@/logic/use_updater';
import type { Settings } from '@/lib/types';

const SECTION_ICONS: Record<SettingsSectionId, IconName> = { appearance: 'appearance', folders: 'folder', speed: 'limit', network: 'network', queue: 'queue', association: 'link' };

interface SettingsDialogProps {
  initial: Settings;
  updater: UpdaterControl;
  onPreview: (patch: Partial<Settings> | null) => void;
  onSave: (settings: Settings) => Promise<void>;
  onClose: () => void;
}

export function SettingsDialog({ initial, updater, onPreview, onSave, onClose }: SettingsDialogProps) {
  const [settings, setSettings] = useState(initial);
  const [section, setSection] = useState<SettingsSectionId>('appearance');
  const [tried, setTried] = useState(false);
  const { busy, error, submit } = useSubmit();
  const change = (patch: Partial<Settings>) => {
    setSettings(current => ({ ...current, ...patch }));
    onPreview(patch);
  };
  const drafts = useNumberDrafts(settings, change);
  const problems = Object.values(drafts.problems);
  const close = () => { onPreview(null); onClose(); };
  const save = async () => {
    const [problem] = problems;
    if (problem) {
      setTried(true);
      if (!problems.some(item => item.section === section)) setSection(problem.section);
      return;
    }
    if (await submit(() => onSave(settings))) close();
  };
  return (
    <Dialog label="Beállítások" width={900} height={640} onClose={close}>
      <DialogHeader title="Beállítások" onClose={close} />
      <div className="side-layout" style={{ borderTop: '1px solid var(--line)' }}>
        <nav aria-label="Szakaszok">
          {SETTINGS_SECTIONS.map(({ id, title }) => <button key={id} type="button" className="nav-item" aria-current={id === section ? 'page' : undefined} aria-label={title} onClick={() => setSection(id)}><Icon name={SECTION_ICONS[id]} /><span className="grow wide">{title}</span>{problems.some(problem => problem.section === id) && <LabelledIcon name="warning" size={16} label="Hibás mező" className="icon-box color-error" />}</button>)}
        </nav>
        <div key={section} className="side-content">
          <SectionFields section={section} settings={settings} drafts={drafts} onChange={change} />
          {section === 'appearance' && <UpdateRow updater={updater} />}
        </div>
      </div>
      <DialogFooter error={tried && problems.length ? 'Javítsd a jelölt mezőt, utána menthetsz.' : error}>
        <button type="button" className="button" onClick={close}>Elvetés</button>
        <button type="button" className="button primary" disabled={busy} onClick={save}>Mentés</button>
      </DialogFooter>
    </Dialog>
  );
}
