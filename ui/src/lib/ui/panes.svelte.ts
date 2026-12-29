// Pane sizes, remembered between launches.

const KEY = 'headspace.panes';

interface Panes {
  sidebar: number;
  /** Height of the commit list above the details. */
  commitList: number;
  /** Width of the commit list beside the details. */
  commitListWidth: number;
  /** Height of the commit info over its diff (details on the right). */
  commitInfoHeight: number;
  /** Width of the commit info next to its diff (details below). */
  commitInfo: number;
  /** Width of file lists next to diffs. */
  fileList: number;
  /** Width of the Local Changes column (file lists and commit box). */
  changesList: number;
  /** Share of the Local Changes column given to unstaged files (0–1). */
  unstagedShare: number;
  /** Width of the pull request list. */
  pullList: number;
}

const defaults: Panes = { sidebar: 228, commitList: 400, commitListWidth: 372, commitInfoHeight: 330, commitInfo: 420, fileList: 300, changesList: 340, unstagedShare: 0.5, pullList: 380 };

function load(): Panes {
  try {
    return { ...defaults, ...JSON.parse(localStorage.getItem(KEY) ?? '{}') };
  } catch {
    return { ...defaults };
  }
}

export const panes = $state<Panes>(typeof localStorage === 'undefined' ? { ...defaults } : load());

let timer: ReturnType<typeof setTimeout> | undefined;
export function setPane(key: keyof Panes, size: number) {
  panes[key] = size;
  clearTimeout(timer);
  timer = setTimeout(() => localStorage.setItem(KEY, JSON.stringify(panes)), 300);
}
