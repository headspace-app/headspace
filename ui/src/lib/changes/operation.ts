// Words for the operation in progress.
import type { Operation } from '../ipc';

export function describeOperation(op: Operation, conflicts: number): { title: string; detail: string; abort: string } {
  const left =
    conflicts > 0 ? `${conflicts} conflicted ${conflicts === 1 ? 'file' : 'files'} to resolve.` : 'All conflicts are resolved.';
  switch (op.state) {
    case 'merge':
      return {
        title: `Merging “${op.theirs}” into “${op.ours}”`,
        detail: conflicts > 0 ? left : `${left} Commit to finish the merge.`,
        abort: 'Abort Merge',
      };
    case 'rebase': {
      const step = op.step ? ` (commit ${op.step[0]} of ${op.step[1]})` : '';
      if (op.editing && conflicts === 0) {
        return {
          title: `Rebasing “${op.theirs}”: stopped to edit${step}`,
          detail: 'Change files, stage them and Continue to amend this commit (or Continue to keep it as it is).',
          abort: 'Abort Rebase',
        };
      }
      return {
        title: `Rebasing “${op.theirs}” onto “${op.ours}”${step}`,
        detail: conflicts > 0 ? left : `${left} Continue to go on.`,
        abort: 'Abort Rebase',
      };
    }
    case 'cherry-pick':
      return { title: `Cherry-picking ${op.theirs}`, detail: conflicts > 0 ? left : `${left} Continue to commit it.`, abort: 'Abort Cherry-pick' };
    case 'revert':
      return { title: `Reverting ${op.theirs.replace(/^revert of /, '')}`, detail: conflicts > 0 ? left : `${left} Continue to commit it.`, abort: 'Abort Revert' };
    case 'am':
      return { title: 'Applying patches', detail: left, abort: 'Abort' };
    case 'bisect':
      return { title: 'Bisecting', detail: 'Finish with `git bisect reset` in a terminal.', abort: 'Abort' };
    default:
      return { title: `Operation in progress: ${op.state}`, detail: left, abort: 'Abort' };
  }
}

/** Card titles for the conflict panel: during a rebase "ours" is the branch rebased onto. */
export function sideLabels(op: Operation | null): { ours: string; theirs: string } {
  if (!op) return { ours: 'Ours', theirs: 'Theirs' };
  return op.state === 'rebase'
    ? { ours: `Upstream: ${op.ours}`, theirs: `Your commit: ${op.theirs}` }
    : { ours: `Current: ${op.ours}`, theirs: `Incoming: ${op.theirs}` };
}

/** Lines of a file with conflict markers, tagged by region for highlighting. */
export type MarkedLine = { text: string; region: 'plain' | 'marker' | 'ours' | 'base' | 'theirs' };

export function markConflicts(text: string): MarkedLine[] {
  let region: MarkedLine['region'] = 'plain';
  return text.split('\n').map((line) => {
    if (line.startsWith('<<<<<<<')) {
      region = 'ours';
      return { text: line, region: 'marker' };
    }
    if (line.startsWith('|||||||') && region === 'ours') {
      region = 'base';
      return { text: line, region: 'marker' };
    }
    if (line.startsWith('=======') && (region === 'ours' || region === 'base')) {
      region = 'theirs';
      return { text: line, region: 'marker' };
    }
    if (line.startsWith('>>>>>>>') && region === 'theirs') {
      region = 'plain';
      return { text: line, region: 'marker' };
    }
    return { text: line, region };
  });
}

export const hasConflictMarkers = (text: string) => /^<<<<<<< /m.test(text) && /^>>>>>>> /m.test(text);
