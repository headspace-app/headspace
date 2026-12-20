// Fuzzy matching for Quick Launch: the query's characters in order (case-insensitive),
// scored so that consecutive runs, word starts and an early first match rank higher.

export interface Match {
  score: number;
  /** Indices of the matched characters in the text, for highlighting. */
  indices: number[];
}

const isBoundary = (text: string, i: number) => i === 0 || /[\s/\\._\-:([]/.test(text[i - 1]) || (/[a-z]/.test(text[i - 1]) && /[A-Z]/.test(text[i]));

export function fuzzy(query: string, text: string): Match | null {
  const q = query.trim().toLowerCase();
  if (!q) return { score: 0, indices: [] };
  const t = text.toLowerCase();
  // A plain substring is the best kind of match.
  const at = t.indexOf(q);
  if (at >= 0) {
    const indices = Array.from({ length: q.length }, (_, k) => at + k);
    return { score: 1000 - at + (isBoundary(text, at) ? 200 : 0) - text.length * 0.1, indices };
  }
  const indices: number[] = [];
  let score = 0;
  let from = 0;
  for (const ch of q) {
    if (ch === ' ') continue;
    // Prefer the next word start that has this character, else its next occurrence.
    let i = -1;
    for (let k = from; k < t.length; k++) {
      if (t[k] === ch && isBoundary(text, k)) {
        i = k;
        break;
      }
    }
    const next = t.indexOf(ch, from);
    if (next < 0) return null;
    if (i < 0 || (indices.length && next === indices[indices.length - 1] + 1)) i = next;
    const prev = indices[indices.length - 1];
    score += prev !== undefined && i === prev + 1 ? 15 : 0;
    score += isBoundary(text, i) ? 10 : 0;
    score -= prev === undefined ? i * 0.5 : (i - prev - 1) * 0.3;
    indices.push(i);
    from = i + 1;
  }
  return { score: score - text.length * 0.1, indices };
}

/** Text split into runs that are matched or not, for highlighting. */
export function highlight(text: string, indices: number[]): { text: string; on: boolean }[] {
  const set = new Set(indices);
  const out: { text: string; on: boolean }[] = [];
  for (let i = 0; i < text.length; i++) {
    const on = set.has(i);
    const last = out[out.length - 1];
    if (last && last.on === on) last.text += text[i];
    else out.push({ text: text[i], on });
  }
  return out;
}
