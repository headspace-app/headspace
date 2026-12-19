//! Errors as people should read them.

#[derive(Debug, thiserror::Error)]
pub enum HostingError {
    #[error("Could not reach {0}. Check your connection.")]
    Network(String),
    #[error("GitHub did not accept the sign-in. Sign in again in Settings → Accounts.")]
    Auth,
    #[error("{0}")]
    NotFound(String),
    #[error("GitHub's rate limit is used up for now. Try again in a few minutes.")]
    RateLimited,
    #[error("The sign-in was cancelled on GitHub.")]
    Denied,
    #[error("The sign-in code expired. Start again.")]
    Expired,
    #[error("Cancelled.")]
    Cancelled,
    #[error("GitHub: {0}")]
    Api(String),
}

pub type Result<T> = std::result::Result<T, HostingError>;
