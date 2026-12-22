use proto::messages::{CollectibleItem, NftAsset};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TokenStack {
    pub item: CollectibleItem,
    pub assets: Vec<i64>,
}

pub fn stack(assets: Vec<NftAsset>) -> Vec<TokenStack> {
    let mut stacks: Vec<TokenStack> = Vec::new();
    for asset in assets {
        match stacks.iter_mut().find(|stack| stack.item.product_code == asset.item.product_code) {
            Some(stack) => stack.assets.push(asset.asset_id),
            None => stacks.push(TokenStack { item: asset.item, assets: vec![asset.asset_id] }),
        }
    }
    stacks
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_of_the_same_product_share_a_cell() {
        let asset = |asset_id: i64, code: &str| NftAsset {
            asset_id,
            item: CollectibleItem { product_code: code.into(), ..CollectibleItem::default() },
        };
        let stacks = stack(vec![asset(5, "lamp"), asset(6, "sofa"), asset(7, "lamp")]);
        assert_eq!(stacks.iter().map(|stack| stack.assets.clone()).collect::<Vec<_>>(), [vec![5, 7], vec![6]]);
    }
}
