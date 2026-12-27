import { useEffect, useState, type Dispatch, type SetStateAction } from 'react';

const read = <Value,>(key: string, fallback: Value): Value => {
  try {
    const stored = localStorage.getItem(key);
    return stored === null ? fallback : JSON.parse(stored) as Value;
  } catch {
    return fallback;
  }
};

export function useStoredState<Value>(key: string, fallback: Value): [Value, Dispatch<SetStateAction<Value>>] {
  const [value, setValue] = useState(() => read(key, fallback));
  useEffect(() => { localStorage.setItem(key, JSON.stringify(value)); }, [key, value]);
  return [value, setValue];
}
