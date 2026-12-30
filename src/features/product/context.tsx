import { createContext, useContext } from 'react';
import type { Data, Metrics, Row, Scalar, Table } from './model';

export type Editor = { table: Table; row?: Row; defaults?: Record<string, Scalar> };

export interface ProductContext {
  data: Data;
  metrics?: Metrics | null;
  workspace?: Row;
  project?: Row;
  projects: Row[];
  tasks: Row[];
  columns: Row[];
  language: string;
  t: (es: string, en: string) => string;
  word: (v: string) => string;
  busy: boolean;
  run: (fn: () => Promise<unknown>, message?: string) => Promise<boolean>;
  refresh: () => Promise<void>;
  set: (key: string, value: string) => Promise<void>;
  edit: (e: Editor) => void;
  remove: (table: Table, row: Row) => void;
  selectProject: (id: string) => Promise<void>;
  openTask: (taskId: string) => void;
}

export const Context = createContext<ProductContext | null>(null);

export function useProduct() {
  const c = useContext(Context);
  if (!c) throw new Error('Formyx context');
  return c;
}
