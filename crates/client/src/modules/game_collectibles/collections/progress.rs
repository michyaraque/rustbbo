const COMPLETE: u32 = 0x00_91_0A;
const NOT_STARTED: u32 = 0x88_00_15;
const START: u32 = 0xBB_5B_00;
const MIDDLE: u32 = 0xC5_A3_00;
const END: u32 = 0x88_B4_00;
const FIRST: f64 = 1.0;
const HALF: f64 = 50.0;
const LAST: f64 = 99.0;

fn blend(from: u32, to: u32, ratio: f64) -> u32 {
    [16, 8, 0].into_iter().fold(0, |color, shift| {
        let channel = |value: u32| f64::from((value >> shift) & 0xFF);
        let mixed = channel(from) + ratio * (channel(to) - channel(from));
        color | (((mixed + 0.5).floor() as u32) << shift)
    })
}

pub fn color(collected: usize, total: usize) -> u32 {
    if collected == total {
        return COMPLETE;
    }
    if collected == 0 {
        return NOT_STARTED;
    }
    let percent = collected as f64 * 100.0 / total as f64;
    if percent <= HALF {
        blend(START, MIDDLE, (percent - FIRST) / (HALF - FIRST))
    } else {
        blend(MIDDLE, END, (percent - HALF) / (LAST - HALF))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_run_from_red_to_green() {
        assert_eq!((color(4, 4), color(0, 4)), (37_130, 8_912_917));
        assert_eq!((color(1, 100), color(50, 100), color(99, 100)), (12_278_528, 12_952_320, 8_958_976));
        assert_eq!((START, MIDDLE, END), (12_278_528, 12_952_320, 8_958_976));
    }
}
