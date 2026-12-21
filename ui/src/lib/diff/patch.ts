// A unified diff's hunks (as GitHub sends a pull request file's `patch`) in the shape the
// diff view shows. No word-level marks: GitHub doesn't send them.
import type { DiffLine, FileDiff, FileStatus, Hunk } from '../ipc';

const HEADER = /^@@ -(\d+)(?:,(\d+))? \+(\d+)(?:,(\d+))? @@/;

export function parsePatch(patch: string | null, file: { path: string; oldPath: string | null; status: FileStatus }): FileDiff {
  const base = { path: file.path, oldPath: file.oldPath, status: file.status, image: false, tooLarge: false, lfs: null };
  // GitHub leaves out the patch of binary and very large files.
  if (patch === null) return { ...base, binary: true, hunks: [] };
  const hunks: Hunk[] = [];
  let hunk: Hunk | null = null;
  let oldLine = 0;
  let newLine = 0;
  let last: DiffLine | null = null;
  for (const text of patch.split('\n')) {
    const m = HEADER.exec(text);
    if (m) {
      hunk = {
        header: text,
        oldStart: Number(m[1]),
        oldLines: m[2] === undefined ? 1 : Number(m[2]),
        newStart: Number(m[3]),
        newLines: m[4] === undefined ? 1 : Number(m[4]),
        lines: [],
      };
      hunks.push(hunk);
      oldLine = hunk.oldStart;
      newLine = hunk.newStart;
      last = null;
      continue;
    }
    if (!hunk) continue;
    const mark = text[0];
    if (mark === '\\') {
      if (last) last.noNewline = true;
      continue;
    }
    const body = text.slice(1).replace(/\r$/, '');
    let line: DiffLine;
    if (mark === '+') line = { kind: 'added', old: null, new: newLine++, text: body, changes: [], noNewline: false };
    else if (mark === '-') line = { kind: 'deleted', old: oldLine++, new: null, text: body, changes: [], noNewline: false };
    // An empty line is a context line whose leading space was trimmed, while the hunk still
    // expects lines (after it, it's the patch's final newline).
    else if (mark === ' ' || (text === '' && oldLine < hunk.oldStart + hunk.oldLines && newLine < hunk.newStart + hunk.newLines))
      line = { kind: 'context', old: oldLine++, new: newLine++, text: body, changes: [], noNewline: false };
    else continue;
    hunk.lines.push(line);
    last = line;
  }
  return { ...base, binary: false, hunks };
}
