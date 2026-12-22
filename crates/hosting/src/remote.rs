//! Which hosted repository a git remote URL points to.

use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteRepo {
    /// Lowercase, without the user (`github.com`); with the port for an `https://` remote
    /// on another port than 443 (`git.corp.example:8443`), which is where its web pages and
    /// API are too. An ssh port says nothing about the web server, so it's dropped.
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
    let mut web_port = false;
    let (host, path) = if let Some((scheme, rest)) = url.split_once("://") {
        web_port = scheme.eq_ignore_ascii_case("https");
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
    let authority = host.rsplit('@').next()?.to_lowercase();
    let (name_part, port) = match authority.rsplit_once(':') {
        Some((h, p)) if p.chars().all(|c| c.is_ascii_digit()) => (h, Some(p)),
        _ => (authority.as_str(), None),
    };
    // www.github.com is github.com; a self-hosted www.corp.example stays as it is.
    let name_part = match name_part {
        "www.github.com" | "www.gitlab.com" | "www.bitbucket.org" => &name_part[4..],
        h => h,
    };
    let host = match port {
        Some(p) if web_port && p != "443" && !p.is_empty() => format!("{name_part}:{p}"),
        _ => name_part.to_owned(),
    };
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
        // An https port is the web server's; an ssh port isn't.
        assert_eq!(
            parse_remote("https://git.corp.example:8443/team/app.git"),
            r("git.corp.example:8443", "team", "app")
        );
        assert_eq!(
            parse_remote("https://git.corp.example:443/team/app.git"),
            r("git.corp.example", "team", "app")
        );
        assert_eq!(
            parse_remote("ssh://git@git.corp.example:2222/team/app.git"),
            r("git.corp.example", "team", "app")
        );
        assert_eq!(
            parse_remote("https://www.corp.example/team/app.git"),
            r("www.corp.example", "team", "app")
        );
    }

    #[test]
    fn api_and_web_bases() {
        assert_eq!(api_base("github.com"), "https://api.github.com");
        assert_eq!(
            api_base("git.corp.example"),
            "https://git.corp.example/api/v3"
        );
        assert_eq!(
            api_base("git.corp.example:8443"),
            "https://git.corp.example:8443/api/v3"
        );
        assert_eq!(
            r("github.com", "o", "r").unwrap().web_url(),
            "https://github.com/o/r"
        );
    }
}
