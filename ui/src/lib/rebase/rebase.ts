// Interactive rebase, as edited in the dialog: rows newest first (like the commit list),
// each with an action, turned into git's steps (oldest first) when started.
import type { PlanCommit, RebaseAction, RebasePlan, RebaseStep } from '../ipc';

export interface RebaseRow {
  commit: PlanCommit;
  action: RebaseAction;
  /** The message to use when the action is `reword`. */
  message: string;
}

export const ACTIONS: { value: RebaseAction; label: string; hint: string }[] = [
  { value: 'pick', label: 'Pick', hint: 'Keep the commit' },
  { value: 'reword', label: 'Reword', hint: 'Keep it with a new message' },
  { value: 'edit', label: 'Edit', hint: 'Stop after it to change its files' },
  { value: 'squash', label: 'Squash', hint: 'Meld into the commit below, combining the messages' },
  { value: 'fixup', label: 'Fixup', hint: 'Meld into the commit below, keeping its message' },
  { value: 'drop', label: 'Drop', hint: 'Remove the commit' },
];

/** Newest first, everything picked. */
export function initialRows(plan: RebasePlan): RebaseRow[] {
  return [...plan.commits].reverse().map((commit) => ({ commit, action: 'pick', message: commit.message }));
}

/** Move the row at `from` to `to` (both indices in the current order). */
export function moveRow(rows: RebaseRow[], from: number, to: number): RebaseRow[] {
  if (from === to || from < 0 || to < 0 || from >= rows.length || to >= rows.length) return rows;
  const out = [...rows];
  const [row] = out.splice(from, 1);
  out.splice(to, 0, row);
  return out;
}

/** Git's steps, oldest first. A reword without a changed message is a pick. */
export function toSteps(rows: RebaseRow[]): RebaseStep[] {
  return [...rows].reverse().map((r) => {
    const reword = r.action === 'reword' && r.message.trim() !== r.commit.message.trim();
    return {
      oid: r.commit.oid,
      action: r.action === 'reword' && !reword ? 'pick' : r.action,
      message: reword ? r.message.trim() : null,
    };
  });
}

/** Why the rebase can't start as edited, or null. */
export function rebaseProblem(rows: RebaseRow[]): string | null {
  const oldestKept = [...rows].reverse().find((r) => r.action !== 'drop');
  if (oldestKept && (oldestKept.action === 'squash' || oldestKept.action === 'fixup')) {
    return `“${oldestKept.commit.summary}” can't be melded: there is no kept commit below it.`;
  }
  const empty = rows.find((r) => r.action === 'reword' && !r.message.trim());
  if (empty) return `Enter a message for “${empty.commit.summary}”.`;
  return null;
}

/** Whether running it would change nothing. */
export function unchanged(rows: RebaseRow[], plan: RebasePlan): boolean {
  const steps = toSteps(rows);
  return steps.every((s, i) => s.action === 'pick' && s.oid === plan.commits[i]?.oid);
}

/** "4 commits → 2 commits". */
export function resultSummary(rows: RebaseRow[]): string {
  const kept = rows.filter((r) => r.action !== 'drop' && r.action !== 'squash' && r.action !== 'fixup').length;
  const n = (k: number) => `${k} ${k === 1 ? 'commit' : 'commits'}`;
  return `${n(rows.length)} → ${n(kept)}`;
}
