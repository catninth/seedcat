import type { FilePriority, TorrentFile } from '@/lib/types';

export interface FileNodeTotals {
  sizeBytes: number;
  progress: number;
  checked: boolean | 'indeterminate';
  priority: FilePriority | null;
}

export interface FileNode {
  path: string;
  name: string;
  depth: number;
  folder: boolean;
  files: TorrentFile[];
  children: FileNode[];
  totals: FileNodeTotals;
}

export const wantedBytes = (files: TorrentFile[]): number => files.reduce((sum, file) => file.priority === 'skip' ? sum : sum + file.sizeBytes, 0);

function fileNodeTotals(files: TorrentFile[]): FileNodeTotals {
  const priorities = new Set<FilePriority>();
  let sizeBytes = 0;
  let wanted = 0;
  let completed = 0;
  let skipped = 0;
  for (const file of files) {
    sizeBytes += file.sizeBytes;
    if (file.priority === 'skip') {
      skipped += 1;
      continue;
    }
    priorities.add(file.priority);
    wanted += file.sizeBytes;
    completed += file.completedBytes;
  }
  const [priority] = priorities;
  return {
    sizeBytes,
    progress: wanted ? completed / wanted : 1,
    checked: skipped === 0 ? true : skipped === files.length ? false : 'indeterminate',
    priority: priorities.size > 1 ? null : priority ?? 'skip',
  };
}

const EMPTY_TOTALS = fileNodeTotals([]);

export const toggledPriority = ({ files, totals }: FileNode): { indexes: number[]; priority: FilePriority } =>
  totals.checked === true
    ? { indexes: files.map(file => file.index), priority: 'skip' }
    : { indexes: files.filter(file => file.priority === 'skip').map(file => file.index), priority: 'normal' };

export function withPriority(files: TorrentFile[], indexes: number[], priority: FilePriority): TorrentFile[] {
  const changed = new Set(indexes);
  return files.map(file => changed.has(file.index) ? { ...file, priority } : file);
}

export function buildFileNodes(files: TorrentFile[]): FileNode[] {
  const roots: FileNode[] = [];
  const folders = new Map<string, FileNode>();
  for (const file of files) {
    const parts = file.path.split(/[\\/]/);
    let siblings = roots;
    let path = '';
    parts.slice(0, -1).forEach((name, depth) => {
      path = `${path}${name}/`;
      let folder = folders.get(path);
      if (!folder) {
        folder = { path, name, depth, folder: true, files: [], children: [], totals: EMPTY_TOTALS };
        folders.set(path, folder);
        siblings.push(folder);
      }
      folder.files.push(file);
      siblings = folder.children;
    });
    siblings.push({ path: `${path}${parts.at(-1)}#${file.index}`, name: parts.at(-1)!, depth: parts.length - 1, folder: false, files: [file], children: [], totals: fileNodeTotals([file]) });
  }
  folders.forEach(folder => { folder.totals = fileNodeTotals(folder.files); });
  return roots;
}

export const flattenFileNodes = (nodes: FileNode[], collapsed: ReadonlySet<string>): FileNode[] =>
  nodes.flatMap(node => collapsed.has(node.path) ? [node] : [node, ...flattenFileNodes(node.children, collapsed)]);
