// How changed files are listed (Local Changes and commit details): a flat list or a folder
// tree, remembered between launches.

const KEY = 'headspace.fileListMode';

export type FileListMode = 'tree' | 'list';

const load = (): FileListMode => (typeof localStorage !== 'undefined' && localStorage.getItem(KEY) === 'tree' ? 'tree' : 'list');

let mode = $state<FileListMode>(load());

export const fileListPrefs = {
  get mode() {
    return mode;
  },
  set mode(m: FileListMode) {
    mode = m;
    localStorage.setItem(KEY, m);
  },
};
