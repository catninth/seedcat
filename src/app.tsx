import { useApp } from '@/logic/use_app';
import { useTorrents } from '@/logic/use_torrents';

export function App() {
  useApp();
  useTorrents();
  return null;
}
