// Moving between the commits a search found.

/**
 * The match to go to from row `current` (`null`: none selected): the next one after it, or
 * with `back` the one before it, wrapping around. `matches` is sorted.
 */
export function nextMatch(matches: number[], current: number | null, back = false): number | null {
  if (matches.length === 0) return null;
  if (current === null) return back ? matches[matches.length - 1] : matches[0];
  if (back) {
    for (let i = matches.length - 1; i >= 0; i--) if (matches[i] < current) return matches[i];
    return matches[matches.length - 1];
  }
  for (const m of matches) if (m > current) return m;
  return matches[0];
}
