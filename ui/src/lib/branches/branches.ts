// Rows for the Branches view.
import type { BranchRef, LastCommit, Refs } from '../ipc';

/** Branches without commits for this long are marked stale. */
export const STALE_DAYS = 90;

export interface BranchRow {
  key: string;
  kind: 'local' | 'remote';
  name: string;
  oid: string;
  last: LastCommit | null;
  local?: BranchRef;
  remote?: { remote: string; name: string; fullName: string };
}

export type BranchSort = 'recent' | 'name';

export function branchRows(refs: Refs | null, filter: string, sort: BranchSort): { local: BranchRow[]; remote: BranchRow[] } {
  const q = filter.trim().toLowerCase();
  const keep = (name: string) => !q || name.toLowerCase().includes(q);
  const local: BranchRow[] = (refs?.branches ?? [])
    .filter((b) => keep(b.name))
    .map((b) => ({ key: `l:${b.name}`, kind: 'local', name: b.name, oid: b.oid, last: b.last, local: b }));
  const remote: BranchRow[] = (refs?.remotes ?? []).flatMap((r) =>
    r.branches
      .filter((b) => keep(b.fullName))
      .map((b) => ({
        key: `r:${b.fullName}`,
        kind: 'remote' as const,
        name: b.fullName,
        oid: b.oid,
        last: b.last,
        remote: { remote: r.name, name: b.name, fullName: b.fullName },
      })),
  );
  // Refs arrive in natural name order already; only recency needs sorting.
  if (sort === 'recent') {
    const recent = (a: BranchRow, b: BranchRow) => (b.last?.time ?? 0) - (a.last?.time ?? 0) || a.name.localeCompare(b.name);
    local.sort(recent);
    remote.sort(recent);
  }
  return { local, remote };
}

export function isStale(last: LastCommit | null, now = Date.now() / 1000): boolean {
  return !!last && now - last.time > STALE_DAYS * 86400;
}
