//! Errors as people should read them.

#[derive(Debug, thiserror::Error)]
pub enum HostingError {
    #[error("Could not reach {0}. Check your connection.")]
    Network(String),
    /// The service (GitHub, GitLab, Bitbucket) refused the token.
    #[error("{0} did not accept the sign-in. Sign in again in Settings → Accounts.")]
    Auth(&'static str),
    #[error("{0}")]
    NotFound(String),
    #[error("{0}'s rate limit is used up for now. Try again in a few minutes.")]
    RateLimited(&'static str),
    #[error("The sign-in was cancelled on GitHub.")]
    Denied,
    #[error("The sign-in code expired. Start again.")]
    Expired,
    #[error("Cancelled.")]
    Cancelled,
    /// The service's own message, with its name in front (`GitLab: …`).
    #[error("{0}")]
    Api(String),
    /// Something this service can't do (`Bitbucket can't reopen…`).
    #[error("{0}")]
    Unsupported(String),
}

pub type Result<T> = std::result::Result<T, HostingError>;
