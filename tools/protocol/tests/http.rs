mod support;

use protocol_sync::http::{CDN, launcher_url, major_of, release_from_client_urls, site_for, valid_hotel, valid_release};
use serde_json::json;
use support::FakeHttp;

#[test]
fn release_follows_the_clienturls_manifest() {
    let http = FakeHttp::new().json("https://cdn.example/release.json", json!({ "releaseId": "200_fixture-js-abc" }));
    let release = release_from_client_urls(
        &json!({
            "html-windows": "https://cdn.example/release.json",
            "html-windows-version": "ignored",
        }),
        &http,
    )
    .expect("release");
    assert_eq!(release, "200_fixture-js-abc");
    assert_eq!(major_of(&release).expect("major"), "200");
    assert_eq!(http.calls(), vec!["https://cdn.example/release.json".to_string()]);
}

#[test]
fn release_falls_back_to_the_version_field_when_the_manifest_fails() {
    let http = FakeHttp::new().error("https://cdn.example/missing.json");
    let release = release_from_client_urls(
        &json!({
            "html-windows": "https://cdn.example/missing.json",
            "html-windows-version": "201_fixture-js-def",
        }),
        &http,
    )
    .expect("release");
    assert_eq!(release, "201_fixture-js-def");
}

#[test]
fn client_addresses_reject_unsafe_release_names() {
    assert!(valid_release("202_fixture-js-abc"));
    assert!(!valid_release("../202_fixture-js-abc"));
    assert!(!valid_release("202_fixture-js-abc/extra"));
    assert!(major_of("../bad").is_err());
    assert_eq!(
        launcher_url("202_fixture-js-abc", CDN).expect("url"),
        format!("{CDN}/202_fixture-js-abc/habbo-air/HabboAirLauncher.browser.js")
    );
    assert_eq!(site_for("es").expect("site"), "https://www.habbo.es");
    assert_eq!(site_for("sandbox").expect("site"), "https://sandbox.habbo.com");
}

#[test]
fn hotel_names_are_restricted_to_supported_labels() {
    assert!(valid_hotel("es"));
    assert!(valid_hotel("com.br"));
    assert!(valid_hotel("sandbox"));
    assert!(!valid_hotel("com.br.mx"));
    assert!(!valid_hotel("../bad"));
    assert!(!valid_hotel(""));
}
