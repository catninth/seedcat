import { collator } from '@/logic/format';

export type SortValue = string | number | null;

export interface Sort {
  column: string;
  descending: boolean;
}

export interface SortableColumn<Row> {
  id: string;
  sortValue: (row: Row) => SortValue;
}

function compareSortValues(left: SortValue, right: SortValue, descending: boolean): number {
  if (left === null || right === null) return left === right ? 0 : left === null ? 1 : -1;
  const order = typeof left === 'string' || typeof right === 'string' ? collator.compare(String(left), String(right)) : left - right;
  return descending ? -order : order;
}

export const usableSort = <Row,>(columns: SortableColumn<Row>[], stored: Sort | null, fallback: Sort | null): Sort | null =>
  columns.some(column => column.id === stored?.column) ? stored : fallback;

export function sortRows<Row>(rows: Row[], columns: SortableColumn<Row>[], sort: Sort | null): Row[] {
  const column = columns.find(item => item.id === sort?.column);
  if (!column || !sort) return rows;
  return rows.map(row => ({ row, value: column.sortValue(row) }))
    .sort((left, right) => compareSortValues(left.value, right.value, sort.descending))
    .map(({ row }) => row);
}
