/// A list that arrives in several messages.
pub struct Fragments<T>(Vec<Option<Vec<T>>>);

impl<T> Default for Fragments<T> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl<T> Fragments<T> {
    /// The whole list, when this was the part that was missing.
    pub fn add(&mut self, total: i32, index: i32, items: Vec<T>) -> Option<Vec<T>> {
        const MOST: usize = 1_000;
        let total = usize::try_from(total).unwrap_or_default().clamp(1, MOST);
        if self.0.len() != total {
            self.0 = std::iter::repeat_with(|| None).take(total).collect();
        }
        *self.0.get_mut(usize::try_from(index).unwrap_or_default())? = Some(items);
        if self.0.iter().any(Option::is_none) {
            return None;
        }
        Some(std::mem::take(&mut self.0).into_iter().flatten().flatten().collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_is_whole_when_every_part_is_there() {
        let mut parts = Fragments::default();
        assert_eq!((parts.add(2, 1, vec![3]), parts.add(2, 7, vec![9])), (None, None));
        assert_eq!(parts.add(2, 0, vec![1, 2]), Some(vec![1, 2, 3]));
        assert_eq!(parts.add(1, 0, vec![4]), Some(vec![4]));
    }
}
