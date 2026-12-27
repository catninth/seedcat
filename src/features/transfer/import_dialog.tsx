import { Dialog, DialogHeader } from '@/components/dialog';
import { ImportPanel } from '@/features/transfer/import_panel';
import { formatInteger } from '@/logic/format';

export function ImportDialog({ onSettingsImported, onClose, notify }: { onSettingsImported: () => void; onClose: () => void; notify: (text: string) => void }) {
  const cancel = <button type="button" className="button" onClick={onClose}>Mégse</button>;
  return (
    <Dialog label="Importálás" width={900} height={780} onClose={onClose}>
      <DialogHeader title="Importálás" onClose={onClose} />
      <ImportPanel buttons={{ source: cancel, preview: cancel, result: <button type="button" className="button primary" onClick={onClose}>Rendben</button> }} onImported={({ imported, complete, settingsImported }) => {
        if (settingsImported) onSettingsImported();
        if (!complete) return;
        notify(`${formatInteger(imported)} torrent importálva, leállítva várják az indítást.`);
        onClose();
      }} />
    </Dialog>
  );
}
