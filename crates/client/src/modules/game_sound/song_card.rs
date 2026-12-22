use proto::messages::SongInfo;

const COLOR_MIN: u64 = 130;
const COLOR_RANGE: u64 = 100;
const COLOR_FACTOR: u64 = 37;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SongCard {
    pub name: String,
    pub creator: String,
    pub length: i32,
    pub disk_color: u32,
}

impl SongCard {
    pub fn of(info: &SongInfo) -> Self {
        Self { name: info.name.clone(), creator: info.creator.clone(), length: info.length, disk_color: disk_color(&info.data) }
    }

    pub fn without_data(name: String, creator: String, length: i32) -> Self {
        Self { name, creator, length, disk_color: disk_color("") }
    }
}

pub fn disk_color(song_data: &str) -> u32 {
    let mut channels = [0u64; 3];
    for (index, unit) in song_data.encode_utf16().enumerate() {
        channels[index % 3] += u64::from(unit) * COLOR_FACTOR;
    }
    channels.iter().fold(0, |color, sum| color << 8 | (sum % COLOR_RANGE + COLOR_MIN) as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disk_colors_come_from_every_third_character_of_the_song() {
        assert_eq!(disk_color(""), 0x82_8282);
        assert_eq!(disk_color("1"), (u32::from(b'1') * 37 % 100 + 130) << 16 | 0x8282);
        assert_eq!(disk_color("AAAA") >> 16, 65 * 2 * 37 % 100 + 130);
        assert_eq!(disk_color("AAAA") & 0xFF, 65 * 37 % 100 + 130);
    }
}
