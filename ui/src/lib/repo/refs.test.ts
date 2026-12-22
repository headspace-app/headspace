import { describe, expect, it } from 'vitest';
import { blockedByLocalChanges, refCaseClash, refNameProblem, splitRemoteBranch } from './refs';

describe('refs', () => {
  it('splits remote branch names by the longest remote', () => {
    const remotes = [{ name: 'origin' }, { name: 'origin/mirror' }];
    expect(splitRemoteBranch('origin/feature/x', remotes)).toEqual({ remote: 'origin', branch: 'feature/x' });
    expect(splitRemoteBranch('origin/mirror/main', remotes)).toEqual({ remote: 'origin/mirror', branch: 'main' });
    expect(splitRemoteBranch('upstream/main', remotes)).toBeNull();
  });
  it('checks names', () => {
    expect(refNameProblem('feature/login')).toBeNull();
    expect(refNameProblem('v1.2.0')).toBeNull();
    expect(refNameProblem('my branch')).toMatch(/spaces/);
    expect(refNameProblem('-x')).toMatch(/start/);
    for (const bad of ['a..b', 'a~1', 'x.lock', 'a/', '/a', 'a//b', 'a:b', '@']) expect(refNameProblem(bad), bad).not.toBeNull();
  });
  it('recognizes refusals a stash can fix', () => {
    expect(blockedByLocalChanges('error: Your local changes to the following files would be overwritten by checkout:')).toBe(true);
    expect(blockedByLocalChanges("fatal: invalid reference: nope")).toBe(false);
  });
});

describe('refCaseClash', () => {
  const existing = ['main', 'Feature/login', 'release/1.0'];
  it('finds names and folders that differ only in case', () => {
    expect(refCaseClash('MAIN', existing)).toMatch(/“main” exists/);
    expect(refCaseClash('feature/signup', existing)).toMatch(/folder “Feature”/);
    expect(refCaseClash('Feature/signup', existing)).toBeNull();
    expect(refCaseClash('release', existing)).toBeNull();
    expect(refCaseClash('main', existing)).toBeNull();
    // Renaming a branch to another case of itself is fine.
    expect(refCaseClash('Main', existing, 'main')).toBeNull();
  });
});
