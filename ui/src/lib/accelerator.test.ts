import { describe, expect, it } from 'vitest';
import { displayAccelerator, matchesAccelerator, primaryModifier, withShortcut } from './accelerator';
import { detectPlatform } from './platform';

const key = (code: string, mods: Partial<Record<'metaKey' | 'ctrlKey' | 'altKey' | 'shiftKey', boolean>> = {}) => ({
  code,
  metaKey: false,
  ctrlKey: false,
  altKey: false,
  shiftKey: false,
  ...mods,
});

describe('displayAccelerator', () => {
  it('uses symbols on macOS', () => {
    expect(displayAccelerator('CmdOrCtrl+Shift+P', true)).toBe('⇧⌘P');
    expect(displayAccelerator('CmdOrCtrl+Alt+T', true)).toBe('⌥⌘T');
    expect(displayAccelerator('CmdOrCtrl+Enter', true)).toBe('⌘↩');
    expect(displayAccelerator('CmdOrCtrl+,', true)).toBe('⌘,');
  });
  it('spells modifiers out elsewhere', () => {
    expect(displayAccelerator('CmdOrCtrl+Shift+P', false)).toBe('Ctrl+Shift+P');
    expect(displayAccelerator('CmdOrCtrl+Alt+T', false)).toBe('Ctrl+Alt+T');
    expect(displayAccelerator('CmdOrCtrl+Enter', false)).toBe('Ctrl+Enter');
    expect(displayAccelerator(null, false)).toBe('');
  });
  it('adds the shortcut to a label', () => {
    expect(withShortcut('Close Tab', 'CmdOrCtrl+W', true)).toBe('Close Tab (⌘W)');
    expect(withShortcut('Close Tab', 'CmdOrCtrl+W', false)).toBe('Close Tab (Ctrl+W)');
    expect(withShortcut('Sync', null, false)).toBe('Sync');
  });
});

describe('matchesAccelerator', () => {
  it('matches Ctrl off macOS and ⌘ on macOS', () => {
    expect(matchesAccelerator('CmdOrCtrl+Shift+P', key('KeyP', { ctrlKey: true, shiftKey: true }), false)).toBe(true);
    expect(matchesAccelerator('CmdOrCtrl+Shift+P', key('KeyP', { ctrlKey: true, shiftKey: true }), true)).toBe(false);
    expect(matchesAccelerator('CmdOrCtrl+Shift+P', key('KeyP', { metaKey: true, shiftKey: true }), true)).toBe(true);
  });
  it('needs exactly the modifiers', () => {
    expect(matchesAccelerator('CmdOrCtrl+P', key('KeyP', { ctrlKey: true, shiftKey: true }), false)).toBe(false);
    expect(matchesAccelerator('CmdOrCtrl+,', key('Comma', { ctrlKey: true }), false)).toBe(true);
    expect(matchesAccelerator('CmdOrCtrl+P', key('ShiftLeft', { ctrlKey: true }), false)).toBe(false);
  });
  it('knows the primary modifier', () => {
    expect(primaryModifier({ metaKey: true, ctrlKey: false }, true)).toBe(true);
    expect(primaryModifier({ metaKey: true, ctrlKey: false }, false)).toBe(false);
    expect(primaryModifier({ metaKey: false, ctrlKey: true }, false)).toBe(true);
  });
});

describe('detectPlatform', () => {
  it('reads the webview user agent', () => {
    expect(detectPlatform('Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15')).toBe('mac');
    expect(detectPlatform('Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Edg/120')).toBe('windows');
    expect(detectPlatform('Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/605.1.15')).toBe('linux');
  });
});
