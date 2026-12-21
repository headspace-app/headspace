//! Hosting services (GitHub and GitHub Enterprise, GitLab, Bitbucket Cloud): which
//! repository a remote is, sign-in, and the pull requests, reviews and checks of a
//! repository.

mod bitbucket;
mod client;
mod error;
mod github;
mod gitlab;
mod patch;
mod remote;
mod service;
mod time;

pub use bitbucket::Bitbucket;
pub use client::Client;
pub use error::{HostingError, Result};
pub use github::{
    Check, CheckState, Comment, DeviceCode, GitHub, MergeMethod, MergeRequest, NewPull,
    NewReviewComment, PullCommit, PullDetail, PullFile, PullState, PullSummary, Review,
    ReviewComment, ReviewEvent, User, device_start, device_wait,
};
pub use gitlab::GitLab;
pub use remote::{RemoteRepo, api_base, parse_remote, web_base};
pub use service::Service;
pub use time::parse_time;

/// The OAuth App used for browser sign-in on github.com ("Headspace", owned by the
/// headspace-app organization, with device flow on). A Client ID is public, not a secret.
/// `HEADSPACE_GITHUB_CLIENT_ID` at build time replaces it (forks and test builds).
pub const GITHUB_CLIENT_ID: &str = match option_env!("HEADSPACE_GITHUB_CLIENT_ID") {
    Some(id) => id,
    None => "Ov23liLUJLuuSZRKPQim",
};
