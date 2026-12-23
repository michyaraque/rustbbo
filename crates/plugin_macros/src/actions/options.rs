use syn::parse::{Parse, ParseStream};
use syn::{Attribute, Expr, Ident, LitStr, Token};

/// What is written inside of the attribute of a place: `(first, second, name = value, if condition)`.
#[derive(Default)]
pub struct Options {
    pub values: Vec<Expr>,
    named: Vec<(Ident, Expr)>,
    pub condition: Option<Expr>,
}

impl Parse for Options {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let mut options = Self::default();
        while !input.is_empty() {
            if input.parse::<Option<Token![if]>>()?.is_some() {
                options.condition = Some(input.parse()?);
            } else if input.peek(Ident) && input.peek2(Token![=]) && !input.peek2(Token![==]) {
                let name = input.parse()?;
                input.parse::<Token![=]>()?;
                options.named.push((name, input.parse()?));
            } else {
                options.values.push(input.parse()?);
            }
            if !input.is_empty() {
                input.parse::<Token![,]>()?;
            }
        }
        Ok(options)
    }
}

impl Options {
    pub fn of(attribute: &Attribute, allowed: &[&str]) -> syn::Result<Self> {
        let options = if matches!(attribute.meta, syn::Meta::Path(_)) { Self::default() } else { attribute.parse_args::<Self>()? };
        match options.named.iter().find(|(name, _)| !allowed.iter().any(|allowed| name == allowed)) {
            Some((name, _)) if allowed.is_empty() => Err(syn::Error::new(name.span(), "it does not take this")),
            Some((name, _)) => Err(syn::Error::new(name.span(), format!("it takes `{}`", allowed.join("`, `")))),
            None => Ok(options),
        }
    }

    pub fn named(&self, wanted: &str) -> Option<&Expr> {
        self.named.iter().find(|(name, _)| name == wanted).map(|(_, value)| value)
    }
}

pub fn text(value: &Expr) -> syn::Result<LitStr> {
    match value {
        Expr::Lit(syn::ExprLit { lit: syn::Lit::Str(text), .. }) => Ok(text.clone()),
        other => Err(syn::Error::new_spanned(other, "write a text here")),
    }
}
