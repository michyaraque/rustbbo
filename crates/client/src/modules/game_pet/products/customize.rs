use proto::messages::{PetCustomPart, PetFigure};

const NO_PART: i32 = -1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Product {
    Shampoo,
    CustomPart,
    CustomPartShampoo,
    Saddle,
    Revive,
    Rebreed,
    Fertilize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Saddle {
    Worn,
    Missing,
}

impl Product {
    pub fn of_category(category: i32) -> Option<Self> {
        Some(match category {
            13 => Self::Shampoo,
            14 => Self::CustomPart,
            15 => Self::CustomPartShampoo,
            16 => Self::Saddle,
            20 => Self::Revive,
            21 => Self::Rebreed,
            22 => Self::Fertilize,
            _ => return None,
        })
    }

    pub fn button(self, saddle: Saddle) -> &'static str {
        match self {
            Self::Shampoo => "use_product_shampoo",
            Self::CustomPart => "use_product_custom_part",
            Self::CustomPartShampoo => "use_product_custom_part_shampoo",
            Self::Saddle if saddle == Saddle::Worn => "replace_product_saddle",
            Self::Saddle => "use_product_saddle",
            Self::Revive => "revive_monsterplant",
            Self::Rebreed => "rebreed_monsterplant",
            Self::Fertilize => "fertilize_monsterplant",
        }
    }

    pub fn is_for_plants(self) -> bool {
        matches!(self, Self::Revive | Self::Rebreed | Self::Fertilize)
    }
}

pub const USE_BUTTON: &str = "use_product";

pub fn target_type(params: &str) -> Option<i32> {
    params.split(' ').next().and_then(|kind| kind.parse().ok()).filter(|&kind| kind != -1)
}

fn numbers(list: Option<&&str>) -> Vec<i32> {
    list.map(|list| list.split(',').map(|number| number.parse().unwrap_or(NO_PART)).collect()).unwrap_or_default()
}

fn at(numbers: &[i32], index: usize) -> i32 {
    numbers.get(index).copied().unwrap_or(NO_PART)
}

pub fn dye(product: Product, params: &str) -> Option<String> {
    (product == Product::Shampoo).then(|| params.split(' ').nth(1).unwrap_or_default().to_string())
}

pub fn customized(product: Product, params: &str, mut figure: PetFigure) -> Option<PetFigure> {
    let params: Vec<&str> = params.split(' ').collect();
    let (layers, second, third) = (numbers(params.get(1)), numbers(params.get(2)), numbers(params.get(3)));
    let worn = |layer: i32| figure.custom_parts.iter().find(|part| part.layer_id == layer);
    let part = |(index, &layer_id): (usize, &i32)| match product {
        Product::CustomPart => {
            let palette_id = worn(layer_id).map_or(at(&third, index), |part| part.palette_id);
            PetCustomPart { layer_id, part_id: at(&second, index), palette_id }
        }
        Product::CustomPartShampoo => {
            PetCustomPart { layer_id, part_id: worn(layer_id).map_or(NO_PART, |part| part.part_id), palette_id: at(&second, index) }
        }
        _ => PetCustomPart { layer_id, part_id: at(&second, index), palette_id: at(&third, index) },
    };
    let (needed, mut parts) = match product {
        Product::Shampoo => return (params.len() >= 2).then_some(figure),
        Product::Revive | Product::Rebreed | Product::Fertilize => return Some(figure),
        Product::CustomPartShampoo => (3, layers.iter().enumerate().map(part).collect::<Vec<_>>()),
        Product::CustomPart | Product::Saddle => (4, layers.iter().enumerate().map(part).collect()),
    };
    if params.len() < needed {
        return None;
    }
    if product == Product::Saddle {
        parts.extend(figure.custom_parts.iter().filter(|part| !layers.contains(&part.layer_id)).cloned());
    }
    figure.custom_parts = parts;
    Some(figure)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn part(layer_id: i32, part_id: i32, palette_id: i32) -> PetCustomPart {
        PetCustomPart { layer_id, part_id, palette_id }
    }

    fn horse() -> PetFigure {
        PetFigure { type_id: 15, palette_id: 3, color: "FFFFFF".into(), breed_id: 0, custom_parts: vec![part(2, 101, 7), part(5, 1, 1)] }
    }

    fn parts(product: Product, params: &str) -> Option<Vec<PetCustomPart>> {
        customized(product, params, horse()).map(|figure| figure.custom_parts)
    }

    #[test]
    fn hair_styles_keep_the_worn_colour_and_dyes_keep_the_worn_style() {
        assert_eq!(parts(Product::CustomPart, "15 2,3 104,105 1,1"), Some(vec![part(2, 104, 7), part(3, 105, 1)]));
        assert_eq!(parts(Product::CustomPartShampoo, "15 2,3 53,54"), Some(vec![part(2, 101, 53), part(3, -1, 54)]));
        assert_eq!(parts(Product::CustomPart, "15 2,3 104,105"), None);
    }

    #[test]
    fn a_saddle_is_added_to_the_other_parts() {
        assert_eq!(parts(Product::Saddle, "15 4 9 0 77"), Some(vec![part(4, 9, 0), part(2, 101, 7), part(5, 1, 1)]));
        assert_eq!(parts(Product::Saddle, "15 2 9 0 77"), Some(vec![part(2, 9, 0), part(5, 1, 1)]));
    }

    #[test]
    fn products_know_their_button_and_their_pet() {
        assert_eq!(Product::Saddle.button(Saddle::Worn), "replace_product_saddle");
        assert_eq!(Product::of_category(22), Some(Product::Fertilize));
        assert_eq!(Product::of_category(19), None);
        assert_eq!((target_type("16"), target_type(""), target_type("-1")), (Some(16), None, None));
        assert_eq!(dye(Product::Shampoo, "15 Light-Blue").as_deref(), Some("Light-Blue"));
    }
}
