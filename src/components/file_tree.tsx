import { useMemo, useRef, useState } from 'react';
import { Checkbox, Progress } from '@/components/controls';
import { Spacer } from '@/components/data_table';
import { Icon } from '@/components/icon';
import { useVirtualRows } from '@/components/virtual_rows';
import { PRIORITY_LABELS } from '@/logic/columns';
import { buildFileNodes, flattenFileNodes, toggledPriority, type FileNode } from '@/logic/file_nodes';
import { formatBytes, formatPercent } from '@/logic/format';
import type { FilePriority, TorrentFile, TorrentPriority } from '@/lib/types';

const ROW_HEIGHT = 36;
const HEADER_HEIGHT = 36;
const PRIORITIES = Object.entries(PRIORITY_LABELS) as [TorrentPriority, string][];

interface FileTreeProps {
  files: TorrentFile[];
  withProgress?: boolean;
  className?: string;
  maxHeight?: number;
  onPriorityChange: (indexes: number[], priority: FilePriority) => void;
}

export function FileTree({ files, withProgress = false, className = 'full-frame', maxHeight, onPriorityChange }: FileTreeProps) {
  const scrollRef = useRef<HTMLDivElement>(null);
  const [collapsed, setCollapsed] = useState<ReadonlySet<string>>(new Set());
  const roots = useMemo(() => buildFileNodes(files), [files]);
  const nodes = useMemo(() => flattenFileNodes(roots, collapsed), [roots, collapsed]);
  const { first, last, before, after } = useVirtualRows(scrollRef, nodes.length, ROW_HEIGHT, HEADER_HEIGHT);
  const columns = withProgress ? 4 : 3;
  const fold = (path: string) => setCollapsed(current => {
    const next = new Set(current);
    if (!next.delete(path)) next.add(path);
    return next;
  });
  const change = (node: FileNode) => {
    const { indexes, priority } = toggledPriority(node);
    onPriorityChange(indexes, priority);
  };
  return (
    <div ref={scrollRef} className={className} style={{ maxHeight }}>
      <table className="table file-tree" aria-label="Fájlok" aria-rowcount={nodes.length + 1} style={{ minWidth: withProgress ? 560 : 360 }}>
        <colgroup><col /><col style={{ width: 84 }} />{withProgress && <col style={{ width: '20%' }} />}<col style={{ width: 116 }} /></colgroup>
        <thead><tr>{['Fájl', 'Méret', ...withProgress ? ['Készültség'] : [], 'Prioritás'].map(header => <th key={header} scope="col" style={{ padding: header === 'Fájl' ? '0 14px' : '0 8px', textAlign: header === 'Méret' ? 'right' : undefined }}>{header}</th>)}</tr></thead>
        <tbody>
          <Spacer height={before} columns={columns} />
          {nodes.slice(first, last).map(node => {
            const { checked, priority, sizeBytes, progress } = node.totals;
            const skipped = checked === false;
            const open = !collapsed.has(node.path);
            return (
              <tr key={node.path} className={`${node.folder ? 'folder' : ''} ${skipped ? 'skipped' : ''}`}>
                <td style={{ paddingLeft: 12 + node.depth * 18 + (node.folder ? 0 : 30) }}>
                  <div className="file-name">
                    {node.folder && <button type="button" className="fold" aria-expanded={open} aria-label={node.name} onClick={() => fold(node.path)}><Icon name="expand" size={15} /></button>}
                    <Checkbox checked={checked} label={`${node.name} letöltése`} onChange={() => change(node)} />
                    <span className="icon-box muted"><Icon name={node.folder ? 'folder' : 'file'} size={16} /></span>
                    <span className="ellipsis" title={node.name}>{node.name}</span>
                  </div>
                </td>
                <td className="end">{formatBytes(sizeBytes)}</td>
                {withProgress && <td>{skipped ? <span className="muted">Kihagyva</span> : <div className="row"><Progress fraction={progress} tone="down" /><span style={{ width: 46, textAlign: 'right' }}>{formatPercent(progress)}</span></div>}</td>}
                <td>
                  <select className="select" aria-label={`${node.name} prioritása`} disabled={skipped} value={skipped ? 'normal' : priority ?? 'mixed'} onChange={event => onPriorityChange(node.files.filter(file => file.priority !== 'skip').map(file => file.index), event.target.value as FilePriority)}>
                    {!skipped && priority === null && <option value="mixed" disabled>Vegyes</option>}
                    {PRIORITIES.map(([value, label]) => <option key={value} value={value}>{label}</option>)}
                  </select>
                </td>
              </tr>
            );
          })}
          <Spacer height={after} columns={columns} />
        </tbody>
      </table>
    </div>
  );
}
