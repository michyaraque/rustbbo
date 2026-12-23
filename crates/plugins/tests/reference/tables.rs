//! The pieces of a page.

use std::collections::BTreeSet;
use std::fmt::Write;

use crate::source::{Method, Row};

fn cell(text: &str) -> String {
    text.replace('|', "\\|")
}

/// A page that is being written.
#[derive(Default)]
pub struct Sheet(String);

impl Sheet {
    pub fn titled(title: &str, about: &str) -> Self {
        let mut sheet = Self::default();
        sheet.title(1, title);
        sheet.text(about);
        sheet
    }

    pub fn title(&mut self, level: usize, title: &str) {
        let _ = writeln!(self.0, "{} {title}\n", "#".repeat(level));
    }

    pub fn text(&mut self, text: &str) {
        if !text.is_empty() {
            let _ = writeln!(self.0, "{text}\n");
        }
    }

    pub fn table(&mut self, heads: &[&str], rows: impl IntoIterator<Item = Vec<String>>) {
        let rows: Vec<String> = rows.into_iter().map(|row| row.iter().map(|text| cell(text)).collect::<Vec<_>>().join(" | ")).collect();
        if rows.is_empty() {
            return;
        }
        let _ = writeln!(self.0, "| {} |\n|{}", heads.join(" | "), "---|".repeat(heads.len()));
        for row in rows {
            let _ = writeln!(self.0, "| {row} |");
        }
        self.0.push('\n');
    }

    pub fn rows(&mut self, head: &str, rows: &[Row]) {
        self.table(&[head, "What it is"], rows.iter().map(|row| vec![code(&row.code), row.help.clone()]));
    }

    pub fn methods(&mut self, owner: &str, methods: &[&Method]) {
        let called = |method: &Method| if method.is_on_a_value { method.row.code.clone() } else { format!("{owner}::{}", method.row.code) };
        let rows: Vec<_> =
            methods.iter().map(|method| (code(&called(method)), method.row.help.clone(), needs(&method.needs, ""))).collect();
        if rows.iter().all(|(_, _, needs)| needs.is_empty()) {
            self.table(&["Method", "What it does"], rows.into_iter().map(|(code, help, _)| vec![code, help]));
        } else {
            self.table(&["Method", "What it does", "Permission"], rows.into_iter().map(|(code, help, needs)| vec![code, help, needs]));
        }
    }

    pub fn finish(self) -> String {
        format!("{}\n", self.0.trim_end())
    }
}

pub fn code(text: &str) -> String {
    format!("`{text}`")
}

/// The name GitHub gives to a title of one word.
pub fn link(name: &str, page: &str) -> String {
    format!("[{name}]({page}#{})", name.to_lowercase())
}

pub fn needs(permissions: &BTreeSet<&'static str>, folder: &str) -> String {
    let page = format!("{folder}permissions.md");
    permissions.iter().map(|name| link(name, &page)).collect::<Vec<_>>().join(", ")
}
