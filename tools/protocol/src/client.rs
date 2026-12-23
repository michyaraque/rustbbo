use std::collections::{HashMap, HashSet};

use oxc_allocator::Allocator;
use oxc_parser::{ParseOptions, Parser};
use oxc_span::SourceType;
use serde_json::Value;

use crate::error::Error;
use crate::protocol::{Extract, Hello, MessageEntry};
use crate::syntax::{Mode, canonicalize, kind, tokenize, walk};
use crate::usage::creation_sites;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TableKind {
    Events,
    Composers,
}

struct TableAssignment<'a> {
    kind: TableKind,
    id: u16,
    target: &'a Value,
}

struct RawEntry {
    kind: TableKind,
    id: u16,
    class_var: String,
}

struct TableStats {
    assignments: usize,
    events: usize,
    composers: usize,
    frozen_events: bool,
    frozen_composers: bool,
}

struct Collected<'a> {
    all_classes: Vec<&'a Value>,
    classes: HashMap<String, &'a Value>,
    ambiguous: HashSet<String>,
    bindings: HashMap<String, Vec<&'a Value>>,
    keys: Vec<String>,
    websockets: Vec<&'a Value>,
    classic_literals: usize,
}

struct ResolvedEntry<'a> {
    kind: TableKind,
    id: u16,
    class_var: String,
    node: &'a Value,
}

fn table_assignment(node: &Value) -> Option<TableAssignment<'_>> {
    if kind(node) != Some("AssignmentExpression") || node.get("operator").and_then(Value::as_str) != Some("=") {
        return None;
    }
    let left = node.get("left")?;
    if kind(left) != Some("MemberExpression") || left.get("computed").and_then(Value::as_bool) != Some(true) {
        return None;
    }
    let table = left.get("object")?;
    if kind(table) != Some("MemberExpression") {
        return None;
    }
    if table.get("computed").and_then(Value::as_bool) != Some(false) {
        return None;
    }
    if kind(table.get("object")?) != Some("ThisExpression") {
        return None;
    }
    let property = table.get("property")?;
    if kind(property) != Some("Identifier") {
        return None;
    }
    let table_kind = match property.get("name").and_then(Value::as_str)? {
        "events" => TableKind::Events,
        "composers" => TableKind::Composers,
        _ => return None,
    };
    let id = left.get("property")?;
    if kind(id) != Some("Literal") {
        return None;
    }
    let id = id.get("value")?.as_i64()?;
    if !(0..=65535).contains(&id) {
        return None;
    }
    Some(TableAssignment { kind: table_kind, id: id as u16, target: node.get("right")? })
}

fn is_freeze(node: &Value, property: &str) -> bool {
    if kind(node) != Some("CallExpression") {
        return false;
    }
    let Some(arguments) = node.get("arguments").and_then(Value::as_array) else {
        return false;
    };
    if arguments.len() != 1 {
        return false;
    }
    let Some(callee) = node.get("callee") else {
        return false;
    };
    if kind(callee) != Some("MemberExpression") || callee.get("computed").and_then(Value::as_bool) != Some(false) {
        return false;
    }
    let Some(object) = callee.get("object") else {
        return false;
    };
    if kind(object) != Some("Identifier") || object.get("name").and_then(Value::as_str) != Some("Object") {
        return false;
    }
    let Some(property_node) = callee.get("property") else {
        return false;
    };
    if kind(property_node) != Some("Identifier") || property_node.get("name").and_then(Value::as_str) != Some("freeze") {
        return false;
    }
    let argument = &arguments[0];
    if kind(argument) != Some("MemberExpression") || argument.get("computed").and_then(Value::as_bool) != Some(false) {
        return false;
    }
    if kind(argument.get("object").unwrap_or(&Value::Null)) != Some("ThisExpression") {
        return false;
    }
    let Some(member) = argument.get("property") else {
        return false;
    };
    kind(member) == Some("Identifier") && member.get("name").and_then(Value::as_str) == Some(property)
}

fn constructor_of(class: &Value) -> Option<&Value> {
    let body = class.get("body")?.get("body")?.as_array()?;
    body.iter().find(|child| kind(child) == Some("MethodDefinition") && child.get("kind").and_then(Value::as_str) == Some("constructor"))
}

fn table_stats(class: &Value) -> Option<TableStats> {
    let constructor = constructor_of(class)?;
    let value = constructor.get("value")?;
    let mut stats = TableStats { assignments: 0, events: 0, composers: 0, frozen_events: false, frozen_composers: false };
    walk(value, &mut |node| {
        if let Some(assignment) = table_assignment(node) {
            stats.assignments += 1;
            match assignment.kind {
                TableKind::Events => stats.events += 1,
                TableKind::Composers => stats.composers += 1,
            }
        }
        if is_freeze(node, "events") {
            stats.frozen_events = true;
        }
        if is_freeze(node, "composers") {
            stats.frozen_composers = true;
        }
    });
    if stats.events == 0 || stats.composers == 0 {
        return None;
    }
    Some(stats)
}

fn message_table_entries(all_classes: &[&Value]) -> Result<Vec<RawEntry>, Error> {
    let candidates: Vec<(&Value, TableStats)> =
        all_classes.iter().filter_map(|class| table_stats(class).map(|stats| (*class, stats))).collect();
    if candidates.is_empty() {
        return Err(Error::msg("message table not found"));
    }
    let frozen_exists = candidates.iter().any(|(_, stats)| stats.frozen_events && stats.frozen_composers);
    let pool: Vec<(&Value, &TableStats)> = candidates
        .iter()
        .filter(|(_, stats)| !frozen_exists || (stats.frozen_events && stats.frozen_composers))
        .map(|(class, stats)| (*class, stats))
        .collect();
    let longest = pool.iter().map(|(_, stats)| stats.assignments).max().unwrap_or(0);
    let best: Vec<&Value> = pool.iter().filter(|(_, stats)| stats.assignments == longest).map(|(class, _)| *class).collect();
    if best.len() != 1 {
        return Err(Error::msg("message table is ambiguous"));
    }
    let constructor = constructor_of(best[0]).ok_or_else(|| Error::msg("message table constructor not found"))?;
    let mut entries = Vec::new();
    let mut assignments = Vec::new();
    walk(constructor.get("value").unwrap_or(&Value::Null), &mut |node| {
        if let Some(assignment) = table_assignment(node) {
            assignments.push(assignment);
        }
    });
    for assignment in assignments {
        let target = assignment.target;
        if kind(target) != Some("Identifier") {
            return Err(Error::msg("message table entry is not a class name"));
        }
        let class_var =
            target.get("name").and_then(Value::as_str).ok_or_else(|| Error::msg("message table entry has no class name"))?.to_string();
        entries.push(RawEntry { kind: assignment.kind, id: assignment.id, class_var });
    }
    Ok(entries)
}

fn add_class<'a>(classes: &mut HashMap<String, &'a Value>, ambiguous: &mut HashSet<String>, name: String, node: &'a Value) {
    if let Some(existing) = classes.get(&name) {
        if !std::ptr::eq(*existing, node) {
            ambiguous.insert(name);
        }
        return;
    }
    classes.insert(name, node);
}

fn collect<'a>(ast: &'a Value) -> Collected<'a> {
    let mut collected = Collected {
        all_classes: Vec::new(),
        classes: HashMap::new(),
        ambiguous: HashSet::new(),
        bindings: HashMap::new(),
        keys: Vec::new(),
        websockets: Vec::new(),
        classic_literals: 0,
    };
    walk(ast, &mut |node| match kind(node) {
        Some("ClassExpression") | Some("ClassDeclaration") => {
            collected.all_classes.push(node);
            if kind(node) == Some("ClassDeclaration")
                && let Some(name) = node.get("id").and_then(|id| id.get("name")).and_then(Value::as_str)
            {
                add_class(&mut collected.classes, &mut collected.ambiguous, name.to_string(), node);
            }
        }
        Some("VariableDeclarator") => {
            let Some(name) = node.get("id").and_then(|id| id.get("name")).and_then(Value::as_str) else {
                return;
            };
            let Some(init) = node.get("init") else {
                return;
            };
            if !init.is_null() {
                collected.bindings.entry(name.to_string()).or_default().push(init);
            }
            if kind(init) == Some("ClassExpression") {
                add_class(&mut collected.classes, &mut collected.ambiguous, name.to_string(), init);
            }
        }
        Some("AssignmentExpression") => {
            if node.get("operator").and_then(Value::as_str) != Some("=") {
                return;
            }
            let Some(left) = node.get("left") else {
                return;
            };
            if kind(left) != Some("Identifier") {
                return;
            }
            let Some(right) = node.get("right") else {
                return;
            };
            if kind(right) != Some("ClassExpression") {
                return;
            }
            let Some(name) = left.get("name").and_then(Value::as_str) else {
                return;
            };
            add_class(&mut collected.classes, &mut collected.ambiguous, name.to_string(), right);
        }
        Some("CallExpression") => {
            if let Some(key) = key_candidate(node) {
                collected.keys.push(key);
            }
        }
        Some("NewExpression") => {
            let Some(callee) = node.get("callee") else {
                return;
            };
            if kind(callee) == Some("Identifier") && callee.get("name").and_then(Value::as_str) == Some("WebSocket") {
                collected.websockets.push(node);
            }
        }
        Some("Literal") if node.get("value").and_then(Value::as_str) == Some("habbo-classic") => {
            collected.classic_literals += 1;
        }
        _ => {}
    });
    collected
}

fn key_candidate(node: &Value) -> Option<String> {
    let arguments = node.get("arguments")?.as_array()?;
    if arguments.len() < 2 {
        return None;
    }
    let modulus = &arguments[0];
    let exponent = &arguments[1];
    if kind(modulus) != Some("Literal") || kind(exponent) != Some("Literal") {
        return None;
    }
    if exponent.get("value").and_then(Value::as_str) != Some("10001") {
        return None;
    }
    let key = modulus.get("value").and_then(Value::as_str)?;
    if key.len() < 64 || !key.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    Some(key.to_string())
}

fn parser_name(event: &Value) -> Option<String> {
    let constructor = constructor_of(event)?;
    let mut found = None;
    walk(constructor.get("value")?, &mut |node| {
        if found.is_some() || kind(node) != Some("CallExpression") {
            return;
        }
        let Some(callee) = node.get("callee") else {
            return;
        };
        if kind(callee) != Some("Super") {
            return;
        }
        let Some(arguments) = node.get("arguments").and_then(Value::as_array) else {
            return;
        };
        if let Some(parser) = arguments.get(1)
            && kind(parser) == Some("Identifier")
        {
            found = parser.get("name").and_then(Value::as_str).map(str::to_string);
        }
    });
    found
}

fn method_name(method: &Value) -> Option<&str> {
    let key = method.get("key")?;
    if kind(key) == Some("Identifier") { key.get("name").and_then(Value::as_str) } else { None }
}

fn find_release_methods<'a>(value: &'a Value, release: &str, current: Option<&'a Value>, out: &mut Vec<&'a Value>) {
    let current = if kind(value) == Some("MethodDefinition") { Some(value) } else { current };
    if kind(value) == Some("Literal")
        && value.get("value").and_then(Value::as_str) == Some(release)
        && let Some(method) = current
        && !out.iter().any(|found| std::ptr::eq(*found, method))
    {
        out.push(method);
    }
    match value {
        Value::Object(map) => {
            for child in map.values() {
                find_release_methods(child, release, current, out);
            }
        }
        Value::Array(items) => {
            for child in items {
                find_release_methods(child, release, current, out);
            }
        }
        _ => {}
    }
}

fn hello_method<'a>(ast: &'a Value, release: &str) -> Result<&'a Value, Error> {
    let mut methods = Vec::new();
    find_release_methods(ast, release, None, &mut methods);
    if methods.len() == 1 {
        return Ok(methods[0]);
    }
    let named: Vec<&Value> = methods.iter().copied().filter(|method| method_name(method) == Some("getMessageArray")).collect();
    if named.len() == 1 {
        return Ok(named[0]);
    }
    Err(Error::msg(format!("hello message not found for {release}")))
}

fn owner_class<'a>(classes: &[&'a Value], method: &'a Value) -> Option<&'a Value> {
    classes.iter().copied().find(|class| {
        class
            .get("body")
            .and_then(|body| body.get("body"))
            .and_then(Value::as_array)
            .is_some_and(|body| body.iter().any(|child| std::ptr::eq(child, method)))
    })
}

fn resolve_string<'a>(node: &'a Value, bindings: &HashMap<String, Vec<&'a Value>>, seen: &mut HashSet<String>) -> Option<String> {
    if kind(node) == Some("Literal") {
        return node.get("value").and_then(Value::as_str).map(str::to_string);
    }
    if kind(node) != Some("Identifier") {
        return None;
    }
    let name = node.get("name").and_then(Value::as_str)?;
    if !seen.insert(name.to_string()) {
        return None;
    }
    let mut value: Option<String> = None;
    for init in bindings.get(name).into_iter().flatten() {
        let resolved = resolve_string(init, bindings, seen)?;
        if let Some(existing) = &value {
            if existing != &resolved {
                seen.remove(name);
                return None;
            }
        } else {
            value = Some(resolved);
        }
    }
    seen.remove(name);
    value
}

fn class_property_value<'a>(class: &'a Value, name: &str) -> Option<&'a Value> {
    let body = class.get("body")?.get("body")?.as_array()?;
    for element in body {
        if kind(element) != Some("PropertyDefinition") {
            continue;
        }
        if element.get("computed").and_then(Value::as_bool) == Some(true) {
            continue;
        }
        let key = element.get("key")?;
        if kind(key) == Some("Identifier") && key.get("name").and_then(Value::as_str) == Some(name) {
            return element.get("value");
        }
    }
    None
}

fn literal_capabilities(array: &Value) -> Option<Vec<String>> {
    let elements = array.get("elements")?.as_array()?;
    let mut capabilities = Vec::with_capacity(elements.len());
    for element in elements {
        if kind(element) != Some("Literal") {
            return None;
        }
        match element.get("value")? {
            Value::String(text) if !text.is_empty() => capabilities.push(text.clone()),
            _ => return None,
        }
    }
    Some(capabilities)
}

fn hello_return(method: &Value) -> Option<&Value> {
    let body = method.get("value")?.get("body")?;
    let mut found = None;
    walk(body, &mut |node| {
        if found.is_none()
            && kind(node) == Some("ReturnStatement")
            && let Some(argument) = node.get("argument")
            && kind(argument) == Some("ArrayExpression")
        {
            found = Some(argument);
        }
    });
    found
}

fn hello_data<'a>(
    all_classes: &[&'a Value],
    method: &'a Value,
    release: &str,
    bindings: &HashMap<String, Vec<&'a Value>>,
) -> Result<(Hello, &'a Value), Error> {
    let class = owner_class(all_classes, method).ok_or_else(|| Error::msg("hello message class not found"))?;
    let returned = hello_return(method).ok_or_else(|| Error::msg("hello message return not found"))?;
    let elements = returned.get("elements").and_then(Value::as_array).ok_or_else(|| Error::msg("hello message return is not an array"))?;
    let source = elements.get(1).ok_or_else(|| Error::msg("hello type not found"))?;
    let mut hello_type = None;
    if kind(source) == Some("Literal") {
        hello_type = source.get("value").and_then(Value::as_str).map(str::to_string);
    }
    if hello_type.is_none()
        && kind(source) == Some("MemberExpression")
        && kind(source.get("object").unwrap_or(&Value::Null)) == Some("ThisExpression")
        && source.get("computed").and_then(Value::as_bool) == Some(false)
        && let Some(property) = source.get("property").and_then(|property| property.get("name")).and_then(Value::as_str)
        && let Some(value) = class_property_value(class, property)
        && kind(value) == Some("Literal")
    {
        hello_type = value.get("value").and_then(Value::as_str).map(str::to_string);
    }
    if hello_type.is_none() {
        hello_type = resolve_string(source, bindings, &mut HashSet::new());
    }
    let hello_type = hello_type.ok_or_else(|| Error::msg("hello type not found"))?;
    let spread = elements.iter().find_map(|element| {
        if kind(element) != Some("SpreadElement") {
            return None;
        }
        let argument = element.get("argument")?;
        if kind(argument) != Some("Identifier") {
            return None;
        }
        argument.get("name").and_then(Value::as_str)
    });
    let mut capabilities = Vec::new();
    if let Some(name) = spread {
        let candidates: Vec<Vec<String>> = bindings
            .get(name)
            .into_iter()
            .flatten()
            .filter(|init| kind(init) == Some("ArrayExpression"))
            .filter_map(|array| literal_capabilities(array))
            .collect();
        let mut unique: Vec<&Vec<String>> = Vec::new();
        for candidate in &candidates {
            if !unique.contains(&candidate) {
                unique.push(candidate);
            }
        }
        if unique.len() != 1 {
            return Err(Error::msg("hello capabilities are ambiguous"));
        }
        capabilities = unique[0].clone();
    } else if let Some(inline) = elements.iter().find(|element| kind(element) == Some("ArrayExpression"))
        && let Some(values) = literal_capabilities(inline)
    {
        capabilities = values;
    }
    Ok((Hello { release: release.to_string(), kind: hello_type, capabilities }, class))
}

fn rsa_key(keys: &[String]) -> Result<String, Error> {
    let mut unique: Vec<&String> = Vec::new();
    for key in keys {
        if !unique.contains(&key) {
            unique.push(key);
        }
    }
    if unique.len() != 1 {
        return Err(Error::msg(format!("expected one RSA modulus, found {}", unique.len())));
    }
    Ok(unique[0].clone())
}

fn subprotocol(websockets: &[&Value], bindings: &HashMap<String, Vec<&Value>>, classic_literals: usize) -> Result<String, Error> {
    let mut values: Vec<String> = Vec::new();
    for node in websockets {
        let Some(arguments) = node.get("arguments").and_then(Value::as_array) else {
            continue;
        };
        let Some(argument) = arguments.get(1) else {
            continue;
        };
        if let Some(value) = resolve_string(argument, bindings, &mut HashSet::new())
            && !values.contains(&value)
        {
            values.push(value);
        }
    }
    if values.len() == 1 {
        return Ok(values[0].clone());
    }
    if values.len() > 1 {
        return Err(Error::msg("WebSocket subprotocol is ambiguous"));
    }
    if classic_literals == 1 {
        return Ok("habbo-classic".into());
    }
    Err(Error::msg("WebSocket subprotocol not found"))
}

fn parse_ast(code: &str) -> Result<Value, Error> {
    let json = {
        let allocator = Allocator::default();
        let options = ParseOptions { parse_regular_expression: true, enable_ident_hashes: false, ..ParseOptions::default() };
        let parsed = Parser::new(&allocator, code, SourceType::mjs()).with_options(options).parse();
        if !parsed.diagnostics.is_empty() {
            return Err(Error::msg(format!("client parse failed with {} diagnostics", parsed.diagnostics.len())));
        }
        parsed.program.to_estree_json(false, false)
    };
    Ok(serde_json::from_str(&json)?)
}

pub fn extract_client(code: &str, release: &str) -> Result<Extract, Error> {
    let ast = parse_ast(code)?;
    let collected = collect(&ast);
    let raw_entries = message_table_entries(&collected.all_classes)?;
    for kind in [TableKind::Events, TableKind::Composers] {
        let mut ids = HashSet::new();
        for entry in raw_entries.iter().filter(|entry| entry.kind == kind) {
            if !ids.insert(entry.id) {
                return Err(Error::msg(format!("duplicate {:?} id {}", kind, entry.id)));
            }
        }
    }
    let method = hello_method(&ast, release)?;
    let (hello, hello_class) = hello_data(&collected.all_classes, method, release, &collected.bindings)?;
    let mut resolved = Vec::with_capacity(raw_entries.len());
    for entry in raw_entries {
        if collected.ambiguous.contains(&entry.class_var) {
            return Err(Error::msg(format!("message class {} is ambiguous", entry.class_var)));
        }
        let node = collected
            .classes
            .get(&entry.class_var)
            .copied()
            .ok_or_else(|| Error::msg(format!("message class {} not found", entry.class_var)))?;
        resolved.push(ResolvedEntry { kind: entry.kind, id: entry.id, class_var: entry.class_var, node });
    }
    let hello_composer_id = resolved
        .iter()
        .find(|entry| entry.kind == TableKind::Composers && std::ptr::eq(entry.node, hello_class))
        .map(|entry| entry.id)
        .ok_or_else(|| Error::msg("hello message is not in the composer table"))?;
    let key = rsa_key(&collected.keys)?;
    let subprotocol = subprotocol(&collected.websockets, &collected.bindings, collected.classic_literals)?;
    let mut sites = creation_sites(code, &resolved.iter().map(|entry| entry.class_var.as_str()).collect());
    let mut events = Vec::new();
    let mut composers = Vec::new();
    for entry in resolved {
        let parser = if entry.kind == TableKind::Events {
            parser_name(entry.node).and_then(|name| collected.classes.get(&name).copied())
        } else {
            None
        };
        let nodes: Vec<&Value> = match parser {
            Some(parser) => vec![entry.node, parser],
            None => vec![entry.node],
        };
        let message = MessageEntry {
            id: entry.id,
            sites: sites.remove(&entry.class_var).unwrap_or_default(),
            class_var: entry.class_var,
            primary: canonicalize(&nodes, Mode::Normalized),
            detail: canonicalize(&nodes, Mode::Detail),
            tokens: tokenize(&canonicalize(&nodes, Mode::Loose)),
        };
        match entry.kind {
            TableKind::Events => events.push(message),
            TableKind::Composers => composers.push(message),
        }
    }
    Ok(Extract { release: release.to_string(), hello, key, subprotocol, events, composers, hello_composer_id })
}
