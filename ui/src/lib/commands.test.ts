import { describe, expect, it, vi } from 'vitest';
import menuRs from '../../../src-tauri/src/menu.rs?raw';
import { acceleratorOf, COMMANDS, commandForKey, runCommand, setShortcut, shortcutConflict } from './commands';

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

describe('custom shortcuts', () => {
  it('override, remove and restore defaults', () => {
    let s = setShortcut({}, 'sync', 'CmdOrCtrl+Shift+Y');
    expect(acceleratorOf('sync', s)).toBe('CmdOrCtrl+Shift+Y');
    s = setShortcut(s, 'fetch', '');
    expect(acceleratorOf('fetch', s)).toBeUndefined();
    const e = { code: 'KeyY', metaKey: false, ctrlKey: true, altKey: false, shiftKey: true };
    expect(commandForKey(e, false, s)?.id).toBe('sync');
    s = setShortcut(s, 'fetch', undefined);
    expect(s).toEqual({ sync: 'CmdOrCtrl+Shift+Y' });
  });

  it('take a shortcut away from the command that had it', () => {
    expect(shortcutConflict('sync', 'Shift+CmdOrCtrl+P', {})?.id).toBe('push');
    const s = setShortcut({}, 'sync', 'CmdOrCtrl+Shift+P');
    expect(s).toEqual({ sync: 'CmdOrCtrl+Shift+P', push: '' });
    expect(acceleratorOf('push', s)).toBeUndefined();
    // Giving push its shortcut back leaves sync with none, which is its default: no entries.
    expect(setShortcut(s, 'push', 'CmdOrCtrl+Shift+P')).toEqual({});
  });
});
