use crate::host::Ctx;

const CATEGORY: &str = "NewNavigator";

pub fn track(ctx: &mut Ctx, action: &str, kind: &str, extra: &str, value: i32) {
    ctx.send("EventLog", |w| {
        w.str(CATEGORY).str(kind).str(action).str(extra).int(value);
    });
}

pub fn search_extra(code: &str, filter: &str) -> String {
    if filter.is_empty() { code.to_string() } else { format!("{code}:{filter}") }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_extras_join_code_and_filter() {
        assert_eq!(search_extra("hotel_view", ""), "hotel_view");
        assert_eq!(search_extra("hotel_view", "tag:x"), "hotel_view:tag:x");
    }
}
