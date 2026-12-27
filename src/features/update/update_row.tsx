import { Icon } from '@/components/icon';
import { isUpdating, updateText, type UpdaterControl } from '@/logic/use_updater';

export function UpdateRow({ updater: { state, check, install } }: { updater: UpdaterControl }) {
  if (!state) return null;
  return (
    <div className="settings-group separated" style={{ marginTop: 20 }}>
      <div className="switch-row">
        <div className="grow"><strong>SeedCat {state.current}</strong><div role="status" className={state.phase === 'error' ? 'color-error' : 'muted'}>{updateText(state)}</div></div>
        {state.version && <button type="button" className="button primary" disabled={isUpdating(state)} onClick={install}><Icon name="download" />Telepítés</button>}
        <button type="button" className="button" disabled={isUpdating(state)} onClick={check}><Icon name="refresh" />Frissítés keresése</button>
      </div>
    </div>
  );
}
