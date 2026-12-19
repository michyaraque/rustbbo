mod support;

use std::collections::BTreeMap;

use protocol_sync::files::{read_protocols, versions_data, write_if_changed, write_json_if_changed};
use protocol_sync::http::Found;
use protocol_sync::files::format_json;
use protocol_sync::protocol::{FORMAT, Handshake, ProtocolFile, Release};
use support::temp_dir;

fn protocol(release: &str) -> ProtocolFile {
    ProtocolFile {
        format: FORMAT,
        release: Release::parse(release).expect("release"),
        handshake: Handshake {
            subprotocol: "fixture-sub".into(),
            client_type: "FIXTYPE".into(),
            capabilities: vec!["fixture_cap".into()],
            rsa_modulus: String::new(),
        },
        incoming: BTreeMap::new(),
        outgoing: BTreeMap::new(),
    }
}

#[test]
fn manifest_lists_hotels_in_the_configured_order_and_protocols_by_number() {
    let hotels = BTreeMap::from([
        ("bb".to_string(), Found { release: "146_fixture-js-b".into(), major: "146".into() }),
        ("aa".to_string(), Found { release: "145_fixture-js-a".into(), major: "145".into() }),
        ("cc".to_string(), Found { release: "144_fixture-js-c".into(), major: "144".into() }),
    ]);
    let protocols = BTreeMap::from([("146".to_string(), protocol("146_fixture-js-b")), ("145".to_string(), protocol("145_fixture-js-a"))]);
    let manifest = versions_data(&hotels, &["aa".to_string(), "bb".to_string(), "cc".to_string(), "dd".to_string()], &protocols);
    assert_eq!(manifest.hotels.len(), 3);
    assert_eq!(manifest.hotels["aa"], "145");
    assert_eq!(manifest.hotels["bb"], "146");
    assert_eq!(manifest.hotels["cc"], "144");
    assert_eq!(manifest.releases.len(), 2);
    assert_eq!(manifest.releases["145"], "145_fixture-js-a");
    assert_eq!(manifest.releases["146"], "146_fixture-js-b");
    assert_eq!(manifest.protocols, vec!["145", "146"]);
    assert_eq!(manifest.hotels.keys().map(String::as_str).collect::<Vec<_>>(), vec!["aa", "bb", "cc"]);
}

#[test]
fn protocol_folder_reads_only_numbered_files_and_changes_are_written_once() {
    let dir = temp_dir("protocol-files");
    let file = dir.join("146.json");
    std::fs::write(&file, format_json(&protocol("146_fixture-js-b")).expect("json")).expect("write");
    std::fs::write(dir.join("versions.json"), "{}\n").expect("write");
    let protocols = read_protocols(&dir).expect("protocols");
    assert_eq!(protocols.keys().map(String::as_str).collect::<Vec<_>>(), vec!["146"]);
    let content = std::fs::read_to_string(&file).expect("read");
    assert!(!write_if_changed(&file, &content).expect("write"));
    assert!(write_json_if_changed(&dir.join("147.json"), &protocol("147_fixture-js-c")).expect("write"));
    let protocols = read_protocols(&dir).expect("protocols");
    assert_eq!(protocols.keys().map(String::as_str).collect::<Vec<_>>(), vec!["146", "147"]);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn the_key_is_written_in_lines_and_read_back_whole() {
    let mut file = protocol("148_fixture-js-d");
    file.handshake.rsa_modulus = "ab".repeat(40);
    let text = format_json(&file).expect("json");
    let value: serde_json::Value = serde_json::from_str(&text).expect("value");
    let lines = value["handshake"]["rsa_modulus"].as_array().expect("lines");
    assert_eq!(lines.iter().map(|line| line.as_str().expect("line").len()).collect::<Vec<_>>(), vec![64, 16]);
    assert_eq!(serde_json::from_str::<ProtocolFile>(&text).expect("file"), file);
}

#[test]
fn invalid_protocol_files_are_rejected() {
    let mut repeated = protocol("149_fixture-js-e");
    repeated.incoming = BTreeMap::from([("One".to_string(), 7), ("Two".to_string(), 7)]);
    assert!(repeated.validate().is_err());
    let mut mismatched = protocol("149_fixture-js-e");
    mismatched.release.major = 150;
    assert!(mismatched.validate().is_err());
    let mut text = format_json(&protocol("149_fixture-js-e")).expect("json");
    text = text.replacen("\"format\": 2", "\"format\": 2,\n \"extra\": 1", 1);
    assert!(serde_json::from_str::<ProtocolFile>(&text).is_err());
}

#[test]
fn the_committed_protocol_files_are_in_canonical_form() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../crates/proto/protocols");
    let protocols = read_protocols(&dir).expect("protocols");
    assert!(!protocols.is_empty());
    for (major, file) in &protocols {
        let text = std::fs::read_to_string(dir.join(format!("{major}.json"))).expect("read");
        assert_eq!(format_json(file).expect("json"), text.replace("\r\n", "\n"), "{major}.json");
    }
}
