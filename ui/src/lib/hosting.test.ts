import { describe, expect, it } from 'vitest';
import { commitUrl, filesBase, issuesBase, pullsUrl, serviceOfHost, siteName } from './hosting';
import type { HostedRemote } from './ipc';

const web = 'https://example.org/grp/app';
const remote = (service: HostedRemote['service']): HostedRemote => ({
  remote: 'origin',
  repo: { host: 'git.example.org', owner: 'grp', name: 'app' },
  webUrl: web,
  service,
  account: null,
});

describe('hosting pages', () => {
  it('follows each service\'s layout', () => {
    expect(commitUrl(web, 'abc', 'github')).toBe(`${web}/commit/abc`);
    expect(commitUrl(web, 'abc', 'gitlab')).toBe(`${web}/-/commit/abc`);
    expect(commitUrl(web, 'abc', 'bitbucket')).toBe(`${web}/commits/abc`);
    expect(issuesBase(web, 'gitlab')).toBe(`${web}/-/issues`);
    expect(filesBase(web, 'abc', 'bitbucket')).toBe(`${web}/src/abc`);
    expect(pullsUrl(remote('gitlab'))).toBe(`${web}/-/merge_requests`);
    expect(pullsUrl(remote('bitbucket'))).toBe(`${web}/pull-requests`);
  });

  it('names the site', () => {
    expect(siteName(remote('gitlab'))).toBe('GitLab');
    expect(siteName(remote(null))).toBe('git.example.org');
    expect(serviceOfHost('Bitbucket.org')).toBe('bitbucket');
    expect(serviceOfHost('example.org')).toBeNull();
  });
});
