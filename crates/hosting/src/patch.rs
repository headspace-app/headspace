//! Unified diffs: counting changed lines, and splitting a whole diff (Bitbucket sends one
//! for a pull request) into each file's hunks.

use std::collections::HashMap;

/// Added and removed lines in hunks (`@@ … @@` then lines starting with + - or space).
pub(crate) fn count(hunks: &str) -> (u64, u64) {
    let (mut add, mut del) = (0, 0);
    for l in hunks.lines() {
        if l.starts_with('+') && !l.starts_with("+++ ") {
            add += 1;
        } else if l.starts_with('-') && !l.starts_with("--- ") {
            del += 1;
        }
    }
    (add, del)
}

/// Each file's hunks (from its first `@@`), by its new path (old path for deletions).
pub(crate) fn split(diff: &str) -> HashMap<String, String> {
    let mut out = HashMap::new();
    let mut path: Option<String> = None;
    let mut hunks = String::new();
    let mut in_hunks = false;
    let mut finish = |path: &mut Option<String>, hunks: &mut String| {
        if let Some(p) = path.take() {
            out.insert(p, std::mem::take(hunks));
        }
        hunks.clear();
    };
    for line in diff.split_inclusive('\n') {
        if let Some(rest) = line.strip_prefix("diff --git ") {
            finish(&mut path, &mut hunks);
            in_hunks = false;
            // `a/old b/new`: the new path, until a +++ line says otherwise.
            path = rest
                .trim_end()
                .rsplit_once(" b/")
                .map(|(_, b)| b.to_owned());
            continue;
        }
        if !in_hunks {
            if let Some(p) = line.strip_prefix("+++ ") {
                let p = p.trim_end();
                if let Some(p) = p.strip_prefix("b/") {
                    path = Some(p.to_owned());
                }
                continue;
            }
            if let Some(p) = line.strip_prefix("--- ") {
                let p = p.trim_end();
                if let (Some(p), None) = (p.strip_prefix("a/"), &path) {
                    path = Some(p.to_owned());
                }
                continue;
            }
            if !line.starts_with("@@") {
                continue;
            }
            in_hunks = true;
        }
        hunks.push_str(line);
    }
    finish(&mut path, &mut hunks);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_and_counts() {
        let diff = "diff --git a/src/a.rs b/src/a.rs\nindex 1..2 100644\n--- a/src/a.rs\n+++ b/src/a.rs\n\
                    @@ -1,2 +1,2 @@\n-old\n+new\n same\n\
                    diff --git a/gone.txt b/gone.txt\ndeleted file mode 100644\n--- a/gone.txt\n+++ /dev/null\n\
                    @@ -1 +0,0 @@\n-bye\n\
                    diff --git a/img.png b/img.png\nBinary files a/img.png and b/img.png differ\n";
        let files = split(diff);
        assert_eq!(files["src/a.rs"], "@@ -1,2 +1,2 @@\n-old\n+new\n same\n");
        assert_eq!(files["gone.txt"], "@@ -1 +0,0 @@\n-bye\n");
        assert_eq!(files["img.png"], "");
        assert_eq!(count(&files["src/a.rs"]), (1, 1));
    }
}
