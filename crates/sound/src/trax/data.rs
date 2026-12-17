#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChannelItem {
    pub id: i32,
    pub length: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Channel {
    pub id: i32,
    pub items: Vec<ChannelItem>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TraxData {
    pub channels: Vec<Channel>,
    meta: Vec<(String, String)>,
}

pub(crate) fn parse_int(text: &str) -> Option<i32> {
    let t = text.trim_start();
    let (sign, digits) = match t.as_bytes().first() {
        Some(b'-') => (-1i64, &t[1..]),
        Some(b'+') => (1, &t[1..]),
        _ => (1, t),
    };
    let end = digits.bytes().position(|b| !b.is_ascii_digit()).unwrap_or(digits.len());
    if end == 0 {
        return None;
    }
    digits[..end].parse::<i64>().ok().map(|v| (sign * v).clamp(i32::MIN as i64, i32::MAX as i64) as i32)
}

impl TraxData {
    pub fn parse(text: &str) -> Self {
        let parts: Vec<&str> = text.split(':').collect();
        let last = parts.last().copied().unwrap_or_default();
        let mut meta: Vec<(String, String)> = Vec::new();
        let body = if last.contains("meta") {
            for pair in last.split(';') {
                let mut kv = pair.split(',');
                let (key, value) = (kv.next().unwrap_or_default(), kv.next().unwrap_or_default());
                if !meta.iter().any(|(k, _)| k == key) {
                    meta.push((key.to_string(), value.to_string()));
                }
            }
            &parts[..parts.len() - 1]
        } else {
            &parts[..]
        };
        let mut channels = Vec::new();
        for s in 0..body.len().div_ceil(2) {
            let head = body.get(s * 2).copied().unwrap_or_default();
            if head.is_empty() {
                continue;
            }
            let Some(id) = parse_int(head) else { return Self { channels, meta } };
            let mut channel = Channel { id, items: Vec::new() };
            for entry in body.get(s * 2 + 1).copied().unwrap_or_default().split(';') {
                let fields: Vec<&str> = entry.split(',').collect();
                if fields.len() != 2 {
                    return Self { channels, meta };
                }
                let (Some(id), Some(length)) = (parse_int(fields[0]), parse_int(fields[1])) else {
                    return Self { channels, meta };
                };
                channel.items.push(ChannelItem { id, length });
            }
            channels.push(channel);
        }
        Self { channels, meta }
    }

    pub fn sample_ids(&self) -> Vec<i32> {
        let mut ids = Vec::new();
        for item in self.channels.iter().flat_map(|c| &c.items) {
            if !ids.contains(&item.id) {
                ids.push(item.id);
            }
        }
        ids
    }

    fn meta(&self, key: &str) -> Option<&str> {
        self.meta.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
    }

    pub fn has_meta_data(&self) -> bool {
        self.meta("meta").is_some()
    }

    pub fn meta_cut_mode(&self) -> bool {
        self.meta("c") == Some("1")
    }

    pub fn meta_tempo(&self) -> f64 {
        self.meta("t").and_then(|t| t.trim().parse().ok()).unwrap_or(0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn channels_and_items() {
        let data = TraxData::parse("1:10,4;0,2:2:11,8");
        assert_eq!(data.channels.len(), 2);
        assert_eq!(data.channels[0].id, 1);
        assert_eq!(data.channels[0].items, vec![ChannelItem { id: 10, length: 4 }, ChannelItem { id: 0, length: 2 }]);
        assert_eq!(data.channels[1].items, vec![ChannelItem { id: 11, length: 8 }]);
        assert_eq!(data.sample_ids(), vec![10, 0, 11]);
        assert!(!data.has_meta_data());
    }

    #[test]
    fn meta_block_is_split_off() {
        let data = TraxData::parse("1:7,2:meta;c,1;t,120");
        assert!(data.has_meta_data());
        assert!(data.meta_cut_mode());
        assert_eq!(data.meta_tempo(), 120.0);
        assert_eq!(data.channels.len(), 1);
    }

    #[test]
    fn malformed_item_stops_parsing_and_drops_the_channel() {
        let data = TraxData::parse("1:7,2:2:9,1,3");
        assert_eq!(data.channels.len(), 1);
        assert_eq!(data.channels[0].id, 1);
    }

    #[test]
    fn a_dangling_channel_id_without_items_stops_parsing() {
        let data = TraxData::parse("1:7,2:2");
        assert_eq!(data.channels.len(), 1);
    }
}
