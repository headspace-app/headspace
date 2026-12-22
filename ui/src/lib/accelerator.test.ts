import { describe, expect, it } from 'vitest';
import { acceleratorFromEvent, displayAccelerator, matchesAccelerator, primaryModifier, validAccelerator, withShortcut } from './accelerator';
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
  it('goes by the letter the layout types, and ignores AltGr', () => {
    // French AZERTY: the key where W is on a US keyboard types Z.
    const azertyZ = { ...key('KeyW', { ctrlKey: true }), key: 'z' };
    expect(matchesAccelerator('CmdOrCtrl+Z', azertyZ, false)).toBe(true);
    expect(matchesAccelerator('CmdOrCtrl+W', azertyZ, false)).toBe(false);
    // A non-Latin layout falls back to the physical key.
    expect(matchesAccelerator('CmdOrCtrl+W', { ...key('KeyW', { ctrlKey: true }), key: 'ц' }, false)).toBe(true);
    // Polish AltGr+S types ś (reported as Ctrl+Alt+S).
    const altGr = { ...key('KeyS', { ctrlKey: true, altKey: true }), key: 'ś', getModifierState: (k: string) => k === 'AltGraph' };
    expect(matchesAccelerator('CmdOrCtrl+Alt+S', altGr, false)).toBe(false);
    expect(acceleratorFromEvent(altGr, false)).toBeNull();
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

describe('acceleratorFromEvent', () => {
  it('records shortcuts the platform way', () => {
    expect(acceleratorFromEvent(key('KeyK', { metaKey: true, shiftKey: true }), true)).toBe('CmdOrCtrl+Shift+K');
    expect(acceleratorFromEvent(key('KeyK', { ctrlKey: true, shiftKey: true }), false)).toBe('CmdOrCtrl+Shift+K');
    expect(acceleratorFromEvent(key('ArrowUp', { ctrlKey: true, altKey: true }), true)).toBe('Ctrl+Alt+Up');
    expect(acceleratorFromEvent(key('F5'), false)).toBe('F5');
  });

  it('round-trips with matching', () => {
    const e = key('Digit3', { metaKey: true, altKey: true });
    expect(matchesAccelerator(acceleratorFromEvent(e, true), e, true)).toBe(true);
  });

  it('needs a modifier and a real key', () => {
    expect(acceleratorFromEvent(key('KeyK'), true)).toBeNull();
    expect(acceleratorFromEvent(key('KeyK', { shiftKey: true }), true)).toBeNull();
    expect(acceleratorFromEvent(key('ShiftLeft', { shiftKey: true, metaKey: true }), true)).toBeNull();
  });
});

describe('validAccelerator', () => {
  it('accepts what can be recorded', () => {
    for (const a of ['CmdOrCtrl+Shift+O', 'Alt+Up', 'F5', 'Shift+F2', 'Ctrl+Super+K', 'CmdOrCtrl+,']) expect(validAccelerator(a), a).toBe(true);
  });
  it('refuses the rest', () => {
    for (const a of ['', 'O', 'Shift+O', 'Hyper+K', 'CmdOrCtrl+CmdOrCtrl+K', 'CmdOrCtrl+Escape', 'CmdOrCtrl+']) expect(validAccelerator(a), a).toBe(false);
  });
});
