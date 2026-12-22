pub const MAX_RECIPIENTS: usize = 6;
const MINUTES_PER_DAY: f64 = 1440.0;
pub const DEFAULT_BULK_LIMIT: i32 = 500;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recipient {
    pub id: i32,
    pub name: String,
}

pub fn final_price(price: i32, fee_percentage: i32, half_tax_limit: i32) -> i32 {
    let price = price as f64;
    let tax = price * (fee_percentage as f64 / 100.0 + 0.5 * price / half_tax_limit as f64);
    let fee = ((1000.0 * tax).round() / 1000.0).ceil();
    (price - fee) as i32
}

pub fn recipients(friends: &[Recipient], search: &str) -> Vec<Option<Recipient>> {
    let query = search.trim().to_lowercase();
    let matching: Vec<&Recipient> = friends.iter().filter(|f| f.name.to_lowercase().contains(&query)).collect();
    let exact = matching.iter().find(|f| f.name.to_lowercase() == query).copied();
    let ordered: Vec<&Recipient> = match exact {
        Some(e) => std::iter::once(e).chain(matching.iter().copied().filter(|f| f.id != e.id)).collect(),
        None => matching,
    };
    let limited = ordered.into_iter().take(MAX_RECIPIENTS).map(|f| Some(f.clone()));
    if query.is_empty() { std::iter::once(None).chain(limited).collect() } else { limited.collect() }
}

pub fn clamp_amount(text: &str, max: i32) -> i32 {
    match text.trim().parse::<i32>() {
        Ok(n) if n >= 1 => n.min(max),
        _ => 1,
    }
}

pub fn days(expiration_minutes: i32) -> String {
    let days = f64::from(expiration_minutes) / MINUTES_PER_DAY;
    if days.fract() == 0.0 { format!("{}", days as i64) } else { format!("{days}") }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn friend(id: i32, name: &str) -> Recipient {
        Recipient { id, name: name.into() }
    }

    #[test]
    fn final_price_takes_the_fee_and_the_half_tax() {
        assert_eq!(final_price(100, 1, 10000), 98);
        assert_eq!(final_price(10, 1, 10000), 9);
        assert_eq!(final_price(1, 0, 10000), 1);
    }

    #[test]
    fn recipients_start_with_the_public_offer_until_a_search_puts_the_exact_name_first() {
        let friends = vec![friend(1, "Alma"), friend(2, "Nico"), friend(3, "Almario")];
        assert_eq!(recipients(&friends, ""), vec![None, Some(friend(1, "Alma")), Some(friend(2, "Nico")), Some(friend(3, "Almario"))]);
        assert_eq!(recipients(&friends, "almario"), vec![Some(friend(3, "Almario"))]);
        let alm = recipients(&[friend(3, "Almario"), friend(1, "Alma")], "alma");
        assert_eq!(alm, vec![Some(friend(1, "Alma")), Some(friend(3, "Almario"))]);
        assert!(recipients(&friends, "zz").is_empty());
    }

    #[test]
    fn amounts_fall_back_to_one_and_cap_at_the_maximum() {
        assert_eq!((clamp_amount("", 5), clamp_amount("0", 5), clamp_amount("9", 5), clamp_amount("3", 5)), (1, 1, 5, 3));
        assert_eq!((days(2880), days(2160)), ("2".to_string(), "1.5".to_string()));
    }
}
