pub const LINK_PATTERN: &str = "habbopages/";
pub const URL_VARIABLE: &str = "habbopages.url";
const SITE_HOST: &str = "www.habbo.";
const SITE_PATH: &str = "/gamedata/habbopages/";

pub fn page_of(link: &str) -> Option<String> {
    if !link.starts_with(LINK_PATTERN) {
        return None;
    }
    let mut parts = link.split('/');
    parts.next();
    let rest: Vec<&str> = parts.collect();
    (!rest.is_empty()).then(|| rest.join("/"))
}

fn from_site(url: &str) -> Option<usize> {
    let rest = url.strip_prefix("https:").or_else(|| url.strip_prefix("http:")).unwrap_or(url);
    let host = rest.strip_prefix("//")?.strip_prefix(SITE_HOST)?;
    let tld = host.find(|c: char| !(c.is_ascii_lowercase() || c == '.'))?;
    if tld == 0 || !host[tld..].starts_with(SITE_PATH) {
        return None;
    }
    Some(url.len() - host.len() + tld + SITE_PATH.len())
}

pub fn page_url(base: &str, page: &str, copy: &str) -> String {
    let address = format!("{base}{page}");
    match from_site(&address) {
        Some(end) if !copy.is_empty() => format!("{}{SITE_PATH}{}", copy.trim_end_matches('/'), &address[end..]),
        _ => address,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page {
    pub caption: String,
    pub html: String,
}

impl Page {
    pub fn parse(content: &str) -> Self {
        let mut lines = Vec::new();
        let mut rest = content;
        while let Some(i) = rest.find(['\n', '\r']) {
            lines.push(&rest[..i]);
            let skip = if rest[i..].starts_with("\n\r") { 2 } else { 1 };
            rest = &rest[i + skip..];
        }
        lines.push(rest);
        let caption = lines.first().copied().unwrap_or_default().to_string();
        Self { caption, html: lines[1..].concat() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_name_the_page_after_the_pattern() {
        assert_eq!(page_of("habbopages/chat/commands").as_deref(), Some("chat/commands"));
        assert_eq!(page_of("habbopages/"), Some(String::new()));
        assert_eq!(page_of("navigator/home"), None);
    }

    #[test]
    fn site_pages_come_from_the_gamedata_copy() {
        let base = "https://www.habbo.example.test/gamedata/habbopages/";
        assert_eq!(page_url(base, "chat/commands", "https://copy.test/"), "https://copy.test/gamedata/habbopages/chat/commands");
        assert_eq!(page_url(base, "chat/commands", ""), format!("{base}chat/commands"));
        assert_eq!(page_url("https://other.test/pages/", "x", "https://copy.test"), "https://other.test/pages/x");
    }

    #[test]
    fn the_first_line_is_the_caption_and_the_rest_is_joined_html() {
        let page = Page::parse("Title\n<p>a</p>\r\n<p>b</p>\n\r<p>c</p>");
        assert_eq!(page.caption, "Title");
        assert_eq!(page.html, "<p>a</p><p>b</p><p>c</p>");
    }
}
