mod support;

use std::collections::BTreeMap;

use protocol_sync::files::{Versions, format_json, read_json, read_protocols};
use protocol_sync::sync::{SyncOptions, synchronize};
use serde_json::json;
use support::*;

#[test]
fn sync_discovers_a_release_writes_the_protocol_and_updates_the_manifest() {
    let dir = temp_dir("protocol-sync");
    let out_dir = dir.join("protocols");
    let cache_dir = dir.join("cache");
    let base_release = "300_fixture-js-base";
    let next_release = "301_fixture-js-next";
    let base_events = vec![
        Message::new("AlphaEvent", 10, "AlphaEvent", text_event("AlphaEvent", "AlphaParser")),
        Message::new("BetaEvent", 20, "BetaEvent", count_event("BetaEvent", "BetaParser")),
        Message::new("EmptyOneEvent", 30, "EmptyOneEvent", empty_event("EmptyOneEvent", "OneParser")),
        Message::new("EmptyTwoEvent", 40, "EmptyTwoEvent", empty_event("EmptyTwoEvent", "TwoParser")),
    ];
    let base_composers = vec![
        Message::new("OneComposer", 50, "OneComposer", value_composer("OneComposer")),
        Message::new("TwoComposer", 60, "TwoComposer", empty_composer("TwoComposer")),
        Message::new("ThreeComposer", 70, "ThreeComposer", empty_composer("ThreeComposer")),
        Message::new("HelloComposer", 100, "HelloComposer", hello_composer("HelloComposer", base_release, "getMessageArray")),
    ];
    let next_events = vec![
        Message::new("AlphaEvent", 20, "AlphaEvent", text_event("AlphaEvent", "AlphaParser")),
        Message::new("BetaEvent", 10, "BetaEvent", count_event_changed("BetaEvent", "BetaParser")),
        Message::new("NewEvent", 50, "NewEvent", triple_event("NewEvent", "NewParser")),
        Message::new("EmptyOneEvent", 40, "EmptyOneEvent", empty_event("EmptyOneEvent", "OneParser")),
        Message::new("EmptyTwoEvent", 30, "EmptyTwoEvent", empty_event("EmptyTwoEvent", "TwoParser")),
    ];
    let next_composers = vec![
        Message::new("OneComposer", 60, "OneComposer", value_composer("OneComposer")),
        Message::new("TwoComposer", 70, "TwoComposer", empty_composer("TwoComposer")),
        Message::new("ThreeComposer", 50, "ThreeComposer", empty_composer("ThreeComposer")),
        Message::new("NewComposer", 80, "NewComposer", pair_composer("NewComposer")),
        Message::new("HelloComposer", 200, "HelloComposer", hello_composer("HelloComposer", next_release, "getMessageArray")),
    ];
    std::fs::create_dir_all(&out_dir).expect("out dir");
    std::fs::create_dir_all(&cache_dir).expect("cache dir");
    let base_protocol = protocol_fixture(base_release, &base_events, &base_composers);
    std::fs::write(out_dir.join("300.json"), format_json(&base_protocol).expect("json")).expect("write");
    std::fs::write(cache_dir.join(format!("{base_release}.js")), build_launcher(base_release, &base_events, &base_composers))
        .expect("write");
    std::fs::write(cache_dir.join(format!("{next_release}.js")), build_launcher(next_release, &next_events, &next_composers))
        .expect("write");
    let http = FakeHttp::new()
        .json("https://www.habbo.zz/gamedata/clienturls", json!({ "html-windows": "https://cdn.example/native.json" }))
        .json("https://cdn.example/native.json", json!({ "releaseId": next_release }));
    let options = SyncOptions {
        out_dir: out_dir.clone(),
        cache_dir: cache_dir.clone(),
        hotels: vec!["zz".to_string()],
        threshold: 0.9,
        force: false,
    };
    let mut log = |_: &str| {};
    let first = synchronize(&http, &options, &mut log).expect("sync");
    assert_eq!(first.written, vec!["301".to_string()]);
    assert!(first.manifest_changed);
    let protocols = read_protocols(&out_dir).expect("protocols");
    assert_eq!(protocols.keys().map(String::as_str).collect::<Vec<_>>(), vec!["300", "301"]);
    assert_eq!(
        protocols["301"].incoming,
        BTreeMap::from([
            ("Alpha".to_string(), 20),
            ("Beta".to_string(), 10),
            ("EmptyOne".to_string(), 40),
            ("EmptyTwo".to_string(), 30),
        ])
    );
    assert_eq!(
        protocols["301"].outgoing,
        BTreeMap::from([
            ("Hello".to_string(), 200),
            ("One".to_string(), 60),
            ("Three".to_string(), 50),
            ("Two".to_string(), 70),
        ])
    );
    let manifest: Versions = read_json(&out_dir.join("versions.json")).expect("json").expect("manifest");
    assert_eq!(manifest.hotels.len(), 1);
    assert_eq!(manifest.hotels["zz"], "301");
    assert_eq!(manifest.releases.len(), 2);
    assert_eq!(manifest.releases["300"], base_release);
    assert_eq!(manifest.releases["301"], next_release);
    assert_eq!(manifest.protocols, vec!["300", "301"]);
    std::fs::write(out_dir.join("overrides.json"), format_json(&json!({ next_release: { "incoming": { "NewEvent": 50 } } })).expect("json"))
        .expect("write");
    let second = synchronize(&http, &options, &mut log).expect("sync");
    assert_eq!(second.written, vec!["301".to_string()]);
    assert!(!second.manifest_changed);
    let protocols = read_protocols(&out_dir).expect("protocols");
    assert_eq!(protocols["301"].incoming["New"], 50);
    std::fs::remove_dir_all(&dir).ok();
}
