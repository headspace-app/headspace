//! Markdown (READMEs, pull request descriptions) as HTML that is safe to put in the page:
//! raw HTML in the source is dropped, images are shown as their description (no network
//! requests), headings get ids for `#anchor` links, and links keep only `https:`, `http:`,
//! `mailto:` and `#anchor` targets;
//! relative links are made absolute against `base` (the repository's web page) or dropped.

use pulldown_cmark::{CowStr, Event, Options, Parser, Tag, TagEnd, html};

pub fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

/// A link target that is safe to keep, made absolute when relative.
fn safe_url(url: &str, base: Option<&str>) -> Option<String> {
    let lower = url.trim().to_ascii_lowercase();
    if ["https://", "http://", "mailto:"]
        .iter()
        .any(|p| lower.starts_with(p))
        || url.starts_with('#')
    {
        return Some(url.trim().to_owned());
    }
    // Any other scheme (javascript:, data:, file:…) is dropped.
    if lower
        .split(['/', '?', '#'])
        .next()
        .is_some_and(|first| first.contains(':'))
        || url.starts_with("//")
    {
        return None;
    }
    let base = base?.trim_end_matches('/');
    Some(format!(
        "{base}/{}",
        url.trim_start_matches("./").trim_start_matches('/')
    ))
}

pub fn render(text: &str, base: Option<&str>) -> String {
    let options = Options::ENABLE_TABLES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_FOOTNOTES;
    // Links whose target was dropped: their End is dropped too (a stack, as links nest
    // through images).
    let mut dropped: Vec<bool> = Vec::new();
    let events = Parser::new_ext(text, options).filter_map(|e| match e {
        Event::Html(_) | Event::InlineHtml(_) => None,
        Event::Start(Tag::Image {
            dest_url, title, ..
        }) => {
            let title = if title.is_empty() { dest_url } else { title };
            Some(Event::Html(CowStr::from(format!(
                "<span class=\"md-image\" title=\"{}\">",
                escape(&title)
            ))))
        }
        Event::End(TagEnd::Image) => Some(Event::Html(CowStr::from("</span>"))),
        Event::Start(Tag::Link {
            link_type,
            dest_url,
            title,
            id,
        }) => match safe_url(&dest_url, base) {
            Some(url) => {
                dropped.push(false);
                Some(Event::Start(Tag::Link {
                    link_type,
                    dest_url: CowStr::from(url),
                    title,
                    id,
                }))
            }
            None => {
                dropped.push(true);
                None
            }
        },
        Event::End(TagEnd::Link) => {
            if dropped.pop().unwrap_or(false) {
                None
            } else {
                Some(Event::End(TagEnd::Link))
            }
        }
        other => Some(other),
    });
    let mut out = String::new();
    html::push_html(&mut out, with_heading_ids(events.collect()).into_iter());
    out
}

/// Headings get ids as on GitHub and GitLab (`## Build from source` → `build-from-source`),
/// so a README's table of contents (`[Build](#build-from-source)`) scrolls to them.
fn with_heading_ids(mut events: Vec<Event<'_>>) -> Vec<Event<'_>> {
    let mut used: std::collections::HashMap<String, usize> = Default::default();
    let mut i = 0;
    while i < events.len() {
        if let Event::Start(Tag::Heading { id: None, .. }) = &events[i] {
            let mut text = String::new();
            for e in &events[i + 1..] {
                match e {
                    Event::End(TagEnd::Heading(_)) => break,
                    Event::Text(t) | Event::Code(t) => text.push_str(t),
                    _ => {}
                }
            }
            let base = slug(&text);
            let n = used.entry(base.clone()).or_insert(0);
            let id = if *n == 0 { base } else { format!("{base}-{n}") };
            *n += 1;
            if let Event::Start(Tag::Heading { id: slot, .. }) = &mut events[i] {
                *slot = Some(CowStr::from(id));
            }
        }
        i += 1;
    }
    events
}

/// Lowercase; letters, digits, `-` and `_` kept; spaces become `-`; the rest dropped.
fn slug(text: &str) -> String {
    text.trim()
        .to_lowercase()
        .chars()
        .filter_map(|c| match c {
            ' ' => Some('-'),
            c if c.is_alphanumeric() || c == '-' || c == '_' => Some(c),
            _ => None,
        })
        .collect()
}

#[tauri::command]
pub fn markdown_render(text: String, base: Option<String>) -> String {
    render(&text, base.as_deref())
}

#[cfg(test)]
mod tests {
    use super::render;

    #[test]
    fn renders_markdown() {
        let h = render(
            "# Title\n\nSome *text* and `code`.\n\n| a | b |\n|---|---|\n| 1 | 2 |\n",
            None,
        );
        assert!(h.contains(r#"<h1 id="title">Title</h1>"#));
        assert!(h.contains("<em>text</em>"));
        assert!(h.contains("<table>"));
    }

    #[test]
    fn heading_ids() {
        let h = render(
            "# Build from source\n\n## What's `new`?\n\n## Build from source\n\n## Über\n",
            None,
        );
        assert!(h.contains(r#"<h1 id="build-from-source">"#), "{h}");
        assert!(h.contains(r#"<h2 id="whats-new">"#), "{h}");
        assert!(h.contains(r#"<h2 id="build-from-source-1">"#), "{h}");
        assert!(h.contains(r#"<h2 id="über">"#), "{h}");
    }

    #[test]
    fn drops_html_and_unsafe_links() {
        let h = render(
            "<script>alert(1)</script>\n\nHi <b onclick=\"x()\">there</b> [js](javascript:alert(1)) [d](data:text/html,x) [ok](https://example.com/a?b=1) [mail](mailto:a@b.c) [top](#top)",
            None,
        );
        assert!(!h.contains("<script") && !h.contains("onclick") && !h.contains("<b"));
        assert!(!h.contains("javascript:") && !h.contains("data:"));
        assert!(
            h.contains(" js ") && h.contains(" d "),
            "the text of dropped links stays: {h}"
        );
        assert!(h.contains(r#"<a href="https://example.com/a?b=1">ok</a>"#));
        assert!(h.contains(r#"<a href="mailto:a@b.c">mail</a>"#));
        assert!(h.contains(r##"<a href="#top">top</a>"##));
    }

    #[test]
    fn relative_links_and_images() {
        let base = Some("https://github.com/o/r/blob/HEAD");
        let h = render(
            "[docs](./docs/a.md) [x](/b.md) ![Logo \"q\"](logo.png) ![](https://x/y.png)",
            base,
        );
        assert!(h.contains(r#"href="https://github.com/o/r/blob/HEAD/docs/a.md""#));
        assert!(h.contains(r#"href="https://github.com/o/r/blob/HEAD/b.md""#));
        assert!(!h.contains("<img"));
        assert!(
            h.contains(r#"<span class="md-image" title="logo.png">Logo "q"</span>"#),
            "{h}"
        );
        let none = render("[docs](./docs/a.md)", None);
        assert!(!none.contains("<a") && none.contains("docs"));
    }
}
