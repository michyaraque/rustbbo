use crate::Error;
use crate::html::Element;

#[derive(Debug, Clone, PartialEq)]
pub struct Declaration {
    pub property: Box<str>,
    pub value: Box<str>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Compound {
    pub tag: Option<Box<str>>,
    pub ids: Vec<Box<str>>,
    pub classes: Vec<Box<str>>,
    pub attributes: Vec<(Box<str>, Box<str>)>,
    pub state: Option<Box<str>>,
    pub root: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Rule {
    pub selector: Vec<Compound>,
    pub specificity: (u16, u16, u16),
    pub declarations: Vec<Declaration>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Sheet {
    pub rules: Vec<Rule>,
}

const MOST_RULES: usize = 5_000;
const MOST_DECLARATIONS: usize = 100_000;
const LONGEST_VALUE: usize = 10_000;
const STATES: [&str; 4] = ["hover", "active", "disabled", "selected"];

fn strip_comments(source: &str) -> String {
    let mut out = String::with_capacity(source.len());
    let mut rest = source;
    while let Some(start) = rest.find("/*") {
        out.push_str(&rest[..start]);
        rest = rest[start..].find("*/").map_or("", |end| &rest[start + end + 2..]);
    }
    out.push_str(rest);
    out
}

fn compound(text: &str) -> Result<Compound, Error> {
    let invalid = || Error::Css(format!("unsupported selector `{text}`"));
    if text == ":root" {
        return Ok(Compound { root: true, ..Compound::default() });
    }
    let mut c = Compound::default();
    let mut rest = text;
    let tag_end = rest.find(['.', '[', ':', '#']).unwrap_or(rest.len());
    if tag_end > 0 && &rest[..tag_end] != "*" {
        if !rest[..tag_end].chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_') {
            return Err(invalid());
        }
        c.tag = Some(rest[..tag_end].into());
    }
    rest = &rest[tag_end..];
    while !rest.is_empty() {
        let end = rest[1..].find(['.', '[', ':', '#']).map_or(rest.len(), |i| i + 1);
        let (part, tail) = rest.split_at(end);
        match part.as_bytes()[0] {
            b'.' => c.classes.push(part[1..].into()),
            b'#' => c.ids.push(part[1..].into()),
            b'[' => {
                let inner = part.strip_prefix('[').and_then(|p| p.strip_suffix(']')).ok_or_else(invalid)?;
                let (key, value) = inner.split_once('=').ok_or_else(invalid)?;
                c.attributes.push((key.trim().into(), value.trim().trim_matches(['"', '\'']).into()));
            }
            b':' if STATES.contains(&&part[1..]) => c.state = Some(part[1..].into()),
            _ => return Err(invalid()),
        }
        rest = tail;
    }
    Ok(c)
}

pub fn declarations(block: &str) -> Result<Vec<Declaration>, Error> {
    block
        .split(';')
        .map(str::trim)
        .filter(|d| !d.is_empty())
        .map(|d| {
            let (property, value) = d.split_once(':').ok_or_else(|| Error::Css(format!("declaration without value `{d}`")))?;
            Ok(Declaration { property: property.trim().into(), value: value.trim().into() })
        })
        .collect()
}

pub fn parse(source: &str) -> Result<Sheet, Error> {
    let source = strip_comments(source);
    let mut sheet = Sheet::default();
    let mut rest = source.as_str();
    let mut declared = 0;
    while let Some(open) = rest.find('{') {
        let close = rest[open..].find('}').map(|i| open + i).ok_or_else(|| Error::Css("unclosed block".into()))?;
        let decls = declarations(&rest[open + 1..close])?;
        for selector in rest[..open].split(',').map(str::trim).filter(|s| !s.is_empty()) {
            declared += decls.len();
            if sheet.rules.len() >= MOST_RULES || declared > MOST_DECLARATIONS {
                return Err(Error::Css("the style is too large".into()));
            }
            let parts = selector.split_whitespace().map(compound).collect::<Result<Vec<_>, _>>()?;
            let ids = parts.iter().map(|c| c.ids.len()).sum::<usize>();
            let classes = parts.iter().map(|c| c.classes.len() + c.attributes.len() + usize::from(c.state.is_some())).sum::<usize>();
            let tags = parts.iter().filter(|c| c.tag.is_some()).count();
            sheet.rules.push(Rule { selector: parts, specificity: (ids as u16, classes as u16, tags as u16), declarations: decls.clone() });
        }
        rest = &rest[close + 1..];
    }
    if !rest.trim().is_empty() {
        return Err(Error::Css(format!("trailing text `{}`", rest.trim())));
    }
    Ok(sheet)
}

#[derive(Debug, Clone, Copy)]
pub struct Cascade<'a> {
    pub base: &'a Sheet,
    pub author: [&'a Sheet; 2],
}

impl<'a> Cascade<'a> {
    fn author_rules(self) -> impl Iterator<Item = &'a Rule> {
        self.author.into_iter().flat_map(|sheet| &sheet.rules)
    }

    pub fn matching(self, element: &Element, ancestors: &[&Element]) -> Vec<&'a Rule> {
        let mut base: Vec<&Rule> = self.base.rules.iter().filter(|r| r.matches(element, ancestors)).collect();
        let mut author: Vec<&Rule> = self.author_rules().filter(|r| r.matches(element, ancestors)).collect();
        base.sort_by_key(|r| r.specificity);
        author.sort_by_key(|r| r.specificity);
        base.append(&mut author);
        base
    }

    pub fn variables(self) -> impl Iterator<Item = &'a Declaration> {
        self.base.rules.iter().chain(self.author_rules()).filter(|r| r.selector.iter().any(|c| c.root)).flat_map(|r| &r.declarations)
    }
}

pub fn substitute(value: &str, variables: &[(&str, &str)]) -> Result<String, Error> {
    let mut out = String::with_capacity(value.len());
    let mut rest = value;
    while let Some(start) = rest.find("var(") {
        let end = rest[start..].find(')').map(|e| start + e).ok_or_else(|| Error::Css(format!("unclosed var() in `{value}`")))?;
        let name = rest[start + 4..end].trim();
        let found = variables.iter().rev().find(|(k, _)| *k == name).map(|(_, v)| *v);
        out.push_str(&rest[..start]);
        out.push_str(found.ok_or_else(|| Error::Css(format!("undefined variable `{name}`")))?);
        rest = &rest[end + 1..];
        if out.len() > LONGEST_VALUE {
            return Err(Error::Css("a value is too long".into()));
        }
    }
    out.push_str(rest);
    Ok(out)
}

impl Compound {
    fn matches(&self, element: &Element) -> bool {
        !self.root
            && self.tag.as_deref().is_none_or(|t| t == &*element.tag)
            && self.ids.iter().all(|i| element.attr("id") == Some(i))
            && self.classes.iter().all(|c| element.classes().any(|e| e == &**c))
            && self.attributes.iter().all(|(k, v)| element.attr(k) == Some(v))
    }
}

impl Rule {
    pub fn matches(&self, element: &Element, ancestors: &[&Element]) -> bool {
        let Some((subject, rest)) = self.selector.split_last() else { return false };
        if !subject.matches(element) {
            return false;
        }
        let mut up = ancestors.iter().rev();
        rest.iter().rev().all(|part| up.by_ref().any(|a| part.matches(a)))
    }

    pub fn state(&self) -> Option<&str> {
        self.selector.last().and_then(|c| c.state.as_deref())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::html;

    #[test]
    fn parses_rules_selector_lists_and_specificity() {
        let sheet = parse("/* c */ footer button, .x[name=ok]:hover { width: 60px; height: 21px }").unwrap();
        assert_eq!(sheet.rules.len(), 2);
        assert_eq!(sheet.rules[0].specificity, (0, 0, 2));
        assert_eq!(sheet.rules[1].specificity, (0, 3, 0));
        assert_eq!(sheet.rules[1].state(), Some("hover"));
        assert_eq!(&*sheet.rules[0].declarations[1].value, "21px");
    }

    #[test]
    fn matches_descendants_classes_and_names() {
        let roots = html::parse("<footer><ui-button class=\"thick\" name=\"ok\"/></footer>").unwrap();
        let footer = &roots[0];
        let button = footer.elements().next().unwrap();
        let rule = |s: &str| parse(&format!("{s} {{ width: 1px }}")).unwrap().rules.remove(0);
        assert!(rule("footer ui-button").matches(button, &[footer]));
        assert!(rule(".thick[name=ok]").matches(button, &[footer]));
        assert!(!rule("section ui-button").matches(button, &[footer]));
        let roots = html::parse("<ui-label id=\"_BTN_TEXT\"/>").unwrap();
        assert!(rule("#_BTN_TEXT").matches(&roots[0], &[]));
        let roots = html::parse("<input type=\"checkbox\"/>").unwrap();
        assert!(rule("input[type=checkbox]").matches(&roots[0], &[]));
        assert!(!rule("input[type=radio]").matches(&roots[0], &[]));
        assert_eq!(rule("#_BTN_TEXT").specificity, (1, 0, 0));
    }

    #[test]
    fn root_variables_substitute_and_never_match_elements() {
        let sheet = parse(":root { --button: 101; --gap: 4px } ui-button { --skin-style: var(--button) }").unwrap();
        let none = Sheet::default();
        let cascade = Cascade { base: &none, author: [&none, &sheet] };
        let vars: Vec<(&str, &str)> = cascade.variables().map(|d| (&*d.property, &*d.value)).collect();
        assert_eq!(vars, [("--button", "101"), ("--gap", "4px")]);
        assert_eq!(substitute("var(--gap) var(--button)", &vars).unwrap(), "4px 101");
        assert!(substitute("var(--missing)", &vars).is_err());
        let roots = html::parse("<ui-button/>").unwrap();
        assert!(!sheet.rules[0].matches(&roots[0], &[]));
    }

    #[test]
    fn rejects_unsupported_selectors_and_broken_blocks() {
        assert!(parse("a > b { width: 1px }").is_err());
        assert!(parse("a:nth-child(2) { width: 1px }").is_err());
        assert!(parse("a { width: 1px").is_err());
    }
}
