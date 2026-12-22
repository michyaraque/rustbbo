mod claims;
mod collection;
mod item;
mod loot_box;
mod minting;
mod store;
mod trade;
mod wallets;

pub use claims::*;
pub use collection::*;
pub use item::*;
pub use loot_box::*;
pub use minting::*;
pub use store::*;
pub use trade::*;
pub use wallets::*;

use crate::wire::{Reader, WireResult, Writer};

fn list<'a, T>(r: &mut Reader<'a>, parse: impl Fn(&mut Reader<'a>) -> WireResult<T>) -> WireResult<Vec<T>> {
    (0..r.int()?.max(0)).map(|_| parse(r)).collect()
}

fn write_list<T>(w: &mut Writer, items: &[T], write: impl Fn(&T, &mut Writer)) {
    w.int(items.len() as i32);
    for item in items {
        write(item, w);
    }
}

#[cfg(test)]
fn body(f: impl FnOnce(&mut Writer)) -> Vec<u8> {
    let mut out = Vec::new();
    let mut w = Writer::begin(&mut out, 0);
    f(&mut w);
    w.finish();
    out[6..].to_vec()
}
