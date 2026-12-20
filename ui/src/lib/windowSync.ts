// Each window follows the settings, diff options and accounts changed in other windows.
import { accounts } from './accounts/accounts.svelte';
import { diffPrefs, type DiffPrefs } from './diff/prefs.svelte';
import { settings, type Settings } from './settings.svelte';
import { follow } from './sync';

/** Start following (once per window); returns a function that stops. */
export function followOtherWindows(): () => void {
  const stops = [
    follow<Settings>('settings', (v) => (settings.current = v)),
    follow<DiffPrefs>('diff-prefs', (v) => Object.assign(diffPrefs, v)),
    follow<null>('accounts', () => {
      if (accounts.loaded) void accounts.refresh().catch(() => {});
      accounts.version++;
    }),
  ];
  return () => stops.forEach((s) => s());
}
