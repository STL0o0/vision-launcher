//! The picture behind what the mouse is over: a screenshot's file, a link to a picture or the
//! picture a page shows of itself.
use horizon_client_render::text::ClickEvent;
use regex::Regex;
use std::{path::Path, sync::LazyLock};

/// Where a picture is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    File(String),
    Web(String),
}

/// What a click on this would open, when it may be a picture. Links only when they are `web`.
pub fn source(click: &ClickEvent, web: bool) -> Option<Source> {
    match click {
        ClickEvent::OpenFile(path) => {
            let end = Path::new(path).extension()?.to_str()?.to_lowercase();
            let picture = ["png", "jpg", "jpeg", "webp"].contains(&end.as_str());
            picture.then(|| Source::File(path.clone()))
        }
        ClickEvent::OpenUrl(url) if web => Some(Source::Web(url.clone())),
        _ => None,
    }
}

impl Source {
    pub fn name(&self) -> &str {
        match self {
            Self::File(name) | Self::Web(name) => name,
        }
    }

    /// The picture's bytes. This takes as long as the disk or the site does.
    pub fn bytes(&self) -> Option<Vec<u8>> {
        match self {
            Self::File(path) => std::fs::read(path).ok(),
            Self::Web(url) => {
                let answer = vision_net::public(url)?;
                match shown(&answer, url) {
                    Some(picture) => vision_net::public(&picture),
                    None => Some(answer),
                }
            }
        }
    }
}

static META: LazyLock<Regex> = LazyLock::new(|| regex(r"(?is)<meta\s[^>]*>"));
static NAME: LazyLock<Regex> = LazyLock::new(|| {
    regex(
        r#"(?i)(?:property|name)\s*=\s*["']?(?:og:image(?::secure_url|:url)?|twitter:image(?::src)?)["'\s]"#,
    )
});
static CONTENT: LazyLock<Regex> =
    LazyLock::new(|| regex(r#"(?is)content\s*=\s*(?:"([^"]*)"|'([^']*)')"#));

fn regex(pattern: &str) -> Regex {
    Regex::new(pattern).expect("a pattern of ours")
}

/// The address of the picture that the page at `url` shows of itself, when it is a page.
fn shown(answer: &[u8], url: &str) -> Option<String> {
    // It is in a page's head.
    let head = &answer[..answer.len().min(512 << 10)];
    if head.contains(&0) {
        return None;
    }
    let head = String::from_utf8_lossy(head);
    let tag = META
        .find_iter(&head)
        .find(|tag| NAME.is_match(tag.as_str()))?;
    let found = CONTENT.captures(tag.as_str())?;
    let address = found.get(1).or(found.get(2))?.as_str().trim();
    let address = address.replace("&amp;", "&");
    let (scheme, rest) = url.split_once("://")?;
    let host = rest.split(['/', '?', '#']).next()?;
    Some(match address.as_str() {
        "" => return None,
        a if a.starts_with("https://") || a.starts_with("http://") => address,
        a if a.starts_with("//") => format!("{scheme}:{a}"),
        a if a.starts_with('/') => format!("{scheme}://{host}{a}"),
        // Beside the page, which nobody writes.
        _ => return None,
    })
}

/// `size` as big as fits in `room`, and never bigger than one pixel of it for each of the window's.
pub fn fitted(size: (u32, u32), room: (f32, f32), scale: f32) -> (f32, f32) {
    let (w, h) = (size.0.max(1) as f32, size.1.max(1) as f32);
    let by = (room.0 / w).min(room.1 / h).min(1.0 / scale.max(1.0));
    (w * by, h * by)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_says_which_picture_is_its_own() {
        let url = "https://example.net/a?b";
        let of = |page: &str| shown(page.as_bytes(), url);
        let page = r#"<html><head><meta charset="utf-8"><meta property="og:title" content="A">
            <meta property="og:image" content="https://cdn.example.net/a.png?x=1&amp;y=2">"#;
        let found = of(page);
        assert_eq!(
            found.as_deref(),
            Some("https://cdn.example.net/a.png?x=1&y=2")
        );
        let other = of("<META content='/b.jpg' name='twitter:image'>");
        assert_eq!(other.as_deref(), Some("https://example.net/b.jpg"));
        let short = of(r#"<meta property="og:image" content="//c.net/c.png">"#);
        assert_eq!(short.as_deref(), Some("https://c.net/c.png"));
        assert_eq!(
            of(r#"<meta property="og:image:width" content="640">"#),
            None
        );
        assert_eq!(shown(b"\x89PNG\r\n\x1a\n\0\0", url), None);
    }

    #[test]
    fn links_are_asked_only_when_they_may_be() {
        let link = ClickEvent::OpenUrl("https://example.net".into());
        assert_eq!(source(&link, false), None);
        assert!(source(&link, true).is_some());
        assert!(source(&ClickEvent::OpenFile("a/b.PNG".into()), false).is_some());
        assert_eq!(
            source(&ClickEvent::OpenFile("a/log.txt".into()), true),
            None
        );
    }

    #[test]
    fn a_picture_keeps_its_shape() {
        assert_eq!(fitted((1920, 1080), (240.0, 270.0), 4.0), (240.0, 135.0));
        assert_eq!(fitted((40, 20), (240.0, 270.0), 4.0), (10.0, 5.0));
    }
}
