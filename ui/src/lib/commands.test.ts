import { describe, expect, it, vi } from 'vitest';
import { runCommand } from './commands';

describe('runCommand', () => {
  it('runs the matching handler', () => {
    const fn = vi.fn();
    expect(runCommand({ 'new-tab': fn }, 'new-tab')).toBe(true);
    expect(fn).toHaveBeenCalledOnce();
  });
  it('reports ids without a handler', () => {
    expect(runCommand({}, 'quick-launch')).toBe(false);
  });
});
