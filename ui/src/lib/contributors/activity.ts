// Contributors view helpers: the repository's weekly activity and bar heights.
import type { Contributor } from '../ipc';

/** Commits per week of everyone together (oldest first). */
export function totalWeeks(people: Contributor[]): number[] {
  const out = Array(people[0]?.weeks.length ?? 0).fill(0);
  for (const p of people) p.weeks.forEach((n, i) => (out[i] += n));
  return out;
}

/** Heights (0–1) for bars of these values; at least a sliver for any non-zero value. */
export function barHeights(values: number[]): number[] {
  const max = Math.max(0, ...values);
  return values.map((v) => (max === 0 || v === 0 ? 0 : Math.max(0.06, v / max)));
}

/** Filter by name or email. */
export function filterPeople(people: Contributor[], query: string): Contributor[] {
  const q = query.trim().toLowerCase();
  return q ? people.filter((p) => p.name.toLowerCase().includes(q) || p.email.toLowerCase().includes(q)) : people;
}
