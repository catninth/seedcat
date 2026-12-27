import { useState } from 'react';
import { Progress } from '@/components/controls';
import { Icon } from '@/components/icon';
import { isUpdating, updateText, type UpdaterControl } from '@/logic/use_updater';

export function UpdateNotice({ updater: { state, install } }: { updater: UpdaterControl }) {
  const [dismissed, setDismissed] = useState<string | null>(null);
  if (!state?.version || state.phase === 'checking') return null;
  const busy = isUpdating(state);
  if (!busy && dismissed === state.version) return null;
  return (
    <div role="status" className={state.phase === 'error' ? 'notice error' : 'notice'}>
      <span className="icon-box"><Icon name={state.phase === 'error' ? 'warning' : 'download'} /></span>
      <strong className="text" title={state.notes ?? undefined}>{updateText(state)}</strong>
      {busy ? state.progress !== null && <div className="row" style={{ width: 160 }}><Progress fraction={state.progress / 100} tone="accent" /></div> : (
        <>
          <button type="button" className="button small" onClick={install}>{state.phase === 'error' ? 'Újra' : 'Telepítés és újraindítás'}</button>
          <button type="button" className="button ghost icon-only small" aria-label="Értesítés bezárása" onClick={() => setDismissed(state.version)}><Icon name="close" size={16} /></button>
        </>
      )}
    </div>
  );
}
