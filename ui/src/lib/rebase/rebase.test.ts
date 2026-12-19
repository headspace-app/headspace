import { describe, expect, it } from 'vitest';
import type { PlanCommit, RebasePlan } from '../ipc';
import { initialRows, moveRow, rebaseProblem, resultSummary, toSteps, unchanged } from './rebase';

const c = (oid: string, message = `${oid} subject`): PlanCommit => ({
  oid,
  summary: message.split('\n')[0],
  message,
  authorName: 'A',
  authorEmail: 'a@x',
  time: 0,
});
const plan: RebasePlan = { branch: 'main', onto: 'base', commits: [c('a'), c('b'), c('c')] };

describe('interactive rebase rows', () => {
  it('lists newest first and starts unchanged', () => {
    const rows = initialRows(plan);
    expect(rows.map((r) => r.commit.oid)).toEqual(['c', 'b', 'a']);
    expect(unchanged(rows, plan)).toBe(true);
    expect(toSteps(rows).map((s) => s.oid)).toEqual(['a', 'b', 'c']);
  });

  it('moves rows', () => {
    const rows = moveRow(initialRows(plan), 0, 2);
    expect(rows.map((r) => r.commit.oid)).toEqual(['b', 'a', 'c']);
    expect(unchanged(rows, plan)).toBe(false);
    expect(moveRow(rows, 0, 9)).toBe(rows);
  });

  it('turns rows into steps', () => {
    const rows = initialRows(plan);
    rows[0].action = 'reword';
    rows[0].message = '  New message  ';
    rows[1].action = 'fixup';
    rows[2].action = 'pick';
    expect(toSteps(rows)).toEqual([
      { oid: 'a', action: 'pick', message: null },
      { oid: 'b', action: 'fixup', message: null },
      { oid: 'c', action: 'reword', message: 'New message' },
    ]);
    expect(resultSummary(rows)).toBe('3 commits → 2 commits');
  });

  it('treats a reword with the same message as a pick', () => {
    const rows = initialRows(plan);
    rows[0].action = 'reword';
    expect(toSteps(rows)[2].action).toBe('pick');
    expect(unchanged(rows, plan)).toBe(true);
  });

  it('finds problems', () => {
    const rows = initialRows(plan);
    rows[2].action = 'squash';
    expect(rebaseProblem(rows)).toMatch(/a subject/);
    rows[2].action = 'drop';
    rows[1].action = 'fixup';
    expect(rebaseProblem(rows)).toMatch(/b subject/);
    rows[1].action = 'reword';
    rows[1].message = ' ';
    expect(rebaseProblem(rows)).toMatch(/Enter a message/);
    rows[1].message = 'ok';
    expect(rebaseProblem(rows)).toBeNull();
  });
});
