use assets::furni::{AnimationLayer, FurniModel, Sequence, SizeData};

use super::{AnimationFrame, Dice, FRAME_REPEAT_FOREVER, is_transition_from, is_transition_to};

pub fn size_index(model: &FurniModel, scale: i32) -> usize {
    let sizes = &model.sizes;
    let mut index = 0;
    if scale > 0 {
        for r in 1..sizes.len() {
            let (a, s) = (sizes[r].size as f64, sizes[r - 1].size as f64);
            let e = scale as f64;
            if a > e {
                if a / e < e / s {
                    index = r;
                }
                break;
            }
            index = r;
        }
    }
    index
}

pub fn size_data(model: &FurniModel, scale: i32) -> Option<&SizeData> {
    model.sizes.get(size_index(model, scale))
}

pub fn size_value(model: &FurniModel, scale: i32) -> i32 {
    model.sizes.get(size_index(model, scale)).map_or(-1, |s| s.size as i32)
}

fn animation(size: Option<&SizeData>, id: i32) -> Option<&assets::furni::Animation> {
    size.and_then(|s| s.animation(id as u32))
}

pub fn has_animation(size: Option<&SizeData>, id: i32) -> bool {
    animation(size, id).is_some()
}

pub fn state_animation(size: Option<&SizeData>, index: i32) -> i32 {
    let states = || size.into_iter().flat_map(|s| &s.animations).map(|a| a.id as i32).filter(|&id| !is_transition_to(id) && !is_transition_from(id));
    let count = states().count();
    match usize::try_from(index) {
        Ok(index) if count > 0 => states().nth(index % count).unwrap_or(0),
        _ => 0,
    }
}

pub fn is_immediate_change(size: Option<&SizeData>, id: i32, from: i32) -> bool {
    animation(size, id).is_some_and(|a| a.immediate_changes.contains(&from))
}

pub fn start_frame(size: Option<&SizeData>, id: i32, dice: &mut impl Dice) -> i32 {
    match animation(size, id) {
        Some(a) if a.random_start => {
            let count = if a.layers.is_empty() { -1 } else { a.frame_count() as i32 };
            (dice.unit() * count as f64).floor() as i32
        }
        _ => 0,
    }
}

pub fn frame(size: Option<&SizeData>, id: i32, direction: i32, layer: usize, counter: i32, dice: &mut impl Dice) -> Option<AnimationFrame> {
    layer_frame(animation(size, id)?.layer(layer)?, direction, counter, dice)
}

#[allow(clippy::too_many_arguments)]
pub fn frame_from_sequence(
    size: Option<&SizeData>,
    id: i32,
    direction: i32,
    layer: usize,
    sequence: i32,
    offset: i32,
    counter: i32,
    dice: &mut impl Dice,
) -> Option<AnimationFrame> {
    let data = animation(size, id)?.layer(layer)?;
    let index = usize::try_from(sequence).ok().filter(|&i| i < data.sequences.len())?;
    let seq = &data.sequences[index];
    if offset >= seq.frame_count() as i32 {
        return layer_frame(data, direction, counter, dice);
    }
    specific(data, direction, seq, index, offset, false, dice)
}

fn layer_frame(layer: &AnimationLayer, direction: i32, counter: i32, dice: &mut impl Dice) -> Option<AnimationFrame> {
    let count = layer.total_frames() as i32;
    if count < 1 {
        return None;
    }
    let mut t = counter / layer.frame_repeat as i32;
    if !layer.random {
        let loops = t / count;
        t %= count;
        let mut last = false;
        if (layer.loop_count > 0 && loops >= layer.loop_count) || (layer.loop_count <= 0 && count == 1) {
            t = count - 1;
            last = true;
        }
        let mut start = 0;
        for (index, seq) in layer.sequences.iter().enumerate() {
            let span = seq.frame_count() as i32;
            if t < start + span {
                return specific(layer, direction, seq, index, t - start, last, dice);
            }
            start += span;
        }
        return None;
    }
    let index = (layer.sequences.len() as f64 * dice.unit()).floor() as usize;
    let seq = layer.sequences.get(index)?;
    if seq.frame_count() < 1 {
        return None;
    }
    specific(layer, direction, seq, index, 0, false, dice)
}

fn frame_index(seq: &Sequence, position: i32, dice: &mut impl Dice) -> i32 {
    if position < 0 || position >= seq.frame_count() as i32 {
        return -1;
    }
    if !seq.random {
        return position;
    }
    let len = seq.frames.len() as i32;
    let pick = (dice.unit() * len as f64).floor() as i32;
    if pick == len { pick - 1 } else { pick }
}

fn specific(
    layer: &AnimationLayer,
    direction: i32,
    seq: &Sequence,
    seq_index: usize,
    position: i32,
    last: bool,
    dice: &mut impl Dice,
) -> Option<AnimationFrame> {
    let o = frame_index(seq, position, dice);
    if seq.frames.is_empty() || o < 0 || o >= seq.frame_count() as i32 {
        return None;
    }
    let raw = o as usize % seq.frames.len();
    let data = seq.group_frame(raw);
    let mut x = data.offset_x(direction);
    let mut y = data.offset_y(direction);
    if data.random_x != 0 {
        x += (data.random_x as f64 * dice.unit()).trunc() as i32;
    }
    if data.random_y != 0 {
        y += (data.random_y as f64 * dice.unit()).trunc() as i32;
    }
    let repeats = seq.remaining_repeats(raw) as i32;
    let frame_repeats = if last { FRAME_REPEAT_FOREVER } else { layer.frame_repeat as i32 * repeats };
    let is_last = !layer.random && !seq.random && seq_index == layer.sequences.len() - 1 && position == seq.frame_count() as i32 - 1;
    Some(AnimationFrame::allocate(data.id, x, y, repeats, frame_repeats, is_last, seq_index as i32, position))
}
