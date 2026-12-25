use render::headless;

const PICTURE: u32 = 1000;
const PAGES: usize = 24;
const SPARE: u64 = 96 << 20;

#[test]
fn the_card_reserves_little_more_than_the_pictures_take() {
    let Some(mut renderer) = headless() else { return };
    if renderer.device.generate_allocator_report().is_none() {
        return;
    }
    let pixels = vec![u8::MAX; (PICTURE * PICTURE * 4) as usize];
    let mut kept = Vec::new();
    while renderer.atlas.page_count() < PAGES {
        kept.push(renderer.upload(PICTURE, PICTURE, &pixels).expect("atlas room"));
        renderer.queue.submit([]);
        renderer.device.poll(wgpu::PollType::wait_indefinitely()).expect("the card answers");
    }
    let report = renderer.device.generate_allocator_report().expect("a report");
    let resident = renderer.atlas.resident_bytes();
    let reserved = report.total_reserved_bytes;
    println!("resident {} MiB, reserved {} MiB in {} blocks", resident >> 20, reserved >> 20, report.blocks.len());
    assert!(reserved <= resident + SPARE, "{} MiB reserved for {} MiB of pictures", reserved >> 20, resident >> 20);
}
