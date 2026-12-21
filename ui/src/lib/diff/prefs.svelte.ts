// Diff viewer options, shared by every diff and remembered between launches.
import { broadcast } from '../sync';

export interface DiffPrefs {
  split: boolean;
  wrap: boolean;
  ignoreWhitespace: boolean;
  /** Unchanged lines around changes; null = entire file. */
  context: number | null;
  /** How an image's old and new versions are compared. */
  imageMode: ImageMode;
}

export type ImageMode = 'side' | 'swipe' | 'onion';

const KEY = 'headspace.diffPrefs';
const defaults: DiffPrefs = { split: false, wrap: false, ignoreWhitespace: false, context: 3, imageMode: 'side' };

function load(): DiffPrefs {
  try {
    return { ...defaults, ...JSON.parse(localStorage.getItem(KEY) ?? '{}') };
  } catch {
    return { ...defaults };
  }
}

export const diffPrefs = $state<DiffPrefs>(typeof localStorage === 'undefined' ? { ...defaults } : load());

export function saveDiffPrefs() {
  localStorage.setItem(KEY, JSON.stringify(diffPrefs));
  broadcast('diff-prefs', $state.snapshot(diffPrefs));
}

/** Context steps for the fewer/more buttons. */
export const CONTEXT_STEPS = [0, 1, 3, 6, 12, 25, 50];

export function stepContext(current: number | null, dir: 1 | -1): number | null {
  if (current === null) return dir > 0 ? null : CONTEXT_STEPS[CONTEXT_STEPS.length - 1];
  const i = CONTEXT_STEPS.findIndex((s) => s >= current);
  const at = i < 0 ? CONTEXT_STEPS.length - 1 : i;
  const next = at + dir;
  if (next >= CONTEXT_STEPS.length) return null;
  return CONTEXT_STEPS[Math.max(0, next)];
}
