// Side-by-side rows from unified hunks: context lines appear on both sides; a run of deleted
// lines sits next to the added lines that follow it, first with first.
import type { DiffLine, Hunk } from '../ipc';

export type SplitRow =
  | { kind: 'hunk'; header: string; index: number }
  | { kind: 'line'; left: DiffLine | null; right: DiffLine | null };

export function splitRows(hunks: Hunk[]): SplitRow[] {
  const rows: SplitRow[] = [];
  hunks.forEach((h, index) => {
    rows.push({ kind: 'hunk', header: h.header, index });
    const lines = h.lines;
    let i = 0;
    while (i < lines.length) {
      const l = lines[i];
      if (l.kind === 'context') {
        rows.push({ kind: 'line', left: l, right: l });
        i++;
        continue;
      }
      const dels: DiffLine[] = [];
      const adds: DiffLine[] = [];
      while (i < lines.length && lines[i].kind === 'deleted') dels.push(lines[i++]);
      while (i < lines.length && lines[i].kind === 'added') adds.push(lines[i++]);
      for (let k = 0; k < Math.max(dels.length, adds.length); k++) {
        rows.push({ kind: 'line', left: dels[k] ?? null, right: adds[k] ?? null });
      }
    }
  });
  return rows;
}

/** Split `text` into plain and changed segments from UTF-16 `[start, end)` ranges. */
export function segments(text: string, changes: [number, number][]): { text: string; changed: boolean }[] {
  const out: { text: string; changed: boolean }[] = [];
  let pos = 0;
  for (const [a, b] of changes) {
    if (a > pos) out.push({ text: text.slice(pos, a), changed: false });
    if (b > a) out.push({ text: text.slice(a, b), changed: true });
    pos = Math.max(pos, b);
  }
  if (pos < text.length || out.length === 0) out.push({ text: text.slice(pos), changed: false });
  return out;
}
