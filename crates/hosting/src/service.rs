//! Which hosting service a host is, and where its API lives.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Service {
    /// github.com and GitHub Enterprise.
    Github,
    /// gitlab.com and self-managed GitLab.
    Gitlab,
    /// Bitbucket Cloud (bitbucket.org).
    Bitbucket,
}

impl Service {
    pub fn name(self) -> &'static str {
        match self {
            Service::Github => "GitHub",
            Service::Gitlab => "GitLab",
            Service::Bitbucket => "Bitbucket",
        }
    }

    /// The well-known hosts; others are known by the account signed in there.
    pub fn for_host(host: &str) -> Option<Service> {
        match host {
            "github.com" => Some(Service::Github),
            "gitlab.com" => Some(Service::Gitlab),
            "bitbucket.org" => Some(Service::Bitbucket),
            _ => None,
        }
    }

    /// The REST API: api.github.com or `/api/v3` (GitHub Enterprise), `/api/v4` (GitLab),
    /// api.bitbucket.org.
    pub fn api_base(self, host: &str) -> String {
        match self {
            Service::Github if host == "github.com" => "https://api.github.com".into(),
            Service::Github => format!("https://{host}/api/v3"),
            Service::Gitlab => format!("https://{host}/api/v4"),
            Service::Bitbucket => "https://api.bitbucket.org/2.0".into(),
        }
    }

    /// Paths under a repository's web page: its issues, its pull (merge) requests, and its
    /// files at HEAD.
    pub fn web_paths(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Service::Github => ("/issues", "/pulls", "/blob/HEAD"),
            Service::Gitlab => ("/-/issues", "/-/merge_requests", "/-/blob/HEAD"),
            Service::Bitbucket => ("/issues", "/pull-requests", "/src/HEAD"),
        }
    }

    /// The user name git should send with the account's token over HTTPS (`None`: the
    /// account's login).
    pub fn git_user(self) -> Option<&'static str> {
        match self {
            Service::Github => None,
            // Any user name works with a personal access token; this one is documented.
            Service::Gitlab => Some("oauth2"),
            Service::Bitbucket => Some("x-bitbucket-api-token-auth"),
        }
    }
}

/// Percent-encode a path segment (GitLab project paths, branch names).
pub(crate) fn enc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hosts_and_apis() {
        assert_eq!(Service::for_host("gitlab.com"), Some(Service::Gitlab));
        assert_eq!(Service::for_host("git.corp.example"), None);
        assert_eq!(
            Service::Github.api_base("github.com"),
            "https://api.github.com"
        );
        assert_eq!(
            Service::Github.api_base("gh.corp"),
            "https://gh.corp/api/v3"
        );
        assert_eq!(
            Service::Gitlab.api_base("git.corp"),
            "https://git.corp/api/v4"
        );
        assert_eq!(enc("group/sub app"), "group%2Fsub%20app");
    }
}
