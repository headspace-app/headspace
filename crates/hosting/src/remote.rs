//! Which hosted repository a git remote URL points to.

use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteRepo {
    /// Lowercase, without port or user (`github.com`).
    pub host: String,
    /// The owner or workspace; on GitLab, the group path (`group/subgroup`).
    pub owner: String,
    pub name: String,
}

impl RemoteRepo {
    pub fn web_url(&self) -> String {
        format!("{}/{}/{}", web_base(&self.host), self.owner, self.name)
    }
}

/// `https://github.com/o/r.git`, `git@github.com:o/r.git`, `ssh://git@host:22/o/r`,
/// `git://host/o/r` and the like. Local paths and anything else: `None`.
pub fn parse_remote(url: &str) -> Option<RemoteRepo> {
    let url = url.trim();
    let (host, path) = if let Some((scheme, rest)) = url.split_once("://") {
        if !matches!(
            scheme,
            "https" | "http" | "ssh" | "git" | "git+ssh" | "ssh+git"
        ) {
            return None;
        }
        let (authority, path) = rest.split_once('/')?;
        (authority, path)
    } else {
        // scp-like: [user@]host:path (not a Windows drive like C:\).
        let (authority, path) = url.split_once(':')?;
        if authority.len() <= 1 || authority.contains('/') || path.starts_with('\\') {
            return None;
        }
        (authority, path)
    };
    let host = host.rsplit('@').next()?;
    let host = host
        .split(':')
        .next()?
        .trim_start_matches("www.")
        .to_lowercase();
    let mut parts: Vec<&str> = path
        .trim_matches('/')
        .trim_end_matches(".git")
        .split('/')
        .filter(|p| !p.is_empty())
        .collect();
    // owner/name, or group/subgroup/…/name (GitLab).
    let name = parts.pop()?.to_owned();
    if parts.is_empty() || host.is_empty() {
        return None;
    }
    Some(RemoteRepo {
        host,
        owner: parts.join("/"),
        name,
    })
}

/// GitHub's REST API for a host: api.github.com, or `/api/v3` on GitHub Enterprise.
pub fn api_base(host: &str) -> String {
    crate::Service::Github.api_base(host)
}

pub fn web_base(host: &str) -> String {
    format!("https://{host}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(host: &str, owner: &str, name: &str) -> Option<RemoteRepo> {
        Some(RemoteRepo {
            host: host.into(),
            owner: owner.into(),
            name: name.into(),
        })
    }

    #[test]
    fn parses_remote_urls() {
        let gh = r("github.com", "headspace-app", "headspace");
        assert_eq!(
            parse_remote("https://github.com/headspace-app/headspace.git"),
            gh
        );
        assert_eq!(
            parse_remote("https://github.com/headspace-app/headspace"),
            gh
        );
        assert_eq!(
            parse_remote("https://me:tok@github.com/headspace-app/headspace/"),
            gh
        );
        assert_eq!(
            parse_remote("git@github.com:headspace-app/headspace.git"),
            gh
        );
        assert_eq!(
            parse_remote("ssh://git@github.com:22/headspace-app/headspace.git"),
            gh
        );
        assert_eq!(
            parse_remote("https://www.GitHub.com/headspace-app/headspace"),
            gh
        );
        assert_eq!(
            parse_remote("git@git.corp.example:team/app.git"),
            r("git.corp.example", "team", "app")
        );
        assert_eq!(parse_remote("/srv/git/app.git"), None);
        assert_eq!(parse_remote(r"C:\repos\app"), None);
        assert_eq!(parse_remote("file:///srv/git/o/r"), None);
        assert_eq!(
            parse_remote("https://gitlab.com/group/sub/app.git"),
            r("gitlab.com", "group/sub", "app")
        );
        assert_eq!(parse_remote("https://gitlab.com/app.git"), None);
    }

    #[test]
    fn api_and_web_bases() {
        assert_eq!(api_base("github.com"), "https://api.github.com");
        assert_eq!(
            api_base("git.corp.example"),
            "https://git.corp.example/api/v3"
        );
        assert_eq!(
            r("github.com", "o", "r").unwrap().web_url(),
            "https://github.com/o/r"
        );
    }
}
