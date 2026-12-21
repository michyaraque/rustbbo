const BREAK: char = '\r';

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    pub html: String,
    pub quoted: bool,
}

pub fn quoted_line(line: &str) -> Option<&str> {
    let rest = line.strip_prefix('>')?;
    Some(rest.strip_prefix(' ').unwrap_or(rest))
}

fn escape(text: &str, out: &mut String) {
    for c in text.chars() {
        match c {
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            other => out.push(other),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Token {
    start: usize,
    end: usize,
    symbol: char,
}

fn token_at(text: &str, start: usize) -> Option<Token> {
    let rest = &text[start..];
    let body = rest.strip_prefix('\\').unwrap_or(rest);
    let symbol = body.chars().next()?;
    let length = match symbol {
        '*' | '_' => body[1..].find(symbol).filter(|inner| *inner > 0).map(|inner| inner + 2)?,
        '@' => Some(body[1..].find(char::is_whitespace).unwrap_or(body.len() - 1)).filter(|name| *name > 0).map(|name| name + 1)?,
        _ => return None,
    };
    let prefix = rest.len() - body.len();
    Some(Token { start, end: start + prefix + length, symbol: if prefix > 0 { '\\' } else { symbol } })
}

fn next_token(text: &str) -> Option<Token> {
    text.char_indices().filter(|(_, c)| matches!(c, '\\' | '*' | '_' | '@')).find_map(|(at, _)| token_at(text, at))
}

fn format_line(mut text: &str, out: &mut String) {
    while let Some(token) = next_token(text) {
        escape(&text[..token.start], out);
        let inner = |symbol: char| &text[token.start + symbol.len_utf8()..token.end - symbol.len_utf8()];
        match token.symbol {
            '*' => {
                out.push_str(" <b>");
                format_line(inner('*'), out);
                out.push_str("</b> ");
            }
            '_' => {
                out.push_str(" <i>");
                format_line(inner('_'), out);
                out.push_str("</i> ");
            }
            '@' if token.start == 0 || text[..token.start].ends_with(' ') => {
                out.push_str("<u>");
                escape(&text[token.start + 1..token.end], out);
                out.push_str("</u>");
            }
            symbol => {
                if symbol == '@' {
                    out.push('@');
                }
                let after = token.start + symbol.len_utf8();
                let Some(literal) = text[after..].chars().next() else { return };
                out.push(literal);
                text = &text[after + literal.len_utf8()..];
                continue;
            }
        }
        text = &text[token.end..];
    }
    escape(text, out);
}

pub fn blocks(text: &str) -> Vec<Block> {
    let mut blocks = Vec::new();
    let mut block = Block { html: String::new(), quoted: false };
    for line in text.split(BREAK) {
        let quote = quoted_line(line);
        if quote.is_some() != block.quoted {
            blocks.push(std::mem::replace(&mut block, Block { html: String::new(), quoted: quote.is_some() }));
        } else if !block.html.is_empty() {
            block.html.push('\n');
        }
        format_line(quote.unwrap_or(line), &mut block.html);
    }
    blocks.push(block);
    blocks
}

#[cfg(test)]
mod tests {
    use super::*;

    fn formatted(text: &str) -> String {
        let mut out = String::new();
        format_line(text, &mut out);
        out
    }

    #[test]
    fn stars_and_underscores_format_and_names_are_underlined() {
        assert_eq!(formatted("a *bold* move"), "a  <b>bold</b>  move");
        assert_eq!(formatted("_so *very* much_"), " <i>so  <b>very</b>  much</i> ");
        assert_eq!(formatted("hi @Alma!"), "hi <u>Alma!</u>");
        assert_eq!(formatted("mail@place"), "mail@place");
        assert_eq!(formatted("1 < 2 > 0"), "1 &lt; 2 &gt; 0");
        assert_eq!((formatted("lone * star"), formatted("**")), ("lone * star".into(), "**".into()));
    }

    #[test]
    fn a_backslash_keeps_the_symbol() {
        assert_eq!(formatted("\\*plain*"), "*plain*");
        assert_eq!(formatted("\\@Alma"), "@Alma");
    }

    #[test]
    fn quoted_lines_become_their_own_blocks() {
        let block = |html: &str, quoted| Block { html: html.into(), quoted };
        assert_eq!(blocks("one\rtwo"), [block("one\ntwo", false)]);
        assert_eq!(blocks("> said\r>more\rreply"), [block("", false), block("said\nmore", true), block("reply", false)]);
    }
}
