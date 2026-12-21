import { describe, expect, it } from 'vitest';
import type { Check, HostedRemote, PullSummary } from '../ipc';
import { checkoutTarget, checksSummary, groupThreads, humanize, linkify, pullHead, reviewSummary } from './pulls';

const remote = (name: string, owner: string, repo = 'app', host = 'github.com'): HostedRemote => ({
  remote: name,
  repo: { host, owner, name: repo },
  webUrl: `https://${host}/${owner}/${repo}`,
  service: 'github',
  account: null,
});

const pull = (headRepo: string | null): PullSummary => ({
  number: 12,
  title: 'T',
  state: 'open',
  draft: false,
  author: 'ann',
  created: 0,
  updated: 0,
  headRef: 'feature',
  headRepo,
  headSha: 'abc',
  baseRef: 'main',
  url: '',
  labels: [],
  reviewers: [],
});

describe('pull requests', () => {
  const origin = remote('origin', 'me');
  const upstream = remote('upstream', 'Team');

  it('checks out same-repository pull requests as their branch, others as pr-N', () => {
    expect(checkoutTarget(pull('team/app'), upstream)).toEqual({ head: 'feature', branch: 'feature' });
    expect(checkoutTarget(pull('me/app'), upstream)).toEqual({ head: null, branch: 'pr-12' });
    expect(checkoutTarget(pull(null), upstream)).toEqual({ head: null, branch: 'pr-12' });
  });

  it('works out the head to create a pull request from', () => {
    const all = [origin, upstream];
    expect(pullHead('origin/feature/x', all, origin)).toBe('feature/x');
    expect(pullHead('origin/feature/x', all, upstream)).toBe('me:feature/x');
    expect(pullHead(null, all, origin)).toBeNull();
    expect(pullHead('gitlab/feature', all, origin)).toBeNull();
    expect(pullHead('origin/f', [origin, remote('ghe', 'me', 'app', 'git.corp')], remote('ghe', 'me', 'app', 'git.corp'))).toBeNull();
  });

  it('humanizes branch names', () => {
    expect(humanize('fix-login_page')).toBe('Fix login page');
    expect(humanize('-')).toBe('-');
  });

  it('summarizes checks and reviews', () => {
    const c = (state: Check['state']): Check => ({ name: state, state, detail: null, url: null });
    expect(checksSummary([])).toEqual({ state: 'none', text: 'No checks' });
    expect(checksSummary([c('success'), c('skipped')])).toEqual({ state: 'success', text: '2 passed' });
    expect(checksSummary([c('success'), c('pending')]).state).toBe('pending');
    expect(checksSummary([c('failure'), c('pending'), c('success')]).text).toBe('1 failing, 1 pending, 1 passed');
    const r = reviewSummary([
      { author: 'a', state: 'APPROVED', time: 0 },
      { author: 'b', state: 'CHANGES_REQUESTED', time: 0 },
    ]);
    expect(r).toEqual({ approved: ['a'], changes: ['b'], commented: [] });
  });

  it('links URLs and issue numbers', () => {
    const web = 'https://github.com/o/r';
    expect(linkify('Fix #12 (see #3).', `${web}/issues`)).toEqual([
      { text: 'Fix ' },
      { text: '#12', url: `${web}/issues/12` },
      { text: ' (see ' },
      { text: '#3', url: `${web}/issues/3` },
      { text: ').' },
    ]);
    expect(linkify('(#4)', `${web}/issues`)[1]).toEqual({ text: '#4', url: `${web}/issues/4` });
    expect(linkify('Docs: https://example.com/a?b=1.', null)).toEqual([
      { text: 'Docs: ' },
      { text: 'https://example.com/a?b=1', url: 'https://example.com/a?b=1' },
      { text: '.' },
    ]);
    expect(linkify('a#1 and #2', null)).toEqual([{ text: 'a#1 and #2' }]);
    expect(linkify('a#1', `${web}/issues`)).toEqual([{ text: 'a#1' }]);
    expect(linkify('', `${web}/issues`)).toEqual([]);
  });
});

describe('groupThreads', () => {
  it('keeps each thread together, in the order threads started', () => {
    const c = (id: number, thread: string) => ({ id, thread });
    expect(groupThreads([c(1, 'a'), c(2, 'b'), c(3, 'a'), c(4, 'd9')])).toEqual([[c(1, 'a'), c(3, 'a')], [c(2, 'b')], [c(4, 'd9')]]);
    expect(groupThreads([])).toEqual([]);
  });
});
