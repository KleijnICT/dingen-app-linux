//! Links in notes, like the web app's `linkify.ts`: `http(s)://` addresses
//! and bare `www.` ones, without trailing punctuation or a closing bracket
//! that has no opening one inside the link. Free of GTK.

/// A link in a text: where it is (character offsets) and what it opens.
#[derive(Debug, Clone, PartialEq)]
pub struct Link {
    pub start: usize,
    pub end: usize,
    pub href: String,
}

fn trim_end(url: &str) -> &str {
    let mut end = url.len();
    while end > 0 {
        let body = &url[..end];
        let Some(last) = body.chars().last() else { break };
        if ".,;:!?'\"*_~".contains(last) {
            end -= last.len_utf8();
            continue;
        }
        let open = match last {
            ')' => Some('('),
            ']' => Some('['),
            '}' => Some('{'),
            _ => None,
        };
        if let Some(open) = open {
            if body.matches(last).count() > body.matches(open).count() {
                end -= last.len_utf8();
                continue;
            }
        }
        break;
    }
    &url[..end]
}

/// The address a link opens: a plain http(s) address with a host that has
/// a dot, or `localhost`.
fn href_of(text: &str) -> Option<String> {
    let href = if text.len() >= 4 && text[..4].eq_ignore_ascii_case("www.") {
        format!("https://{text}")
    } else {
        text.to_string()
    };
    let lower = href.to_ascii_lowercase();
    let rest = lower
        .strip_prefix("https://")
        .or_else(|| lower.strip_prefix("http://"))?;
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host_port = authority.rsplit('@').next().unwrap_or("");
    let host = host_port.split(':').next().unwrap_or("");
    let valid = !host.is_empty() && host.chars().all(|c| c.is_alphanumeric() || c == '.' || c == '-');
    (valid && (host.contains('.') || host == "localhost")).then_some(href)
}

/// The links in a text, in order.
pub fn links(text: &str) -> Vec<Link> {
    let mut out = vec![];
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let lower = text.to_ascii_lowercase();
    let mut i = 0;
    while i < chars.len() {
        let (byte, _) = chars[i];
        let starts = ["https://", "http://", "www."]
            .iter()
            .any(|p| lower[byte..].starts_with(p));
        // "awww.example.com" is a word, not a link.
        let glued = lower[byte..].starts_with("www.")
            && i > 0
            && (chars[i - 1].1.is_alphanumeric() || chars[i - 1].1 == '_');
        if !starts || glued {
            i += 1;
            continue;
        }
        let end_byte = text[byte..]
            .find(|c: char| c.is_whitespace() || "<>\"".contains(c))
            .map(|n| byte + n)
            .unwrap_or(text.len());
        let candidate = trim_end(&text[byte..end_byte]);
        let length = candidate.chars().count();
        match href_of(candidate) {
            Some(href) if length > 0 => {
                out.push(Link {
                    start: i,
                    end: i + length,
                    href,
                });
                i += length;
            }
            _ => i += 1,
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hrefs(text: &str) -> Vec<String> {
        links(text).into_iter().map(|l| l.href).collect()
    }

    #[test]
    fn finds_links_like_the_web_app() {
        assert_eq!(
            hrefs("See https://example.com/a?b=1."),
            ["https://example.com/a?b=1"]
        );
        assert_eq!(hrefs("(at www.example.org)"), ["https://www.example.org"]);
        assert_eq!(
            hrefs("https://en.wikipedia.org/wiki/Foo_(bar)!"),
            ["https://en.wikipedia.org/wiki/Foo_(bar)"]
        );
        assert_eq!(
            hrefs("http://localhost:8183/x and ftp://example.com"),
            ["http://localhost:8183/x"]
        );
        assert!(hrefs("awww.example.com and https://nodot").is_empty());
        let found = links("é https://a.nl");
        assert_eq!((found[0].start, found[0].end), (2, 14));
    }
}
