import { describe, expect, it } from 'vitest';
import { stepContext } from './prefs.svelte';

describe('stepContext', () => {
  it('steps through context sizes up to the entire file', () => {
    expect(stepContext(3, 1)).toBe(6);
    expect(stepContext(3, -1)).toBe(1);
    expect(stepContext(0, -1)).toBe(0);
    expect(stepContext(50, 1)).toBe(null);
    expect(stepContext(null, -1)).toBe(50);
    expect(stepContext(null, 1)).toBe(null);
    expect(stepContext(4, 1)).toBe(12);
  });
});
