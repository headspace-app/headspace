// The hosting services' names and web pages: GitHub, GitLab and Bitbucket lay out their
// repository pages differently.
import type { HostedRemote, Service } from './ipc';

export const SERVICES: Service[] = ['github', 'gitlab', 'bitbucket'];

export function serviceName(s: Service | null | undefined): string {
  switch (s) {
    case 'gitlab':
      return 'GitLab';
    case 'bitbucket':
      return 'Bitbucket';
    case 'github':
      return 'GitHub';
    default:
      return 'the server';
  }
}

/** "GitLab", or the host when the service isn't known (for "Open on …"). */
export function siteName(remote: HostedRemote): string {
  return remote.service ? serviceName(remote.service) : remote.repo.host;
}

/** The service's own host, where there is one for everybody. */
export function defaultHost(s: Service): string {
  return s === 'gitlab' ? 'gitlab.com' : s === 'bitbucket' ? 'bitbucket.org' : 'github.com';
}

/** The service a host is known as without an account. */
export function serviceOfHost(host: string): Service | null {
  const h = host.toLowerCase();
  return h === 'github.com' ? 'github' : h === 'gitlab.com' ? 'gitlab' : h === 'bitbucket.org' ? 'bitbucket' : null;
}

/** A commit's page in a hosted repository (`webUrl`). */
export function commitUrl(webUrl: string, oid: string, s: Service | null): string {
  if (s === 'gitlab') return `${webUrl}/-/commit/${oid}`;
  if (s === 'bitbucket') return `${webUrl}/commits/${oid}`;
  return `${webUrl}/commit/${oid}`;
}

/** Where `#123` points: the repository's issues. */
export function issuesBase(webUrl: string, s: Service | null): string {
  return s === 'gitlab' ? `${webUrl}/-/issues` : `${webUrl}/issues`;
}

/** Files at a commit, for relative links in Markdown. */
export function filesBase(webUrl: string, sha: string, s: Service | null): string {
  if (s === 'gitlab') return `${webUrl}/-/blob/${sha}`;
  if (s === 'bitbucket') return `${webUrl}/src/${sha}`;
  return `${webUrl}/blob/${sha}`;
}

/** The repository's list of pull requests (GitLab: merge requests) on the web. */
export function pullsUrl(remote: HostedRemote): string {
  if (remote.service === 'gitlab') return `${remote.webUrl}/-/merge_requests`;
  if (remote.service === 'bitbucket') return `${remote.webUrl}/pull-requests`;
  return `${remote.webUrl}/pulls`;
}

/** Where to create a token with what Headspace needs, and which scopes to pick. */
export function tokenHelp(s: Service, host: string): { url: string; scopes: string[]; placeholder: string } {
  switch (s) {
    case 'gitlab':
      return {
        url: `https://${host}/-/user_settings/personal_access_tokens?name=Headspace&scopes=api`,
        // Also covers git over HTTPS.
        scopes: ['api'],
        placeholder: 'glpat-…',
      };
    case 'bitbucket':
      return {
        url: 'https://id.atlassian.com/manage-profile/security/api-tokens',
        scopes: ['read:user:bitbucket', 'read:repository:bitbucket', 'write:repository:bitbucket', 'read:pullrequest:bitbucket', 'write:pullrequest:bitbucket'],
        placeholder: 'ATATT…',
      };
    default:
      return { url: `https://${host}/settings/tokens/new?scopes=repo,read:org&description=Headspace`, scopes: ['repo', 'read:org'], placeholder: 'ghp_…' };
  }
}
