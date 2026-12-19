// The conflict resolver: a file with conflict markers split into plain text and conflicts,
// a pick of lines from each side of every conflict, and the file those picks make. Lines
// keep their own line endings.

export type Segment =
  | { kind: 'text'; lines: string[] }
  | { kind: 'conflict'; ours: string[]; base: string[] | null; theirs: string[]; oursLabel: string; theirsLabel: string };

export type Conflict = Extract<Segment, { kind: 'conflict' }>;

/** The lines kept from one conflict. */
export interface Pick {
  ours: boolean[];
  theirs: boolean[];
  /** Theirs' lines go before ours. */
  theirsFirst: boolean;
  /** Resolved by keeping no lines at all. */
  neither: boolean;
}

export type Side = 'ours' | 'theirs';

/** Lines with their line endings. */
export function splitLines(text: string): string[] {
  return text.match(/[^\n]*\n|[^\n]+$/g) ?? [];
}

const label = (line: string, marker: string) => line.slice(marker.length).trim();

export function parseConflicts(text: string): Segment[] {
  const out: Segment[] = [];
  let plain: string[] = [];
  const lines = splitLines(text);
  for (let i = 0; i < lines.length; i++) {
    const line = lines[i];
    if (!line.startsWith('<<<<<<<')) {
      plain.push(line);
      continue;
    }
    const ours: string[] = [];
    const theirs: string[] = [];
    let base: string[] | null = null;
    let section: 'ours' | 'base' | 'theirs' = 'ours';
    let end = -1;
    for (let j = i + 1; j < lines.length; j++) {
      const l = lines[j];
      if (section === 'ours' && l.startsWith('|||||||')) {
        section = 'base';
        base = [];
      } else if (section !== 'theirs' && l.startsWith('=======')) {
        section = 'theirs';
      } else if (section === 'theirs' && l.startsWith('>>>>>>>')) {
        end = j;
        break;
      } else if (section === 'ours') ours.push(l);
      else if (section === 'base') base!.push(l);
      else theirs.push(l);
    }
    // An unfinished conflict is left as plain text.
    if (end < 0) {
      plain.push(line);
      continue;
    }
    if (plain.length) out.push({ kind: 'text', lines: plain });
    plain = [];
    out.push({ kind: 'conflict', ours, base, theirs, oursLabel: label(line, '<<<<<<<'), theirsLabel: label(lines[end], '>>>>>>>') });
    i = end;
  }
  if (plain.length) out.push({ kind: 'text', lines: plain });
  return out;
}

export const conflictsOf = (segments: Segment[]): Conflict[] => segments.filter((s): s is Conflict => s.kind === 'conflict');

export function emptyPick(c: Conflict): Pick {
  return { ours: c.ours.map(() => false), theirs: c.theirs.map(() => false), theirsFirst: false, neither: false };
}

/** Every line of one side, and none of the other. */
export function pickSide(c: Conflict, side: Side): Pick {
  return { ours: c.ours.map(() => side === 'ours'), theirs: c.theirs.map(() => side === 'theirs'), theirsFirst: false, neither: false };
}

export const isResolved = (p: Pick) => p.neither || p.ours.includes(true) || p.theirs.includes(true);

/** The kept lines of a conflict, in order, with the side each comes from. */
export function keptLines(c: Conflict, p: Pick): { text: string; side: Side }[] {
  const ours = c.ours.filter((_, i) => p.ours[i]).map((text) => ({ text, side: 'ours' as const }));
  const theirs = c.theirs.filter((_, i) => p.theirs[i]).map((text) => ({ text, side: 'theirs' as const }));
  return p.theirsFirst ? [...theirs, ...ours] : [...ours, ...theirs];
}

/** A line followed by another needs a line ending (the last line of a side may lack one). */
function ended(lines: string[]): string[] {
  const eol = lines.find((l) => l.endsWith('\n'))?.endsWith('\r\n') ? '\r\n' : '\n';
  return lines.map((l, i) => (i < lines.length - 1 && !l.endsWith('\n') ? l + eol : l));
}

export type ResultLine = { text: string; side: Side | null } | { unresolved: number };

/** The file as the picks make it, line by line; unresolved conflicts are placeholders. */
export function resultLines(segments: Segment[], picks: Pick[]): ResultLine[] {
  const out: ResultLine[] = [];
  let n = 0;
  for (const s of segments) {
    if (s.kind === 'text') {
      for (const text of s.lines) out.push({ text, side: null });
      continue;
    }
    const p = picks[n];
    if (!p || !isResolved(p)) out.push({ unresolved: n });
    else out.push(...keptLines(s, p));
    n++;
  }
  return out;
}

/** The resolved file, or null while a conflict has no lines picked (and isn't "neither"). */
export function resolveConflicts(segments: Segment[], picks: Pick[]): string | null {
  const lines = resultLines(segments, picks);
  if (lines.some((l) => 'unresolved' in l)) return null;
  return ended(lines.map((l) => (l as { text: string }).text)).join('');
}

/**
 * The unchanged lines to show around conflicts: all of a short run, otherwise `keep` lines
 * next to each conflict and a gap with the number hidden. `before`/`after` say whether a
 * conflict is on that side.
 */
export function contextRows(lines: string[], before: boolean, after: boolean, keep = 3): ({ line: string; number: number } | { gap: number })[] {
  const rows = lines.map((line, number) => ({ line, number }));
  const head = after ? keep : 0;
  const tail = before ? keep : 0;
  if (lines.length <= head + tail + 1) return rows;
  return [...rows.slice(0, head), { gap: lines.length - head - tail }, ...rows.slice(lines.length - tail)];
}
