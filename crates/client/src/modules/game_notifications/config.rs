use ahash::AHashMap;
use ui::dom::{self, Element};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StyleConfig {
    pub icon: Option<String>,
    pub link: Option<String>,
    pub layout: Option<String>,
    pub view: Option<String>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ViewConfig {
    pub fade_in: f64,
    pub display: f64,
    pub fade_out: f64,
    pub swipe_out: f64,
    pub swipe_distance: f64,
    pub height: Option<i32>,
}

#[derive(Debug, Clone, Default)]
pub struct Config {
    styles: AHashMap<String, StyleConfig>,
    views: AHashMap<String, ViewConfig>,
}

const DEFAULT_VIEW: &str = "view";

fn map_entries(var: &Element) -> impl Iterator<Item = &Element> {
    var.child("value").and_then(|v| v.child("Map")).into_iter().flat_map(|m| m.children_named("var"))
}

fn values(var: &Element) -> AHashMap<&str, &str> {
    map_entries(var).filter_map(|v| Some((v.attr("key")?, v.attr("value")?))).collect()
}

fn number(values: &AHashMap<&str, &str>, key: &str) -> f64 {
    values.get(key).and_then(|v| v.trim().parse().ok()).unwrap_or(0.0)
}

impl Config {
    pub fn parse(xml: &str) -> Self {
        let Ok(root) = dom::parse(xml) else { return Self::default() };
        let mut config = Self::default();
        for var in root.children_named("var") {
            let Some(key) = var.attr("key") else { continue };
            if key == "styles" {
                for style in map_entries(var) {
                    let Some(name) = style.attr("key") else { continue };
                    let v = values(style);
                    let get = |k: &str| v.get(k).map(|s| s.to_string());
                    let parsed =
                        StyleConfig { icon: get("icon"), link: get("internallink"), layout: get("customlayout"), view: get("customview") };
                    config.styles.insert(name.to_string(), parsed);
                }
                continue;
            }
            let v = values(var);
            let view = ViewConfig {
                fade_in: number(&v, "time_fade_in"),
                display: number(&v, "time_display"),
                fade_out: number(&v, "time_fade_out"),
                swipe_out: number(&v, "time_swipe_out"),
                swipe_distance: number(&v, "distance_swipe_out"),
                height: v.get("height").and_then(|h| h.trim().parse().ok()),
            };
            config.views.insert(key.to_string(), view);
        }
        config
    }

    pub fn style(&self, name: &str) -> Option<&StyleConfig> {
        self.styles.get(name)
    }

    pub fn view(&self, name: Option<&str>) -> ViewConfig {
        self.views.get(name.unwrap_or(DEFAULT_VIEW)).copied().unwrap_or_default()
    }

    pub fn default_view(&self) -> ViewConfig {
        self.view(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const XML: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<variables>
  <var key="styles"><value><Map>
    <var key="achievement"><value><Map><var key="internallink" value="questengine/achievements"/></Map></value></var>
    <var key="info"><value><Map><var key="icon" value="if_icon_temp_png"/></Map></value></var>
    <var key="wired"><value><Map>
      <var key="customlayout" value="layout_notification_wired_xml"/>
      <var key="customview" value="wired_view"/>
    </Map></value></var>
    <var key="clubgift"><value><Map></Map></value></var>
  </Map></value></var>
  <var key="view"><value><Map>
    <var key="time_fade_in" value="1000"/><var key="time_display" value="15000"/><var key="height" value="70"/>
  </Map></value></var>
  <var key="wired_view"><value><Map><var key="time_display" value="10000"/></Map></value></var>
</variables>"#;

    #[test]
    fn styles_and_views_come_from_the_config() {
        let c = Config::parse(XML);
        assert_eq!(c.style("achievement").and_then(|s| s.link.as_deref()), Some("questengine/achievements"));
        assert_eq!(c.style("info").and_then(|s| s.icon.as_deref()), Some("if_icon_temp_png"));
        assert_eq!(c.style("wired").and_then(|s| s.view.as_deref()), Some("wired_view"));
        assert_eq!(c.style("clubgift"), Some(&StyleConfig::default()));
        assert_eq!(c.style("respect"), None);
        assert_eq!((c.default_view().fade_in, c.default_view().height), (1000.0, Some(70)));
        assert_eq!((c.view(Some("wired_view")).display, c.view(Some("wired_view")).height), (10000.0, None));
    }
}
