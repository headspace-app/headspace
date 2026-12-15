//! Files at a commit: the list for the File Tree tab and file contents for previews.

use std::path::Path;

use serde::Serialize;

use crate::diff::is_image;
use crate::{Error, Repository, Result};

/// Text files larger than this are not sent to the UI.
const MAX_TEXT_BYTES: usize = 4 * 1024 * 1024;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Blob {
    pub path: String,
    pub size: usize,
    pub content: BlobContent,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum BlobContent {
    Text { text: String },
    Image,
    Binary,
    TooLarge,
}

impl Repository {
    /// Paths of all files at a commit, sorted.
    pub fn tree_files(&self, oid: &str) -> Result<Vec<String>> {
        let tree = self.repo.find_commit(Self::oid(oid)?)?.tree()?;
        let mut out = Vec::new();
        tree.walk(git2::TreeWalkMode::PreOrder, |root, entry| {
            if entry.kind() == Some(git2::ObjectType::Blob)
                && let Ok(name) = entry.name()
            {
                out.push(format!("{root}{name}"));
            }
            git2::TreeWalkResult::Ok
        })?;
        out.sort();
        Ok(out)
    }

    /// A file's content at a commit, for the File Tree preview.
    pub fn blob(&self, oid: &str, path: &str) -> Result<Blob> {
        let blob = self.find_blob(oid, path)?;
        let size = blob.size();
        let content = if is_image(path) {
            BlobContent::Image
        } else if blob.is_binary() {
            BlobContent::Binary
        } else if size > MAX_TEXT_BYTES {
            BlobContent::TooLarge
        } else {
            BlobContent::Text {
                text: String::from_utf8_lossy(blob.content()).into_owned(),
            }
        };
        Ok(Blob {
            path: path.to_owned(),
            size,
            content,
        })
    }

    /// Raw bytes of a file at a commit (images).
    pub fn blob_bytes(&self, oid: &str, path: &str) -> Result<Vec<u8>> {
        Ok(self.find_blob(oid, path)?.content().to_vec())
    }

    /// Raw bytes of a file in the first parent of a commit (the "old" side of its diff).
    pub fn parent_blob_bytes(&self, oid: &str, path: &str) -> Result<Vec<u8>> {
        let commit = self.repo.find_commit(Self::oid(oid)?)?;
        let parent = commit
            .parent_id(0)
            .map_err(|_| Error::NotFound("the commit has no parent".into()))?;
        self.blob_bytes(&parent.to_string(), path)
    }

    fn find_blob(&self, oid: &str, path: &str) -> Result<git2::Blob<'_>> {
        let tree = self.repo.find_commit(Self::oid(oid)?)?.tree()?;
        let entry = tree
            .get_path(Path::new(path))
            .map_err(|_| Error::NotFound(format!("{path} does not exist in this commit")))?;
        Ok(entry.to_object(&self.repo)?.peel_to_blob()?)
    }
}
