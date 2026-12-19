import { describe, expect, it } from 'vitest';
import type { Contributor } from '../ipc';
import { barHeights, filterPeople, totalWeeks } from './activity';

const p = (name: string, email: string, weeks: number[]): Contributor => ({ name, email, commits: 1, first: 0, last: 0, weeks });

describe('contributors', () => {
  const people = [p('Ann', 'ann@x.org', [1, 0, 2]), p('Bob', 'bob@y.org', [0, 0, 2])];
  it('adds up weekly activity', () => {
    expect(totalWeeks(people)).toEqual([1, 0, 4]);
    expect(totalWeeks([])).toEqual([]);
  });
  it('scales bars', () => {
    expect(barHeights([0, 50, 100, 1])).toEqual([0, 0.5, 1, 0.06]);
    expect(barHeights([0, 0])).toEqual([0, 0]);
  });
  it('filters by name or email', () => {
    expect(filterPeople(people, 'BOB').map((x) => x.name)).toEqual(['Bob']);
    expect(filterPeople(people, 'x.org').map((x) => x.name)).toEqual(['Ann']);
    expect(filterPeople(people, ' ')).toHaveLength(2);
  });
});
