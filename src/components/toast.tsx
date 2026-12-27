import { useCallback, useEffect, useState } from 'react';
import { Icon } from '@/components/icon';

const VISIBLE_MS = 5000;

export interface ToastMessage {
  text: string;
}

export function useToast() {
  const [toast, setToast] = useState<ToastMessage | null>(null);
  const notify = useCallback((text: string) => setToast({ text }), []);
  const dismiss = useCallback(() => setToast(null), []);
  useEffect(() => {
    if (!toast) return;
    const timer = setTimeout(dismiss, VISIBLE_MS + toast.text.length * 40);
    return () => clearTimeout(timer);
  }, [toast, dismiss]);
  return { toast, notify, dismiss };
}

export function ToastRegion({ toast, onDismiss }: { toast: ToastMessage | null; onDismiss: () => void }) {
  return (
    <div role="status" className="toast-region">
      {toast && <div className="toast"><span className="selectable">{toast.text}</span><button type="button" aria-label="Értesítés bezárása" onClick={onDismiss}><Icon name="close" size={16} /></button></div>}
    </div>
  );
}
