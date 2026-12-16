use crate::Error;

const MAGIC: u32 = 0x494D_5031;
const HEADER: usize = 80;
const COMMAND: usize = 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Op {
    Move,
    Line,
    Quad,
}

#[derive(Debug, Clone, Copy)]
pub struct Command {
    pub op: Op,
    pub x: f64,
    pub y: f64,
    pub cx: f64,
    pub cy: f64,
}

#[derive(Debug, Clone)]
pub struct Imp1 {
    pub user_id: u32,
    pub normalization_factor: f64,
    pub normalized_em: f64,
    pub filled: bool,
    pub reference_x: f64,
    pub reference_y: f64,
    pub encoded_saz: [u32; 4],
    pub saz_mask: u32,
    pub commands: Vec<Command>,
}

fn u32_at(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

fn f32_at(bytes: &[u8], at: usize) -> f64 {
    f32::from_bits(u32_at(bytes, at)) as f64
}

impl Imp1 {
    pub fn parse(bytes: &[u8]) -> Result<Self, Error> {
        if bytes.len() < HEADER || u32_at(bytes, 0) != MAGIC || u32_at(bytes, 8) as usize != HEADER {
            return Err(Error::Bundle("invalid IMP1 header"));
        }
        let total = u32_at(bytes, 4) as usize;
        let count = u32_at(bytes, 12) as usize;
        if total != HEADER + count * COMMAND || total > bytes.len() {
            return Err(Error::Bundle("inconsistent IMP1 size"));
        }
        let path_type = u32_at(bytes, 28);
        if path_type > 1 {
            return Err(Error::Bundle("unsupported IMP1 path type"));
        }
        let commands = (0..count)
            .map(|i| {
                let at = HEADER + i * COMMAND;
                let op = match u32_at(bytes, at) {
                    0 => Op::Move,
                    1 => Op::Line,
                    2 => Op::Quad,
                    _ => return Err(Error::Bundle("unsupported IMP1 opcode")),
                };
                Ok(Command {
                    op,
                    x: f32_at(bytes, at + 4),
                    y: f32_at(bytes, at + 8),
                    cx: f32_at(bytes, at + 12),
                    cy: f32_at(bytes, at + 16),
                })
            })
            .collect::<Result<_, _>>()?;
        Ok(Self {
            user_id: u32_at(bytes, 16),
            normalization_factor: f32_at(bytes, 20),
            normalized_em: f32_at(bytes, 24),
            filled: path_type == 0,
            reference_x: f32_at(bytes, 36),
            reference_y: f32_at(bytes, 40),
            encoded_saz: [u32_at(bytes, 60), u32_at(bytes, 64), u32_at(bytes, 68), u32_at(bytes, 72)],
            saz_mask: u32_at(bytes, 76),
            commands,
        })
    }
}

fn sextet(c: u8) -> Option<u32> {
    Some(match c {
        b'A'..=b'Z' => c - b'A',
        b'a'..=b'z' => c - b'a' + 26,
        b'0'..=b'9' => c - b'0' + 52,
        b'+' => 62,
        b'/' => 63,
        _ => return None,
    } as u32)
}

pub fn decode_base64(text: &str) -> Result<Vec<u8>, Error> {
    let digits = text.trim_end_matches('=').as_bytes();
    let mut out = Vec::with_capacity(digits.len() * 3 / 4);
    for chunk in digits.chunks(4) {
        let mut word = 0u32;
        for (i, &c) in chunk.iter().enumerate() {
            word |= sextet(c).ok_or(Error::Bundle("invalid base64"))? << (18 - 6 * i);
        }
        let bytes = word.to_be_bytes();
        out.extend_from_slice(&bytes[1..chunk.len()]);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_base64() {
        assert_eq!(decode_base64("TWFu").unwrap(), b"Man");
        assert_eq!(decode_base64("TWE=").unwrap(), b"Ma");
        assert_eq!(decode_base64("TQ==").unwrap(), b"M");
        assert_eq!(decode_base64("TQ").unwrap(), b"M");
        assert!(decode_base64("T!").is_err());
    }
}
