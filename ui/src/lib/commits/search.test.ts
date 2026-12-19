import { describe, expect, it } from 'vitest';
import { nextMatch } from './search';

describe('commit search', () => {
  const m = [2, 5, 9];
  it('goes to the next and previous match, wrapping around', () => {
    expect(nextMatch(m, null)).toBe(2);
    expect(nextMatch(m, null, true)).toBe(9);
    expect(nextMatch(m, 2)).toBe(5);
    expect(nextMatch(m, 3)).toBe(5);
    expect(nextMatch(m, 9)).toBe(2);
    expect(nextMatch(m, 5, true)).toBe(2);
    expect(nextMatch(m, 2, true)).toBe(9);
    expect(nextMatch([], 1)).toBeNull();
  });
});
