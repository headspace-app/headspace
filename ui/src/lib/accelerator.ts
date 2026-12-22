// Keyboard shortcuts as menu accelerators (`CmdOrCtrl+Shift+O`): shown the platform's way
// (⇧⌘O on macOS, Ctrl+Shift+O elsewhere) and matched against key presses (Windows and Linux
// have no menu bar to do it). Pure functions; `mac` picks the platform for tests.
import { isMac } from './platform';

type Keys = Pick<KeyboardEvent, 'code' | 'metaKey' | 'ctrlKey' | 'altKey' | 'shiftKey'> &
  Partial<Pick<KeyboardEvent, 'key' | 'getModifierState'>>;

const CODE_KEYS: Record<string, string> = {
  Enter: 'Enter',
  NumpadEnter: 'Enter',
  Backspace: 'Backspace',
  Delete: 'Delete',
  Tab: 'Tab',
  Space: 'Space',
  ArrowLeft: 'Left',
  ArrowRight: 'Right',
  ArrowUp: 'Up',
  ArrowDown: 'Down',
  Equal: '=',
  Minus: '-',
  BracketLeft: '[',
  BracketRight: ']',
  Comma: ',',
  Period: '.',
  Slash: '/',
  Backslash: '\\',
  Semicolon: ';',
  Quote: "'",
  Backquote: '`',
};

/**
 * The key part of an accelerator for a key press, or null. Letters are the letter the
 * layout types (Ctrl+Z is undo on a French keyboard too, where that key is where W is on a
 * US one); other keys, and letters of non-Latin layouts, go by the physical key.
 */
function keyOf(e: Keys): string | null {
  if (e.key && /^[a-z]$/i.test(e.key)) return e.key.toUpperCase();
  const code = e.code;
  if (/^Key[A-Z]$/.test(code)) return code.slice(3);
  if (/^Digit[0-9]$/.test(code)) return code.slice(5);
  if (/^F([1-9]|1[0-9]|2[0-4])$/.test(code)) return code;
  return CODE_KEYS[code] ?? null;
}

interface Parsed {
  cmd: boolean;
  ctrl: boolean;
  alt: boolean;
  shift: boolean;
  key: string;
}

/** `CmdOrCtrl` is ⌘ on macOS and Ctrl elsewhere. */
function parse(accel: string, mac: boolean): Parsed {
  const parts = accel.split('+');
  const plusKey = accel.endsWith('++');
  const key = plusKey ? '+' : parts[parts.length - 1];
  const mods = new Set(parts.slice(0, plusKey ? -2 : -1).map((m) => m.toLowerCase()));
  const either = mods.has('cmdorctrl') || mods.has('commandorcontrol');
  const meta = mods.has('cmd') || mods.has('command') || mods.has('super') || mods.has('meta');
  const ctrl = mods.has('ctrl') || mods.has('control');
  return {
    cmd: meta || (either && mac),
    ctrl: ctrl || (either && !mac),
    alt: mods.has('alt') || mods.has('option'),
    shift: mods.has('shift'),
    key,
  };
}

const GLYPHS: Record<string, string> = { Enter: '↩', Backspace: '⌫', Delete: '⌦', Tab: '⇥', Left: '←', Right: '→', Up: '↑', Down: '↓' };
const WORDS: Record<string, string> = { Left: '←', Right: '→', Up: '↑', Down: '↓' };

/** `CmdOrCtrl+Shift+O` → `⇧⌘O` on macOS (in menu order ⌃⌥⇧⌘), `Ctrl+Shift+O` elsewhere. */
export function displayAccelerator(accel: string | null | undefined, mac = isMac): string {
  if (!accel) return '';
  const p = parse(accel, mac);
  if (!mac) {
    const mods = [p.ctrl && 'Ctrl', p.alt && 'Alt', p.shift && 'Shift', p.cmd && 'Super'].filter(Boolean);
    const key = WORDS[p.key] ?? (p.key.length === 1 ? p.key.toUpperCase() : p.key);
    return [...mods, key].join('+');
  }
  let out = '';
  if (p.ctrl) out += '⌃';
  if (p.alt) out += '⌥';
  if (p.shift) out += '⇧';
  if (p.cmd) out += '⌘';
  return out + (GLYPHS[p.key] ?? p.key.toUpperCase());
}

/** `Close Tab (⌘W)`: a tooltip with the shortcut. */
export function withShortcut(label: string, accel: string | null | undefined, mac = isMac): string {
  return accel ? `${label} (${displayAccelerator(accel, mac)})` : label;
}

/** Whether a key press is this shortcut (exactly these modifiers). */
export function matchesAccelerator(accel: string | null | undefined, e: Keys, mac = isMac): boolean {
  if (!accel) return false;
  // AltGr (reported as Ctrl+Alt on Windows) types characters such as @, € or ś: not a shortcut.
  if (e.getModifierState?.('AltGraph')) return false;
  const key = keyOf(e);
  if (!key) return false;
  const p = parse(accel, mac);
  return (
    p.key.toUpperCase() === key.toUpperCase() &&
    p.cmd === e.metaKey &&
    p.ctrl === e.ctrlKey &&
    p.alt === e.altKey &&
    p.shift === e.shiftKey
  );
}

/** The platform's main modifier is held (⌘ on macOS, Ctrl elsewhere). */
export function primaryModifier(e: Pick<KeyboardEvent, 'metaKey' | 'ctrlKey'>, mac = isMac): boolean {
  return mac ? e.metaKey : e.ctrlKey;
}

/**
 * The accelerator for a key press, for recording a shortcut: `CmdOrCtrl` for the platform's
 * main modifier (⌘ on macOS, Ctrl elsewhere). Null while only modifiers are held, or for a
 * key without a modifier (function keys may stand alone).
 */
export function acceleratorFromEvent(e: Keys, mac = isMac): string | null {
  if (e.getModifierState?.('AltGraph')) return null;
  const key = keyOf(e);
  if (!key) return null;
  const main = mac ? e.metaKey : e.ctrlKey;
  const other = mac ? e.ctrlKey : e.metaKey;
  const mods = [main && 'CmdOrCtrl', other && (mac ? 'Ctrl' : 'Super'), e.altKey && 'Alt', e.shiftKey && 'Shift'].filter(Boolean);
  // Shift alone changes what a key types; it isn't a shortcut.
  const real = main || other || e.altKey;
  if (!real && !/^F\d+$/.test(key)) return null;
  return [...mods, key].join('+');
}

const MODIFIERS = new Set(['cmdorctrl', 'commandorcontrol', 'cmd', 'command', 'super', 'meta', 'ctrl', 'control', 'alt', 'option', 'shift']);
const KEYS = new Set(Object.values(CODE_KEYS));

/**
 * Whether `accel` is a shortcut Headspace can record and match: known modifiers, then one
 * key (a letter, digit, F-key, or one of the keys above), with a modifier other than Shift
 * unless it is an F-key. For checking imported shortcuts.
 */
export function validAccelerator(accel: string): boolean {
  if (!accel || accel.length > 64) return false;
  const parts = accel.split('+');
  const key = parts.pop()!;
  const mods = parts.map((m) => m.toLowerCase());
  if (!mods.every((m) => MODIFIERS.has(m)) || new Set(mods).size !== mods.length) return false;
  const fkey = /^F([1-9]|1[0-9]|2[0-4])$/.test(key);
  if (!(/^[A-Z0-9]$/.test(key) || fkey || KEYS.has(key))) return false;
  return fkey || mods.some((m) => m !== 'shift');
}
