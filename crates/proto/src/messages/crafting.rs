use super::Outgoing;
use super::users::user_id_message;
use crate::wire::{Reader, WireResult, Writer};

user_id_message!(GetCraftableProducts);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CraftedProduct {
    pub recipe_code: String,
    pub product_code: String,
    pub class: String,
}

impl CraftedProduct {
    fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { recipe_code: r.string()?, product_code: r.string()?, class: r.string()? })
    }

    fn write(&self, w: &mut Writer) {
        w.str(&self.recipe_code).str(&self.product_code).str(&self.class);
    }
}

fn list<T>(r: &mut Reader, mut item: impl FnMut(&mut Reader) -> WireResult<T>) -> WireResult<Vec<T>> {
    let count = r.int()?.max(0);
    (0..count).map(|_| item(r)).collect()
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CraftableProducts {
    pub recipes: Vec<CraftedProduct>,
    pub ingredient_classes: Vec<String>,
}

impl CraftableProducts {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { recipes: list(r, CraftedProduct::parse)?, ingredient_classes: list(r, |r| r.string())? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.recipes.len() as i32);
        for recipe in &self.recipes {
            recipe.write(w);
        }
        w.int(self.ingredient_classes.len() as i32);
        for class in &self.ingredient_classes {
            w.str(class);
        }
    }

    pub fn is_empty(&self) -> bool {
        self.recipes.is_empty() && self.ingredient_classes.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ingredient {
    pub count: i32,
    pub class: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CraftingRecipe(pub Vec<Ingredient>);

impl CraftingRecipe {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        list(r, |r| Ok(Ingredient { count: r.int()?, class: r.string()? })).map(Self)
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.0.len() as i32);
        for ingredient in &self.0 {
            w.int(ingredient.count).str(&ingredient.class);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CraftingRecipesAvailable {
    pub count: i32,
    pub complete: bool,
}

impl CraftingRecipesAvailable {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { count: r.int()?, complete: r.bool()? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.count).bool(self.complete);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CraftingResult {
    pub product: Option<CraftedProduct>,
}

impl CraftingResult {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { product: if r.bool()? { Some(CraftedProduct::parse(r)?) } else { None } })
    }

    pub fn write(&self, w: &mut Writer) {
        w.bool(self.product.is_some());
        if let Some(product) = &self.product {
            product.write(w);
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GetCraftingRecipe(pub String);

impl Outgoing for GetCraftingRecipe {
    const NAME: &'static str = "GetCraftingRecipe";

    fn write(&self, w: &mut Writer) {
        w.str(&self.0);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Craft {
    pub furni_id: i32,
    pub recipe_code: String,
}

impl Outgoing for Craft {
    const NAME: &'static str = "Craft";

    fn write(&self, w: &mut Writer) {
        w.int(self.furni_id).str(&self.recipe_code);
    }
}

fn write_mixture(w: &mut Writer, furni_id: i32, items: &[i32]) {
    w.int(furni_id).int(items.len() as i32);
    for item in items {
        w.int(*item);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GetCraftingRecipesAvailable {
    pub furni_id: i32,
    pub items: Vec<i32>,
}

impl Outgoing for GetCraftingRecipesAvailable {
    const NAME: &'static str = "GetCraftingRecipesAvailable";

    fn write(&self, w: &mut Writer) {
        write_mixture(w, self.furni_id, &self.items);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CraftSecret {
    pub furni_id: i32,
    pub items: Vec<i32>,
}

impl CraftSecret {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { furni_id: r.int()?, items: list(r, |r| r.int())? })
    }
}

impl Outgoing for CraftSecret {
    const NAME: &'static str = "CraftSecret";

    fn write(&self, w: &mut Writer) {
        write_mixture(w, self.furni_id, &self.items);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bytes(write: impl FnOnce(&mut Writer)) -> Vec<u8> {
        let mut buf = Vec::new();
        let mut w = Writer::begin(&mut buf, 0);
        write(&mut w);
        w.finish();
        buf[6..].to_vec()
    }

    fn lamp() -> CraftedProduct {
        CraftedProduct { recipe_code: "recipe_lamp".into(), product_code: "product_lamp".into(), class: "lamp".into() }
    }

    #[test]
    fn craftable_products_list_the_recipes_and_then_the_ingredients() {
        let products = CraftableProducts { recipes: vec![lamp()], ingredient_classes: vec!["wood".into(), "nail".into()] };
        let data = bytes(|w| products.write(w));
        assert_eq!(CraftableProducts::parse(&mut Reader::new(&data)).unwrap(), products);
        assert!(!products.is_empty() && CraftableProducts::default().is_empty());
    }

    #[test]
    fn recipes_carry_the_count_before_the_class() {
        let recipe = CraftingRecipe(vec![Ingredient { count: 2, class: "wood".into() }]);
        let data = bytes(|w| recipe.write(w));
        assert_eq!(data, [0, 0, 0, 1, 0, 0, 0, 2, 0, 4, b'w', b'o', b'o', b'd']);
        assert_eq!(CraftingRecipe::parse(&mut Reader::new(&data)).unwrap(), recipe);
    }

    #[test]
    fn only_successful_results_name_their_product() {
        for result in [CraftingResult { product: Some(lamp()) }, CraftingResult { product: None }] {
            let data = bytes(|w| result.write(w));
            assert_eq!(CraftingResult::parse(&mut Reader::new(&data)).unwrap(), result);
        }
        assert_eq!(bytes(|w| CraftingResult { product: None }.write(w)), [0]);
    }

    #[test]
    fn mixtures_send_the_table_and_every_item() {
        let secret = CraftSecret { furni_id: 9, items: vec![31, 32] };
        let data = bytes(|w| secret.write(w));
        assert_eq!(data, bytes(|w| GetCraftingRecipesAvailable { furni_id: 9, items: vec![31, 32] }.write(w)));
        assert_eq!(data[..8], [0, 0, 0, 9, 0, 0, 0, 2]);
        assert_eq!(CraftSecret::parse(&mut Reader::new(&data)).unwrap(), secret);
    }

    #[test]
    fn available_recipes_put_the_count_first() {
        let available = CraftingRecipesAvailable { count: 3, complete: true };
        let data = bytes(|w| available.write(w));
        assert_eq!(data, [0, 0, 0, 3, 1]);
        assert_eq!(CraftingRecipesAvailable::parse(&mut Reader::new(&data)).unwrap(), available);
    }
}
