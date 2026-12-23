use std::borrow::Cow;
use std::collections::HashMap;

use serde_json::{Map, Value};

const GLOBALS: &[&str] = &[
    "Object",
    "Math",
    "String",
    "Number",
    "Boolean",
    "Array",
    "JSON",
    "Reflect",
    "globalThis",
    "Error",
    "Promise",
    "Map",
    "Set",
    "WeakMap",
    "WeakSet",
    "undefined",
    "NaN",
    "Infinity",
    "parseInt",
    "parseFloat",
    "isNaN",
    "isFinite",
    "Date",
    "RegExp",
    "Symbol",
    "BigInt",
    "Uint8Array",
    "Int8Array",
    "Uint16Array",
    "Int16Array",
    "Uint32Array",
    "Int32Array",
    "Float32Array",
    "Float64Array",
    "ArrayBuffer",
    "DataView",
    "TextEncoder",
    "TextDecoder",
    "console",
    "window",
    "document",
    "navigator",
    "setTimeout",
    "clearTimeout",
    "setInterval",
    "clearInterval",
    "WebSocket",
    "URL",
    "queueMicrotask",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Normalized,
    Detail,
    Loose,
}

pub fn kind(value: &Value) -> Option<&str> {
    value.get("type").and_then(Value::as_str)
}

pub fn walk<'a>(value: &'a Value, visit: &mut impl FnMut(&'a Value)) {
    visit(value);
    match value {
        Value::Object(map) => {
            for child in map.values() {
                walk(child, visit);
            }
        }
        Value::Array(items) => {
            for child in items {
                walk(child, visit);
            }
        }
        _ => {}
    }
}

pub fn is_hashed(name: &str) -> bool {
    let bytes = name.as_bytes();
    bytes.len() >= 8
        && bytes[0] == b'_'
        && matches!(bytes[1], b'i' | b'r')
        && bytes[2..].iter().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

fn key_text(value: &Value) -> Option<Cow<'_, str>> {
    if let Some(name) = value.get("name").and_then(Value::as_str) {
        return Some(Cow::Borrowed(name));
    }
    match value.get("value") {
        Some(Value::String(text)) => Some(Cow::Borrowed(text)),
        Some(Value::Number(number)) => Some(Cow::Owned(number.to_string())),
        _ => None,
    }
}

fn write_json_string(out: &mut String, value: &str) {
    out.push('"');
    for character in value.chars() {
        match character {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0c}' => out.push_str("\\f"),
            character if (character as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", character as u32));
            }
            character => out.push(character),
        }
    }
    out.push('"');
}

struct Writer {
    mode: Mode,
    names: HashMap<String, usize>,
    out: String,
}

impl Writer {
    fn next_id(&mut self, key: String) -> usize {
        if let Some(id) = self.names.get(&key) {
            return *id;
        }
        let id = self.names.len();
        self.names.insert(key, id);
        id
    }

    fn identifier_token(&mut self, name: &str) -> String {
        if name == "undefined" {
            return "ID:$undefined".into();
        }
        if GLOBALS.contains(&name) {
            return format!("ID:{name}");
        }
        match self.mode {
            Mode::Loose => "ID".into(),
            Mode::Detail => format!("ID:v{}", self.next_id(format!("v:{name}"))),
            Mode::Normalized => format!("ID:n{}", self.next_id(format!("n:{name}"))),
        }
    }

    fn property_token(&mut self, name: &str) -> String {
        match self.mode {
            Mode::Loose => format!("M:{}", if name.starts_with('_') { "_" } else { name }),
            Mode::Detail => {
                if name.starts_with('_') {
                    format!("M:p{}", self.next_id(format!("_:{name}")))
                } else {
                    format!("M:{name}")
                }
            }
            Mode::Normalized => format!("M:n{}", self.next_id(format!("n:{name}"))),
        }
    }

    fn key_token(&mut self, name: &str) -> String {
        match self.mode {
            Mode::Loose => format!("K:{}", if name.starts_with('_') { "_" } else { name }),
            Mode::Detail => {
                if name.starts_with('_') {
                    format!("K:p{}", self.next_id(format!("_:{name}")))
                } else {
                    format!("K:{name}")
                }
            }
            Mode::Normalized => format!("K:n{}", self.next_id(format!("n:{name}"))),
        }
    }

    fn write_value(&mut self, value: &Value) {
        match value {
            Value::Null => self.out.push_str("null"),
            Value::Bool(value) => self.out.push_str(if *value { "true" } else { "false" }),
            Value::Number(value) => self.out.push_str(&value.to_string()),
            Value::String(value) => write_json_string(&mut self.out, value),
            Value::Array(items) => {
                self.out.push('[');
                for (index, item) in items.iter().enumerate() {
                    if index > 0 {
                        self.out.push(',');
                    }
                    self.write_value(item);
                }
                self.out.push(']');
            }
            Value::Object(map) => {
                let Some(node_type) = map.get("type").and_then(Value::as_str) else {
                    self.write_plain_object(map);
                    return;
                };
                match node_type {
                    "Identifier" => {
                        let name = map.get("name").and_then(Value::as_str).unwrap_or("");
                        let token = self.identifier_token(name);
                        write_json_string(&mut self.out, &token);
                    }
                    "Literal" => self.write_literal(map),
                    "StaticBlock" => self.out.push_str("null"),
                    _ => self.write_node(map, node_type),
                }
            }
        }
    }

    fn write_plain_object(&mut self, map: &Map<String, Value>) {
        self.out.push('{');
        let mut first = true;
        for (key, child) in map {
            if matches!(key.as_str(), "start" | "end" | "loc" | "range" | "raw") {
                continue;
            }
            if !first {
                self.out.push(',');
            }
            first = false;
            write_json_string(&mut self.out, key);
            self.out.push(':');
            self.write_value(child);
        }
        self.out.push('}');
    }

    fn write_literal(&mut self, map: &Map<String, Value>) {
        self.out.push_str("{\"type\":\"Literal\"");
        if let Some(regex) = map.get("regex").filter(|value| !value.is_null()) {
            self.out.push_str(",\"regex\":");
            self.write_value(regex);
        } else if let Some(bigint) = map.get("bigint").filter(|value| !value.is_null()) {
            self.out.push_str(",\"value\":");
            self.write_value(bigint);
            self.out.push_str(",\"bigint\":true");
        } else if let Some(value) = map.get("value") {
            self.out.push_str(",\"value\":");
            if value.as_str().is_some_and(is_hashed) {
                write_json_string(&mut self.out, "<hashed>");
                self.out.push('}');
                return;
            }
            self.write_value(value);
        }
        self.out.push('}');
    }

    fn write_node(&mut self, map: &Map<String, Value>, node_type: &str) {
        self.out.push_str("{\"type\":");
        write_json_string(&mut self.out, node_type);
        let computed = map.get("computed").and_then(Value::as_bool).unwrap_or(false);
        for (key, value) in map {
            if matches!(key.as_str(), "type" | "start" | "end" | "loc" | "range" | "raw") {
                continue;
            }
            self.out.push(',');
            write_json_string(&mut self.out, key);
            self.out.push(':');
            if key == "superClass" {
                if value.is_null() {
                    self.out.push_str("null");
                } else {
                    write_json_string(&mut self.out, "B");
                }
            } else if node_type == "MemberExpression" && key == "property" && !computed {
                let name = key_text(value).unwrap_or_default();
                let token = self.property_token(&name);
                write_json_string(&mut self.out, &token);
            } else if matches!(node_type, "Property" | "MethodDefinition" | "PropertyDefinition") && key == "key" && !computed {
                let name = key_text(value).unwrap_or_default();
                let token = self.key_token(&name);
                write_json_string(&mut self.out, &token);
            } else {
                self.write_value(value);
            }
        }
        self.out.push('}');
    }
}

pub fn canonicalize(nodes: &[&Value], mode: Mode) -> String {
    let mut writer = Writer { mode, names: HashMap::new(), out: String::new() };
    writer.out.push('[');
    for (index, node) in nodes.iter().enumerate() {
        if index > 0 {
            writer.out.push(',');
        }
        writer.write_value(node);
    }
    writer.out.push(']');
    writer.out
}

pub fn tokenize(text: &str) -> Vec<String> {
    let characters: Vec<char> = text.chars().collect();
    let mut tokens = Vec::new();
    let mut index = 0;
    while index < characters.len() {
        let character = characters[index];
        if character.is_whitespace() {
            index += 1;
        } else if character == '"' {
            let start = index;
            index += 1;
            let mut escaped = false;
            while index < characters.len() {
                let current = characters[index];
                index += 1;
                if escaped {
                    escaped = false;
                } else if current == '\\' {
                    escaped = true;
                } else if current == '"' {
                    break;
                }
            }
            tokens.push(characters[start..index].iter().collect());
        } else if character.is_ascii_alphabetic() || character == '_' || character == '$' {
            let start = index;
            index += 1;
            while index < characters.len()
                && (characters[index].is_ascii_alphanumeric() || characters[index] == '_' || characters[index] == '$')
            {
                index += 1;
            }
            tokens.push(characters[start..index].iter().collect());
        } else if character.is_ascii_digit() || (character == '-' && index + 1 < characters.len() && characters[index + 1].is_ascii_digit())
        {
            let start = index;
            index += 1;
            while index < characters.len() && characters[index].is_ascii_digit() {
                index += 1;
            }
            tokens.push(characters[start..index].iter().collect());
        } else {
            tokens.push(character.to_string());
            index += 1;
        }
    }
    tokens
}

pub fn similarity(left: &[String], right: &[String]) -> f64 {
    let mut previous = vec![0u32; right.len() + 1];
    let mut current = vec![0u32; right.len() + 1];
    for left_token in left {
        for (index, right_token) in right.iter().enumerate() {
            current[index + 1] = if left_token == right_token { previous[index] + 1 } else { previous[index + 1].max(current[index]) };
        }
        std::mem::swap(&mut previous, &mut current);
        current.fill(0);
    }
    if left.is_empty() || right.is_empty() { 0.0 } else { f64::from(previous[right.len()]) / left.len().max(right.len()) as f64 }
}
