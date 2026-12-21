//! One client for whichever service a repository is on.

use crate::bitbucket::Bitbucket;
use crate::error::Result;
use crate::github::{
    Check, Comment, GitHub, MergeMethod, MergeRequest, NewPull, NewReviewComment, PullCommit,
    PullDetail, PullFile, PullState, PullSummary, Review, ReviewComment, ReviewEvent, User,
};
use crate::gitlab::GitLab;
use crate::service::Service;

pub enum Client {
    Github(GitHub),
    Gitlab(GitLab),
    Bitbucket(Bitbucket),
}

/// Forward a call to the service's own client.
macro_rules! each {
    ($self:ident, $c:ident => $call:expr) => {
        match $self {
            Client::Github($c) => $call.await,
            Client::Gitlab($c) => $call.await,
            Client::Bitbucket($c) => $call.await,
        }
    };
}

impl Client {
    /// A client for `host` with a token (and, for Bitbucket, the account's email). `api`
    /// overrides the API's address (tests).
    pub fn new(
        service: Service,
        host: &str,
        token: &str,
        email: Option<&str>,
        api: Option<&str>,
    ) -> Result<Self> {
        let base = api.map_or_else(|| service.api_base(host), str::to_owned);
        Ok(match service {
            Service::Github => Client::Github(GitHub::new(&base, token)?),
            Service::Gitlab => Client::Gitlab(GitLab::new(&base, token)?),
            Service::Bitbucket => Client::Bitbucket(Bitbucket::new(&base, token, email)?),
        })
    }

    pub fn service(&self) -> Service {
        match self {
            Client::Github(_) => Service::Github,
            Client::Gitlab(_) => Service::Gitlab,
            Client::Bitbucket(_) => Service::Bitbucket,
        }
    }

    pub async fn user(&self) -> Result<User> {
        each!(self, c => c.user())
    }

    pub async fn pulls(
        &self,
        owner: &str,
        repo: &str,
        state: PullState,
        page: u32,
    ) -> Result<Vec<PullSummary>> {
        each!(self, c => c.pulls(owner, repo, state, page))
    }

    pub async fn pull(&self, owner: &str, repo: &str, number: u64) -> Result<PullDetail> {
        each!(self, c => c.pull(owner, repo, number))
    }

    pub async fn pull_files(&self, owner: &str, repo: &str, number: u64) -> Result<Vec<PullFile>> {
        each!(self, c => c.pull_files(owner, repo, number))
    }

    pub async fn pull_commits(
        &self,
        owner: &str,
        repo: &str,
        number: u64,
    ) -> Result<Vec<PullCommit>> {
        each!(self, c => c.pull_commits(owner, repo, number))
    }

    pub async fn reviews(&self, owner: &str, repo: &str, number: u64) -> Result<Vec<Review>> {
        each!(self, c => c.reviews(owner, repo, number))
    }

    pub async fn checks(&self, owner: &str, repo: &str, sha: &str) -> Result<Vec<Check>> {
        each!(self, c => c.checks(owner, repo, sha))
    }

    pub async fn comments(&self, owner: &str, repo: &str, number: u64) -> Result<Vec<Comment>> {
        each!(self, c => c.comments(owner, repo, number))
    }

    pub async fn review_comments(
        &self,
        owner: &str,
        repo: &str,
        number: u64,
    ) -> Result<Vec<ReviewComment>> {
        each!(self, c => c.review_comments(owner, repo, number))
    }

    pub async fn add_comment(
        &self,
        owner: &str,
        repo: &str,
        number: u64,
        body: &str,
    ) -> Result<Comment> {
        each!(self, c => c.add_comment(owner, repo, number, body))
    }

    pub async fn add_review_comment(
        &self,
        owner: &str,
        repo: &str,
        number: u64,
        sha: &str,
        new: &NewReviewComment,
    ) -> Result<ReviewComment> {
        each!(self, c => c.add_review_comment(owner, repo, number, sha, new))
    }

    pub async fn reply_review_comment(
        &self,
        owner: &str,
        repo: &str,
        number: u64,
        thread: &str,
        body: &str,
    ) -> Result<ReviewComment> {
        each!(self, c => c.reply_review_comment(owner, repo, number, thread, body))
    }

    pub async fn submit_review(
        &self,
        owner: &str,
        repo: &str,
        number: u64,
        event: ReviewEvent,
        body: &str,
    ) -> Result<()> {
        each!(self, c => c.submit_review(owner, repo, number, event, body))
    }

    pub async fn merge_methods(&self, owner: &str, repo: &str) -> Result<Vec<MergeMethod>> {
        each!(self, c => c.merge_methods(owner, repo))
    }

    pub async fn merge_pull(
        &self,
        owner: &str,
        repo: &str,
        number: u64,
        m: &MergeRequest,
    ) -> Result<()> {
        each!(self, c => c.merge_pull(owner, repo, number, m))
    }

    pub async fn set_pull_open(
        &self,
        owner: &str,
        repo: &str,
        number: u64,
        open: bool,
    ) -> Result<PullSummary> {
        each!(self, c => c.set_pull_open(owner, repo, number, open))
    }

    pub async fn delete_branch(&self, owner: &str, repo: &str, branch: &str) -> Result<()> {
        each!(self, c => c.delete_branch(owner, repo, branch))
    }

    pub async fn create_pull(&self, owner: &str, repo: &str, new: &NewPull) -> Result<PullSummary> {
        each!(self, c => c.create_pull(owner, repo, new))
    }
}
