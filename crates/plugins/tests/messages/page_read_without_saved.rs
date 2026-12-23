use plugins::prelude::*;

struct Price {
    credits: i32,
}

#[plugin]
struct Shop;

#[events]
impl Events for Shop {
    fn web_page(&mut self, page: &WebPage) {
        let price = page.json::<Price>(); //~ `Price` cannot be read from a page
        log!("{}", price.map_or(0, |price| price.credits));
    }
}

fn main() {}
