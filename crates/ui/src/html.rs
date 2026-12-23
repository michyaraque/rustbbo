#[derive(Debug, Clone, Default, PartialEq)]
pub struct StyleSheet {
    styles: Vec<(String, Vec<(String, String)>)>,
}

fn camel_case(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    let mut chars = name.chars().peekable();
    while let Some(c) = chars.next() {
        match chars.peek() {
            Some(&next) if c == '-' && next.is_ascii_lowercase() => {
                out.push(next.to_ascii_uppercase());
                chars.next();
            }
            _ => out.push(c),
        }
    }
    out
}

impl StyleSheet {
    pub fn parse(css: &str) -> Self {
        let mut sheet = Self::default();
        let mut rest = css;
        while let Some(open) = rest.find('{') {
            let Some(close) = rest[open..].find('}').map(|c| open + c) else { break };
            let selector = rest[..open].trim();
            let body = &rest[open + 1..close];
            rest = &rest[close + 1..];
            if selector.is_empty() {
                continue;
            }
            let properties = body
                .split(';')
                .filter_map(|declaration| {
                    let mut parts = declaration.split(':');
                    let (name, value) = (parts.next()?.trim(), parts.next()?.trim());
                    (!name.is_empty() && !value.is_empty()).then(|| (camel_case(name), value.to_string()))
                })
                .collect();
            sheet.set(selector, properties);
        }
        sheet
    }

    pub fn set(&mut self, selector: &str, properties: Vec<(String, String)>) {
        match self.styles.iter_mut().find(|(s, _)| s == selector) {
            Some(entry) => entry.1 = properties,
            None => self.styles.push((selector.to_string(), properties)),
        }
    }

    pub fn style(&self, selector: &str) -> Option<&[(String, String)]> {
        self.styles.iter().find(|(s, _)| s == selector).map(|(_, p)| p.as_slice())
    }

    pub fn property(&self, selector: &str, name: &str) -> Option<&str> {
        self.style(selector)?.iter().find(|(n, _)| n == name).map(|(_, v)| v.as_str())
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
struct RunState {
    bold: Option<bool>,
    italic: Option<bool>,
    underline: Option<bool>,
    color: Option<u32>,
    href: Option<String>,
    css_class: Option<String>,
    selectors: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Run {
    pub text: String,
    pub start: usize,
    pub end: usize,
    bold: Option<bool>,
    italic: Option<bool>,
    underline: Option<bool>,
    color: Option<u32>,
    pub href: Option<String>,
    css_class: Option<String>,
    selectors: Vec<String>,
}

impl Run {
    fn new(text: String, start: usize, state: &RunState) -> Self {
        let end = start + text.encode_utf16().count();
        Self {
            text,
            start,
            end,
            bold: state.bold,
            italic: state.italic,
            underline: state.underline,
            color: state.color,
            href: state.href.clone(),
            css_class: state.css_class.clone(),
            selectors: state.selectors.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Image {
    pub start: usize,
    pub src: String,
    pub width: Option<f64>,
    pub height: Option<f64>,
    pub align_right: bool,
    pub hspace: f64,
    pub vspace: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Link {
    pub start: usize,
    pub end: usize,
    pub href: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Parsed {
    pub text: String,
    pub runs: Vec<Run>,
    pub links: Vec<Link>,
    pub images: Vec<Image>,
    pub has_formatting: bool,
}

struct Open {
    tag: String,
    state: RunState,
    breaks_line_on_close: bool,
}

const INLINE_TAGS: [&str; 7] = ["a", "b", "i", "u", "font", "span", "textformat"];

fn tokens(html: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut at = 0;
    while at < html.len() {
        let rest = &html[at..];
        if let Some(inner) = rest.strip_prefix('<') {
            match inner.find('>') {
                Some(close) if close > 0 => {
                    out.push(&rest[..close + 2]);
                    at += close + 2;
                }
                _ => at += 1,
            }
            continue;
        }
        let len = rest.find('<').unwrap_or(rest.len());
        out.push(&rest[..len]);
        at += len;
    }
    out
}

struct Tag<'a> {
    closing: bool,
    name: String,
    attributes: &'a str,
}

fn tag(token: &str) -> Option<Tag<'_>> {
    let inner = token.strip_prefix('<')?.strip_suffix('>')?;
    let inner = inner.trim_start();
    let (closing, inner) = match inner.strip_prefix('/') {
        Some(rest) => (true, rest.trim_start()),
        None => (false, inner),
    };
    let end = inner.find(|c: char| !c.is_ascii_alphanumeric()).unwrap_or(inner.len());
    if end == 0 {
        return None;
    }
    Some(Tag { closing, name: inner[..end].to_ascii_lowercase(), attributes: &inner[end..] })
}

fn word_attribute_start(attributes: &str, name: &str) -> Option<usize> {
    let lower = attributes.to_ascii_lowercase();
    let bytes = lower.as_bytes();
    let mut from = 0;
    while let Some(i) = lower[from..].find(name).map(|i| from + i) {
        let boundary = i == 0 || !(bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'_');
        let after = lower[i + name.len()..].trim_start();
        if boundary && after.starts_with('=') {
            return Some(i + name.len());
        }
        from = i + name.len();
    }
    None
}

fn after_equals<'a>(attributes: &'a str, name: &str) -> Option<&'a str> {
    let at = word_attribute_start(attributes, name)?;
    Some(attributes[at..].trim_start().strip_prefix('=')?.trim_start())
}

fn quoted_attribute<'a>(attributes: &'a str, name: &str) -> Option<&'a str> {
    let body = after_equals(attributes, name)?.strip_prefix(['"', '\''])?;
    let end = body.find(['"', '\''])?;
    Some(&body[..end]).filter(|v| !v.is_empty())
}

fn loose_attribute<'a>(attributes: &'a str, name: &str) -> Option<&'a str> {
    let value = after_equals(attributes, name)?;
    let value = value.strip_prefix(['"', '\'']).unwrap_or(value);
    let end = value.find(['"', '\'', '>']).unwrap_or(value.len());
    let end = value[..end].find(char::is_whitespace).unwrap_or(end);
    Some(&value[..end]).filter(|v| !v.is_empty())
}

fn image_attribute(attributes: &str, name: &str) -> Option<String> {
    let trimmed = attributes.trim_end();
    let attributes = trimmed.strip_suffix('/').unwrap_or(trimmed);
    let value = after_equals(attributes, name)?;
    let raw = match value.chars().next() {
        Some(q @ ('"' | '\'')) => {
            let body = &value[1..];
            &body[..body.find(q)?]
        }
        _ => &value[..value.find(|c: char| c.is_whitespace() || c == '>').unwrap_or(value.len())],
    };
    Some(decode_entities(raw))
}

fn number_attribute(attributes: &str, name: &str) -> Option<f64> {
    let value = image_attribute(attributes, name)?;
    let value = value.trim();
    if value.is_empty() {
        return None;
    }
    value.parse::<f64>().ok().filter(|n| n.is_finite() && *n >= 0.0)
}

pub fn parse_hex_color(value: &str) -> Option<u32> {
    let value = value.trim();
    let digits = value.strip_prefix('#').unwrap_or(value);
    (digits.len() == 6 && digits.chars().all(|c| c.is_ascii_hexdigit())).then(|| u32::from_str_radix(digits, 16).ok()).flatten()
}

pub fn decode_entities(text: &str) -> String {
    const ENTITIES: [(&str, &str); 7] =
        [("&nbsp;", " "), ("&lt;", "<"), ("&gt;", ">"), ("&quot;", "\""), ("&#39;", "'"), ("&apos;", "'"), ("&amp;", "&")];
    if !text.contains('&') {
        return text.to_string();
    }
    ENTITIES.iter().fold(text.to_string(), |out, (entity, plain)| replace_all_ignore_case(&out, entity, plain))
}

fn replace_all_ignore_case(text: &str, needle: &str, with: &str) -> String {
    let lower = text.to_ascii_lowercase();
    let mut out = String::with_capacity(text.len());
    let mut from = 0;
    while let Some(i) = lower[from..].find(needle).map(|i| from + i) {
        out.push_str(&text[from..i]);
        out.push_str(with);
        from = i + needle.len();
    }
    out.push_str(&text[from..]);
    out
}

fn utf16_len(text: &str) -> usize {
    text.encode_utf16().count()
}

pub fn parse(html: &str, sheet: Option<&StyleSheet>) -> Parsed {
    let mut parsed = Parsed::default();
    let mut open: Vec<Open> = Vec::new();
    let mut state = RunState::default();
    let mut length = 0;
    for token in tokens(html) {
        if token.starts_with('<') {
            let Some(Tag { closing, name, attributes }) = tag(token) else { continue };
            let styled = sheet.and_then(|s| s.style(&name));
            let class = quoted_attribute(attributes, "class").map(str::to_string);
            let mut selectors = vec![name.clone()];
            if let Some(class) = &class {
                selectors.push(format!(".{class}"));
                selectors.push(format!("{name}.{class}"));
            }
            if !closing && name == "img" {
                if let Some(src) = image_attribute(attributes, "src").filter(|s| !s.is_empty()) {
                    parsed.images.push(Image {
                        start: length,
                        src,
                        width: number_attribute(attributes, "width"),
                        height: number_attribute(attributes, "height"),
                        align_right: image_attribute(attributes, "align").is_some_and(|a| a.eq_ignore_ascii_case("right")),
                        hspace: number_attribute(attributes, "hspace").unwrap_or(8.0),
                        vspace: number_attribute(attributes, "vspace").unwrap_or(8.0),
                    });
                    parsed.has_formatting = true;
                }
                continue;
            }
            if !closing && name == "br" {
                parsed.has_formatting = true;
                parsed.runs.push(Run::new("\n".into(), length, &state));
                parsed.text.push('\n');
                length += 1;
                continue;
            }
            if !closing && name == "p" {
                parsed.has_formatting = true;
                let next = RunState { css_class: class.clone().or_else(|| state.css_class.clone()), selectors, ..state.clone() };
                open.push(Open { tag: name, state: state.clone(), breaks_line_on_close: true });
                state = next;
                continue;
            }
            if closing {
                if let Some(i) = open.iter().rposition(|o| o.tag == name) {
                    let entry = open.remove(i);
                    if entry.breaks_line_on_close {
                        parsed.runs.push(Run::new("\n".into(), length, &state));
                        parsed.text.push('\n');
                        length += 1;
                    }
                    state = entry.state;
                }
                continue;
            }
            if class.is_some() || styled.is_some() || matches!(name.as_str(), "span" | "h1" | "h2" | "h3") {
                parsed.has_formatting = true;
            }
            let block = styled.is_some()
                && !INLINE_TAGS.contains(&name.as_str())
                && !sheet.and_then(|s| s.property(&name, "display")).is_some_and(|d| d.eq_ignore_ascii_case("inline"));
            open.push(Open { tag: name.clone(), state: state.clone(), breaks_line_on_close: block });
            match name.as_str() {
                "b" | "strong" => {
                    parsed.has_formatting = true;
                    state.bold = Some(true);
                }
                "i" | "em" => {
                    parsed.has_formatting = true;
                    state.italic = Some(true);
                }
                "u" => {
                    parsed.has_formatting = true;
                    state.underline = Some(true);
                }
                "font" => {
                    if let Some(color) = loose_attribute(attributes, "color") {
                        parsed.has_formatting = true;
                        state.color = parse_hex_color(color);
                    }
                }
                "a" => {
                    parsed.has_formatting = true;
                    let href = quoted_attribute(attributes, "href");
                    state.href = href.map(|h| h.strip_prefix("event:").unwrap_or(h).to_string());
                }
                _ => {}
            }
            if class.is_some() {
                state.css_class = class;
            }
            state.selectors = selectors;
            continue;
        }
        let text = decode_entities(token);
        if text.is_empty() {
            continue;
        }
        let start = length;
        length += utf16_len(&text);
        if let Some(href) = &state.href {
            parsed.links.push(Link { start, end: length, href: href.clone() });
        }
        parsed.text.push_str(&text);
        parsed.runs.push(Run::new(text, start, &state));
    }
    parsed
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct RunStyle {
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub color: u32,
    pub href: Option<String>,
    pub css_class: Option<String>,
    pub font_family: String,
    pub font_size: f64,
    pub leading: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StyledRun {
    pub text: String,
    pub start: usize,
    pub end: usize,
    pub style: RunStyle,
}

fn lookup<'a>(run: &Run, name: &str, sheet: &'a StyleSheet) -> Option<&'a str> {
    let element = run.selectors.iter().find(|s| !s.starts_with('.') && !s.contains(':') && !s.contains('.'));
    let class = run.css_class.as_ref().map(|c| format!(".{c}"));
    let element_class = element.zip(run.css_class.as_ref()).map(|(e, c)| format!("{e}.{c}"));
    let link = run.href.as_ref().map(|_| element.map_or_else(|| "a:link".to_string(), |e| format!("{e}:link")));
    element_class
        .and_then(|s| sheet.property(&s, name))
        .or_else(|| class.and_then(|s| sheet.property(&s, name)))
        .or_else(|| link.and_then(|s| sheet.property(&s, name)))
        .or_else(|| run.href.as_ref().and_then(|_| sheet.property("a:link", name)))
        .or_else(|| element.and_then(|e| sheet.property(e, name)))
}

pub fn pixel_value(value: &str) -> Option<f64> {
    let value = value.trim();
    let unit = value.len().checked_sub(2).filter(|&i| value.is_char_boundary(i) && value[i..].eq_ignore_ascii_case("px"));
    let digits = unit.map_or(value, |i| &value[..i]).trim_end();
    let body = digits.strip_prefix('-').unwrap_or(digits);
    let mut parts = body.splitn(2, '.');
    let whole = parts.next().unwrap_or_default();
    let fraction = parts.next();
    let valid = !whole.is_empty()
        && whole.chars().all(|c| c.is_ascii_digit())
        && fraction.is_none_or(|f| !f.is_empty() && f.chars().all(|c| c.is_ascii_digit()));
    valid.then(|| digits.parse().ok()).flatten()
}

fn font_weight_bold(value: &str) -> Option<bool> {
    match value.trim().to_ascii_lowercase().as_str() {
        "bold" | "bolder" => Some(true),
        "normal" | "lighter" => Some(false),
        other => other.parse::<f64>().ok().filter(|n| n.is_finite()).map(|n| n >= 600.0),
    }
}

fn font_style_italic(value: &str) -> Option<bool> {
    match value.trim().to_ascii_lowercase().as_str() {
        "italic" | "oblique" => Some(true),
        "normal" => Some(false),
        _ => None,
    }
}

fn first_font_family(value: &str) -> Option<String> {
    let first = value.split(',').next().unwrap_or_default().trim();
    let first = first.strip_prefix(['"', '\'']).unwrap_or(first);
    let first = first.strip_suffix(['"', '\'']).unwrap_or(first);
    (!first.is_empty()).then(|| first.to_string())
}

pub fn resolve(parsed: &Parsed, base: &RunStyle, sheet: Option<&StyleSheet>) -> Vec<StyledRun> {
    if parsed.runs.is_empty() {
        let end = utf16_len(&parsed.text);
        return vec![StyledRun { text: parsed.text.clone(), start: 0, end, style: base.clone() }];
    }
    parsed
        .runs
        .iter()
        .map(|run| {
            let property = |name: &str| sheet.and_then(|s| lookup(run, name, s));
            let style = RunStyle {
                bold: run.bold.or_else(|| property("fontWeight").and_then(font_weight_bold)).unwrap_or(base.bold),
                italic: run.italic.or_else(|| property("fontStyle").and_then(font_style_italic)).unwrap_or(base.italic),
                underline: run.underline.unwrap_or_else(|| property("textDecoration") == Some("underline") || base.underline),
                color: run.color.unwrap_or_else(|| property("color").and_then(parse_hex_color).unwrap_or(base.color)),
                href: run.href.clone(),
                css_class: run.css_class.clone(),
                font_family: property("fontFamily").and_then(first_font_family).unwrap_or_else(|| base.font_family.clone()),
                font_size: property("fontSize").and_then(pixel_value).unwrap_or(base.font_size),
                leading: property("leading").and_then(pixel_value).unwrap_or(base.leading),
            };
            StyledRun { text: run.text.clone(), start: run.start, end: run.end, style }
        })
        .collect()
}

#[cfg(test)]
mod tests;
