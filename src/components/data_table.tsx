import { useMemo, useRef, useState, type ReactNode } from 'react';
import { useVirtualRows } from '@/components/virtual_rows';
import type { TextColumn } from '@/logic/columns';
import { sortRows, type Sort } from '@/logic/sort_rows';

const ROW_HEIGHT = 34;
const HEADER_HEIGHT = 36;

export function Spacer({ height, columns }: { height: number; columns: number }) {
  return height > 0 ? <tr className="spacer" aria-hidden="true" style={{ height }}><td colSpan={columns} /></tr> : null;
}

export interface ColumnLook<Row> {
  width: number;
  end?: boolean;
  cell?: (row: Row) => ReactNode;
}

interface DataTableProps<Row> {
  label: string;
  columns: TextColumn<Row>[];
  looks: Record<string, ColumnLook<Row>>;
  rows: Row[];
  rowId: (row: Row) => string;
  minWidth: number;
  className?: string;
  leading?: (row: Row) => ReactNode;
}

export function DataTable<Row>({ label, columns, looks, rows, rowId, minWidth, className = 'full-frame', leading }: DataTableProps<Row>) {
  const scrollRef = useRef<HTMLDivElement>(null);
  const [sort, setSort] = useState<Sort | null>(null);
  const sorted = useMemo(() => sortRows(rows, columns, sort), [rows, columns, sort]);
  const { first, last, before, after } = useVirtualRows(scrollRef, sorted.length, ROW_HEIGHT, HEADER_HEIGHT);
  const columnCount = columns.length + (leading ? 1 : 0);
  const toggle = (column: string) => setSort(current => ({ column, descending: current?.column === column && !current.descending }));
  return (
    <div ref={scrollRef} className={className}>
      <table className="table" aria-label={label} aria-rowcount={sorted.length + 1} style={{ minWidth }}>
        <colgroup>{leading && <col style={{ width: 40 }} />}{columns.map(column => <col key={column.id} style={{ width: `${looks[column.id]!.width}%` }} />)}</colgroup>
        <thead>
          <tr>
            {leading && <th><span className="visually-hidden">Kijelölés</span></th>}
            {columns.map(column => {
              const direction = sort?.column === column.id ? sort.descending ? 'descending' : 'ascending' : undefined;
              return <th key={column.id} scope="col" aria-sort={direction} className={looks[column.id]!.end ? 'end' : undefined}><button type="button" className="sort" onClick={() => toggle(column.id)}><span className="ellipsis">{column.header}</span>{direction && <span aria-hidden="true">{direction === 'ascending' ? '↑' : '↓'}</span>}</button></th>;
            })}
          </tr>
        </thead>
        <tbody>
          <Spacer height={before} columns={columnCount} />
          {sorted.slice(first, last).map((row, index) => (
            <tr key={rowId(row)} className="compact-row" aria-rowindex={first + index + 2}>
              {leading && <td className="check-cell">{leading(row)}</td>}
              {columns.map(column => {
                const text = column.text(row);
                const { end, cell } = looks[column.id]!;
                return <td key={column.id} className={end ? 'end' : undefined}><div className="ellipsis" title={text}>{cell ? cell(row) : text}</div></td>;
              })}
            </tr>
          ))}
          <Spacer height={after} columns={columnCount} />
        </tbody>
      </table>
    </div>
  );
}
