pub trait Portable: Send {}

impl<T: Send> Portable for T {}

pub fn block_on<F: Future>(work: F) -> F::Output {
    pollster::block_on(work)
}

pub fn spawn<F, Fut>(name: &str, work: F)
where
    F: FnOnce() -> Fut + Send + 'static,
    Fut: Future<Output = ()>,
{
    if let Err(e) = std::thread::Builder::new().name(name.into()).spawn(move || block_on(work())) {
        log::error!("{name} did not start: {e}");
    }
}

pub async fn breathe() {}

pub async fn gather<T, R>(items: &[T], workers: usize, work: impl AsyncFn(&T) -> R + Sync) -> Vec<R>
where
    T: Sync,
    R: Send,
{
    let share = items.len().div_ceil(workers.max(1)).max(1);
    let work = &work;
    std::thread::scope(|scope| {
        let threads: Vec<_> = items
            .chunks(share)
            .map(|chunk| scope.spawn(move || chunk.iter().map(|item| block_on(work(item))).collect::<Vec<R>>()))
            .collect();
        threads.into_iter().flat_map(|thread| thread.join().unwrap_or_default()).collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gathered_results_keep_the_order_of_their_items() {
        let items: Vec<u32> = (0..23).collect();
        let doubled = block_on(gather(&items, 4, async |item| item * 2));
        assert_eq!(doubled, items.iter().map(|item| item * 2).collect::<Vec<_>>());
        assert!(block_on(gather(&[] as &[u32], 4, async |item| *item)).is_empty());
    }
}
