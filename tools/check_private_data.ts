import { execFileSync } from 'node:child_process';
import { existsSync, readdirSync, readFileSync } from 'node:fs';
import os from 'node:os';
import path from 'node:path';

const root = path.join(import.meta.dirname, '..');
const ignored = /^(package-lock\.json|src-tauri\/(Cargo\.lock|icons\/.*))$/;
const forbiddenFiles = /(^|\/)(resume\.dat|settings\.dat)$|\.(torrent|tkbackup|resume)$/i;
const patterns = [
  { label: 'passkey a tracker címében', pattern: /announce[^\s"']*[0-9a-f]{32}|[/=][0-9a-f]{32}\/announce/i },
  { label: 'felhasználói mappa', pattern: new RegExp(`[\\\\/]Users[\\\\/]+${os.userInfo().username}\\b`, 'i') },
];

const utorrent = path.join(process.env.APPDATA ?? '', 'uTorrent');
const names = existsSync(utorrent)
  ? readdirSync(utorrent).filter(name => name.endsWith('.torrent')).map(name => name.slice(0, -'.torrent'.length).toLowerCase()).filter(name => name.length > 11)
  : [];
const files = execFileSync('git', ['ls-files', '-co', '--exclude-standard', '-z'], { cwd: root, encoding: 'utf8' })
  .split('\0').filter(file => file && !ignored.test(file) && existsSync(path.join(root, file)));

const problems = files.flatMap(file => {
  if (forbiddenFiles.test(file)) return [`${file}: tiltott fájltípus`];
  const text = readFileSync(path.join(root, file), 'utf8');
  const lower = text.toLowerCase();
  const found = patterns.filter(({ pattern }) => pattern.test(text)).map(({ label }) => label);
  if (names.some(name => lower.includes(name))) found.push('saját torrent neve');
  return found.length ? [`${file}: ${found.join(', ')}`] : [];
});

if (problems.length) {
  console.error(`Személyes adat került a repóba:\n  ${problems.join('\n  ')}`);
  process.exitCode = 1;
} else console.log(`Nincs személyes adat ${files.length} fájlban.`);
