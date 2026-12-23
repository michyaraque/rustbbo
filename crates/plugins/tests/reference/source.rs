//! What the sources of the API say: its types, their fields and methods, and the permission each one needs.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use plugins::api::Area;
use plugins::permission::Permission;
use syn::spanned::Spanned;
use syn::visit::{Visit, visit_expr_method_call};
use syn::{Attribute, Expr, FnArg, ImplItem, Item, ReturnType, Signature, TraitItem, Type, Visibility};

use crate::expand::Macros;

/// The files that only the client and the macros use.
const INTERNAL: [&str; 15] = [
    "catalogue",
    "choices",
    "files",
    "guest",
    "hosts",
    "later",
    "message",
    "needs",
    "packed",
    "permission",
    "phrases",
    "program",
    "read",
    "wire",
    "write",
];

const ACTIONS: &str = "actions";
const TESTING: &str = "testing";
/// What the compiler needs to know of a widget and whoever writes a plugin does not.
const LENT: [&str; 11] = [
    "'u ",
    "<'_, P>",
    "<'_>",
    "<'o>",
    "<'_, about::Text>",
    "<'_, about::Button>",
    "<'_, about::Input>",
    "<'_, about::Slider>",
    "<'_, about::Avatar>",
    "<'_, about::Picture>",
    " + 'static",
];

#[derive(Debug, Clone)]
pub struct Row {
    /// How it is written.
    pub code: String,
    pub help: String,
}

#[derive(Debug, Clone)]
pub struct Method {
    pub name: String,
    pub row: Row,
    /// Whether it is called on a value, or on the name of its type.
    pub is_on_a_value: bool,
    /// The only kind of thing that has it, such as `Text` for `Response<Text>`.
    pub only: Option<String>,
    pub needs: BTreeSet<&'static str>,
    calls: Vec<(Option<String>, String)>,
}

#[derive(Debug, Clone, Default)]
pub struct Thing {
    pub help: String,
    /// The file where it is declared, without its folder.
    pub file: String,
    pub is_event: bool,
    pub is_cancellable: bool,
    pub fields: Vec<Row>,
    pub variants: Vec<Row>,
    pub methods: Vec<Method>,
    /// The traits with methods it has.
    pub traits: BTreeSet<String>,
}

#[derive(Default)]
pub struct Source {
    pub things: BTreeMap<String, Thing>,
    /// What an action can receive.
    pub given: Vec<Row>,
    /// Where an action appears.
    pub places: Vec<Row>,
    /// What an author writes over a struct, an `impl` or an image.
    pub macros: Vec<Row>,
}

pub fn help(attributes: &[Attribute]) -> String {
    let lines = attributes.iter().filter_map(|attribute| match &attribute.meta {
        syn::Meta::NameValue(meta) if meta.path.is_ident("doc") => match &meta.value {
            Expr::Lit(syn::ExprLit { lit: syn::Lit::Str(text), .. }) => Some(text.value().trim().to_owned()),
            _ => None,
        },
        _ => None,
    });
    lines.filter(|line| !line.is_empty()).collect::<Vec<_>>().join(" ")
}

fn is_hidden(attributes: &[Attribute]) -> bool {
    attributes
        .iter()
        .any(|attribute| attribute.path().is_ident("doc") && attribute.parse_args::<syn::Ident>().is_ok_and(|word| word == "hidden"))
}

fn written(code: &impl Spanned) -> String {
    let text = code.span().source_text().unwrap_or_default();
    let mut text = text.split_whitespace().collect::<Vec<_>>().join(" ").replace("( ", "(").replace(", )", ")");
    for lent in LENT {
        text = text.replace(lent, "");
    }
    text
}

/// `name(first: Type) -> Type`, as whoever calls it sees it.
pub fn signature(signature: &Signature) -> String {
    let given = signature.inputs.iter().filter_map(|input| match input {
        FnArg::Receiver(_) => None,
        FnArg::Typed(typed) => Some(format!("{}: {}", written(&typed.pat).trim_start_matches("mut "), written(&typed.ty))),
    });
    let given: Vec<String> = given.collect();
    let reply = match &signature.output {
        ReturnType::Default => String::new(),
        ReturnType::Type(_, reply) => format!(" -> {}", written(reply)),
    };
    format!("{}({}){reply}", signature.ident, given.join(", "))
}

/// A call takes more than its table says: `#[calls]` widens its texts and its tiles.
fn as_called(code: &str) -> String {
    code.replace(": &str", ": impl ToString").replace(": Tile", ": impl Into<Tile>")
}

fn type_name(kind: &Type) -> Option<(String, Option<String>)> {
    let Type::Path(path) = kind else { return None };
    let last = path.path.segments.last()?;
    let syn::PathArguments::AngleBracketed(inside) = &last.arguments else { return Some((last.ident.to_string(), None)) };
    let only =
        inside.args.iter().find_map(|argument| if let syn::GenericArgument::Type(Type::Path(path)) = argument { Some(path) } else { None });
    let only = only.filter(|path| path.path.segments.len() > 1).and_then(|path| path.path.segments.last());
    Some((last.ident.to_string(), only.map(|segment| segment.ident.to_string())))
}

/// The methods a body calls on `self` and on the areas of the client.
#[derive(Default)]
struct Calls(Vec<(Option<String>, String)>);

impl Visit<'_> for Calls {
    fn visit_expr_method_call(&mut self, call: &syn::ExprMethodCall) {
        if let Expr::Path(path) = call.receiver.as_ref()
            && let Some(on) = path.path.segments.last().map(|segment| segment.ident.to_string())
        {
            self.0.push(((on != "self").then_some(on), call.method.to_string()));
        }
        visit_expr_method_call(self, call);
    }
}

fn method(about: &Signature, attributes: &[Attribute], body: Option<&syn::Block>, only: Option<String>) -> Method {
    let mut calls = Calls::default();
    if let Some(body) = body {
        calls.visit_block(body);
    }
    Method {
        name: about.ident.to_string(),
        row: Row { code: signature(about), help: help(attributes) },
        is_on_a_value: about.receiver().is_some(),
        only,
        needs: BTreeSet::new(),
        calls: calls.0,
    }
}

fn fields(fields: &syn::Fields) -> Vec<Row> {
    let shown = fields.iter().filter(|field| matches!(field.vis, Visibility::Public(_)) && !is_hidden(&field.attrs));
    let rows = shown
        .filter_map(|field| Some(Row { code: format!("{}: {}", field.ident.as_ref()?, written(&field.ty)), help: help(&field.attrs) }));
    rows.collect()
}

/// The lines over a place begin with how it is written: `#[key(Key::F6)]`.
fn place(variant: &syn::Variant) -> Row {
    let help = help(&variant.attrs);
    let start = format!("`#[{}", variant.ident.to_string().to_lowercase());
    match help.split_once("`: ").filter(|(code, _)| code.starts_with(&start)) {
        Some((code, help)) => Row { code: format!("{code}`"), help: help.to_owned() },
        None => panic!("begin the line over `Place::{}` with `{start}…]`: and what it does", variant.ident),
    }
}

fn macros() -> Vec<Row> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../plugin_macros/src/lib.rs");
    let file = syn::parse_file(&std::fs::read_to_string(path).expect("the macros")).expect("the macros");
    let functions = file.items.iter().filter_map(|item| if let Item::Fn(function) = item { Some(function) } else { None });
    let shown = functions.filter(|function| matches!(function.vis, Visibility::Public(_)) && !is_hidden(&function.attrs));
    let rows = shown.map(|function| {
        let is = |kind: &str| function.attrs.iter().any(|attribute| attribute.path().is_ident(kind));
        let name = &function.sig.ident;
        let code = match (is("proc_macro_attribute"), is("proc_macro")) {
            (true, _) => format!("#[{name}]"),
            (_, true) => format!("{name}!"),
            _ => "#[derive(Choice)]".to_owned(),
        };
        Row { code, help: help(&function.attrs) }
    });
    rows.collect()
}

impl Source {
    /// What a plugin uses to test itself.
    pub fn of_the_tests() -> Self {
        let mut source = Self::default();
        source.folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src").join(TESTING));
        source
    }

    pub fn read() -> Self {
        let mut source = Self::default();
        source.folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"));
        source.find_permissions();
        source.macros = macros();
        source
    }

    fn folder(&mut self, folder: &Path) {
        let mut paths: Vec<_> = folder.read_dir().expect("the sources").flatten().map(|entry| entry.path()).collect();
        paths.sort();
        for path in paths {
            let name = path.file_stem().and_then(|name| name.to_str()).unwrap_or_default().to_owned();
            if path.is_dir() {
                if name != TESTING {
                    self.folder(&path);
                }
            } else if !INTERNAL.contains(&name.as_str()) {
                let text = std::fs::read_to_string(&path).expect("a source");
                let file = syn::parse_file(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
                let is_event = folder.ends_with("events");
                let mut macros = Macros::default();
                for item in &file.items {
                    self.item(item, &name, is_event);
                    if let Item::Macro(call) = item {
                        macros.follow(call).iter().for_each(|item| self.item(item, &name, is_event));
                    }
                }
            }
        }
    }

    fn declare(&mut self, name: String, attributes: &[Attribute], file: &str, is_event: bool) -> &mut Thing {
        let thing = self.things.entry(name).or_default();
        (thing.help, thing.file, thing.is_event) = (help(attributes), file.to_owned(), is_event);
        thing.is_cancellable =
            attributes.iter().any(|attribute| attribute.path().segments.last().is_some_and(|last| last.ident == "cancellable"));
        thing
    }

    fn item(&mut self, item: &Item, file: &str, is_event: bool) {
        match item {
            Item::Struct(item) if matches!(item.vis, Visibility::Public(_)) && !is_hidden(&item.attrs) => {
                self.declare(item.ident.to_string(), &item.attrs, file, is_event).fields = fields(&item.fields);
            }
            Item::Enum(item) if file == ACTIONS && item.ident == "Place" => self.places = item.variants.iter().map(place).collect(),
            Item::Enum(item) if matches!(item.vis, Visibility::Public(_)) && !is_hidden(&item.attrs) => {
                let variants = item.variants.iter().filter(|variant| !is_hidden(&variant.attrs)).map(|variant| {
                    let carried = if variant.fields.is_empty() { String::new() } else { written(&variant.fields) };
                    Row { code: format!("{}{carried}", variant.ident), help: help(&variant.attrs) }
                });
                let variants = variants.collect();
                self.declare(item.ident.to_string(), &item.attrs, file, is_event).variants = variants;
            }
            Item::Trait(item) if matches!(item.vis, Visibility::Public(_)) && !is_hidden(&item.attrs) => {
                self.read_trait(item, file, is_event)
            }
            Item::Impl(item) if file != ACTIONS || item.trait_.is_some() => self.read_impl(item),
            _ => {}
        }
    }

    fn read_trait(&mut self, item: &syn::ItemTrait, file: &str, is_event: bool) {
        if is_hidden(&item.attrs) {
            return;
        }
        let is_table = item.attrs.iter().any(|attribute| attribute.path().segments.last().is_some_and(|last| last.ident == "calls"));
        let methods = item.items.iter().filter_map(|entry| if let TraitItem::Fn(function) = entry { Some(function) } else { None });
        let methods = methods.filter(|function| !is_hidden(&function.attrs));
        let methods = methods.map(|function| {
            let mut method = method(&function.sig, &function.attrs, function.default.as_ref(), None);
            if is_table {
                method.row.code = as_called(&method.row.code);
            }
            method
        });
        let methods = methods.collect();
        self.declare(item.ident.to_string(), &item.attrs, file, is_event).methods = methods;
    }

    fn read_impl(&mut self, item: &syn::ItemImpl) {
        if let Some((_, path, _)) = &item.trait_ {
            let name = path.segments.last().map(|segment| segment.ident.to_string()).unwrap_or_default();
            if name == "Given" {
                self.given.push(Row { code: written(&item.self_ty), help: help(&item.attrs) });
            }
            if let Some((owner, _)) = type_name(&item.self_ty) {
                self.things.entry(owner).or_default().traits.insert(name);
            }
            return;
        }
        let Some((owner, only)) = type_name(&item.self_ty) else { return };
        let functions = item.items.iter().filter_map(|entry| if let ImplItem::Fn(function) = entry { Some(function) } else { None });
        let functions = functions.filter(|function| matches!(function.vis, Visibility::Public(_)) && !is_hidden(&function.attrs));
        let methods = functions.map(|function| method(&function.sig, &function.attrs, Some(&function.block), only.clone()));
        let constants = item.items.iter().filter_map(|entry| if let ImplItem::Const(constant) = entry { Some(constant) } else { None });
        let constants = constants.filter(|constant| matches!(constant.vis, Visibility::Public(_)) && !is_hidden(&constant.attrs));
        let constants = constants.map(|constant| Row { code: format!("{owner}::{}", constant.ident), help: help(&constant.attrs) });
        let (methods, constants): (Vec<_>, Vec<_>) = (methods.collect(), constants.collect());
        let thing = self.things.entry(owner).or_default();
        thing.methods.extend(methods);
        thing.variants.extend(constants);
    }

    /// A method needs what the calls inside of it need.
    fn find_permissions(&mut self) {
        let of_calls: BTreeMap<(&str, &str), Option<&'static str>> = Area::ALL
            .iter()
            .flat_map(|area| area.entries().iter().map(|entry| ((area.name(), entry.name), entry.permission.map(Permission::name))))
            .collect();
        for (owner, thing) in &mut self.things {
            let inside: BTreeMap<String, Vec<_>> = thing.methods.iter().map(|method| (method.name.clone(), method.calls.clone())).collect();
            for method in &mut thing.methods {
                let mut waiting = method.calls.clone();
                let mut seen = BTreeSet::from([method.name.clone()]);
                while let Some((on, name)) = waiting.pop() {
                    let area = on.as_deref().unwrap_or(owner);
                    if let Some(needed) = of_calls.get(&(area, name.as_str())) {
                        method.needs.extend(needed);
                    } else if on.is_none() && seen.insert(name.clone()) {
                        waiting.extend(inside.get(&name).cloned().unwrap_or_default());
                    }
                }
            }
        }
    }

    pub fn thing(&self, name: &str) -> &Thing {
        self.things.get(name).filter(|thing| !thing.file.is_empty()).unwrap_or_else(|| panic!("`{name}` is not in the sources of the API"))
    }
}
