use crate::wire::{Reader, WireResult, Writer};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MarketplaceConfiguration {
    pub enabled: bool,
    pub commission: i32,
    pub token_batch_price: i32,
    pub token_batch_size: i32,
    pub offer_min_price: i32,
    pub offer_max_price: i32,
    pub expiration_hours: i32,
    pub average_price_period: i32,
    pub selling_fee_percentage: i32,
    pub revenue_limit: i32,
    pub half_tax_limit: i32,
    pub nft: Option<NftMarketplaceConfiguration>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct NftMarketplaceConfiguration {
    pub enabled: bool,
    pub offer_min_price: i32,
    pub offer_max_price: i32,
    pub expiration_minutes: i32,
    pub average_price_period: i32,
    pub selling_fee_percentage: i32,
    pub half_tax_limit: i32,
}

impl MarketplaceConfiguration {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let (enabled, commission, token_batch_price, token_batch_size) = (r.bool()?, r.int()?, r.int()?, r.int()?);
        let (offer_min_price, offer_max_price, expiration_hours, average_price_period) = (r.int()?, r.int()?, r.int()?, r.int()?);
        let (selling_fee_percentage, revenue_limit, half_tax_limit) = (r.int()?, r.int()?, r.int()?);
        let nft = if r.remaining() > 0 {
            Some(NftMarketplaceConfiguration {
                enabled: r.bool()?,
                offer_min_price: r.int()?,
                offer_max_price: r.int()?,
                expiration_minutes: r.int()?,
                average_price_period: r.int()?,
                selling_fee_percentage: r.int()?,
                half_tax_limit: r.int()?,
            })
        } else {
            None
        };
        Ok(Self {
            enabled,
            commission,
            token_batch_price,
            token_batch_size,
            offer_min_price,
            offer_max_price,
            expiration_hours,
            average_price_period,
            selling_fee_percentage,
            revenue_limit,
            half_tax_limit,
            nft,
        })
    }

    pub fn write(&self, w: &mut Writer) {
        w.bool(self.enabled).int(self.commission).int(self.token_batch_price).int(self.token_batch_size);
        w.int(self.offer_min_price).int(self.offer_max_price).int(self.expiration_hours).int(self.average_price_period);
        w.int(self.selling_fee_percentage).int(self.revenue_limit).int(self.half_tax_limit);
        if let Some(n) = &self.nft {
            w.bool(n.enabled).int(n.offer_min_price).int(n.offer_max_price).int(n.expiration_minutes);
            w.int(n.average_price_period).int(n.selling_fee_percentage).int(n.half_tax_limit);
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MarketplaceItemStats {
    pub average_price: i32,
    pub offer_count: i32,
    pub history_length: i32,
    pub history: Vec<(i32, i32, i32)>,
    pub furni: Option<(i32, i32)>,
    pub lowest_current_price: i32,
    pub suggested_price: i32,
}

impl MarketplaceItemStats {
    fn parse_with(r: &mut Reader, furni: bool) -> WireResult<Self> {
        let (average_price, offer_count, history_length) = (r.int()?, r.int()?, r.int()?);
        let history = (0..r.int()?.max(0)).map(|_| Ok((r.int()?, r.int()?, r.int()?))).collect::<WireResult<_>>()?;
        let furni = if furni { Some((r.int()?, r.int()?)) } else { None };
        Ok(Self { average_price, offer_count, history_length, history, furni, lowest_current_price: r.int()?, suggested_price: r.int()? })
    }

    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Self::parse_with(r, true)
    }

    pub fn parse_nft(r: &mut Reader) -> WireResult<Self> {
        Self::parse_with(r, false)
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.average_price).int(self.offer_count).int(self.history_length).int(self.history.len() as i32);
        for &(day, average, sold) in &self.history {
            w.int(day).int(average).int(sold);
        }
        if let Some((category, type_id)) = self.furni {
            w.int(category).int(type_id);
        }
        w.int(self.lowest_current_price).int(self.suggested_price);
    }
}
