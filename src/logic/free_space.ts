import { useEffect, useState } from 'react';
import { api } from '@/lib/api';

export function useFreeSpace(path: string): number | null {
  const [result, setResult] = useState<{ path: string; bytes: number | null } | null>(null);
  useEffect(() => {
    if (!path.trim()) return;
    let current = true;
    const timer = setTimeout(() => {
      api.freeSpace(path).then(
        bytes => { if (current) setResult({ path, bytes }); },
        () => { if (current) setResult({ path, bytes: null }); },
      );
    }, 250);
    return () => { current = false; clearTimeout(timer); };
  }, [path]);
  return result?.path === path ? result.bytes : null;
}
