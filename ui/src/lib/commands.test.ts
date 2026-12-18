import { describe, expect, it, vi } from 'vitest';
import menuRs from '../../../src-tauri/src/menu.rs?raw';
import { COMMANDS, commandForKey, runCommand } from './commands';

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

describe('menus', () => {
  it('match the native macOS menu', () => {
    const native = new Map<string, string | undefined>();
    for (const m of menuRs.matchAll(/\(\s*"([a-z-]+)",\s*"([^"]+)",\s*(?:Some\("([^"]+)"\)|None),?\s*\)/g)) {
      native.set(m[1], m[3]);
    }
    const settings = /with_id\("settings"[^)]*\)\s*\.accelerator\("([^"]+)"\)/.exec(menuRs);
    native.set('settings', settings?.[1]);
    expect(native.size).toBeGreaterThan(10);
    expect(new Map(COMMANDS.map((c) => [c.id, c.accelerator]))).toEqual(native);
  });
  it('have unique shortcuts', () => {
    const accels = COMMANDS.flatMap((c) => (c.accelerator ? [c.accelerator] : []));
    expect(new Set(accels).size).toBe(accels.length);
  });
  it('find the command for a key press', () => {
    const e = { code: 'KeyP', metaKey: false, ctrlKey: true, altKey: false, shiftKey: true };
    expect(commandForKey(e, false)?.id).toBe('push');
    expect(commandForKey(e, true)).toBeUndefined();
  });
});
