// Local Changes view options, remembered between launches.

const KEY = 'headspace.changesPrefs';

interface ChangesPrefs {
  /** List untracked (new, never added) files with the unstaged ones. */
  showUntracked: boolean;
}

const defaults: ChangesPrefs = { showUntracked: true };

function load(): ChangesPrefs {
  try {
    return { ...defaults, ...JSON.parse(localStorage.getItem(KEY) ?? '{}') };
  } catch {
    return { ...defaults };
  }
}

export const changesPrefs = $state<ChangesPrefs>(typeof localStorage === 'undefined' ? { ...defaults } : load());

export function setShowUntracked(on: boolean) {
  changesPrefs.showUntracked = on;
  localStorage.setItem(KEY, JSON.stringify(changesPrefs));
}
