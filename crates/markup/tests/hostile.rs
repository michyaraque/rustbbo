//! Views written to fill the memory or the time of whoever reads them.

use std::time::{Duration, Instant};

use markup::components::{Templates, resolve};
use markup::{css, html};

const LONGEST_WAIT: Duration = Duration::from_secs(1);

/// A chain of components where each one uses the next one several times.
fn chain(links: usize, inside: impl Fn(usize) -> String, first: &str) -> String {
    let templates: String = (0..links).map(|n| format!("<template id=\"t{n}\"><div>{}</div></template>", inside(n + 1))).collect();
    format!("{templates}{first}<template id=\"t{links}\"><p>${{a}}</p></template>")
}

fn refused(html: &str) -> String {
    let start = Instant::now();
    let error = resolve(html::parse(html).expect("it is well written"), &Templates::default()).expect_err("it grows without end");
    assert!(start.elapsed() < LONGEST_WAIT, "{:?}", start.elapsed());
    error.to_string()
}

#[test]
fn components_that_multiply_are_refused() {
    let html = chain(8, |next| format!("<t{next}/>").repeat(12), "<t0/>");
    assert!(html.len() < 2_000);
    assert!(refused(&html).contains("too large"));
}

#[test]
fn words_that_multiply_are_refused() {
    let html = chain(8, |next| format!("<t{next} a=\"{}\"/>", "${a}".repeat(12)), "<t0 a=\"word\"/>");
    assert!(html.len() < 2_000);
    assert!(refused(&html).contains("too large"));
}

#[test]
fn one_component_that_repeats_what_it_is_given_is_refused() {
    let words = format!("<template id=\"t\"><p>{}</p></template><t a=\"{}\"/>", "${a}".repeat(15_000), "a".repeat(60_000));
    assert!(refused(&words).contains("too large"));
    let slots = format!("<template id=\"t\"><div>{}</div></template><t>{}</t>", "<slot/>".repeat(8_000), "<p/>".repeat(8_000));
    assert!(refused(&slots).contains("too large"));
}

#[test]
fn rules_that_multiply_are_refused() {
    let css = format!("{} {{ {} }}", vec!["a"; 20_000].join(","), "b:c;".repeat(10_000));
    assert!(css.len() < 128 << 10);
    let start = Instant::now();
    assert!(css::parse(&css).is_err_and(|e| e.to_string().contains("too large")));
    assert!(start.elapsed() < LONGEST_WAIT, "{:?}", start.elapsed());
}

#[test]
fn values_that_multiply_are_refused() {
    let word = "a".repeat(60_000);
    assert!(css::substitute(&"var(--x)".repeat(8_000), &[("--x", &word)]).is_err());
}
