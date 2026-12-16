use num_bigint::BigUint;
use num_traits::Zero;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CryptoError {
    #[error("bad hex")]
    Hex,
    #[error("bad rsa padding")]
    Padding,
    #[error("bad number")]
    Number,
    #[error("message too long for the key")]
    TooLong,
    #[error("invalid diffie-hellman parameters")]
    Params,
}

pub fn hex_decode(s: &str) -> Result<Vec<u8>, CryptoError> {
    let s = s.trim();
    let padded;
    let s = if s.len() % 2 == 1 {
        padded = format!("0{s}");
        padded.as_str()
    } else {
        s
    };
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).map_err(|_| CryptoError::Hex))
        .collect()
}

pub fn hex_encode(bytes: &[u8]) -> String {
    use std::fmt::Write;
    bytes.iter().fold(String::with_capacity(bytes.len() * 2), |mut s, b| {
        let _ = write!(s, "{b:02x}");
        s
    })
}

pub trait Random {
    fn fill(&mut self, buf: &mut [u8]);
}

pub struct OsRandom;

impl Random for OsRandom {
    fn fill(&mut self, buf: &mut [u8]) {
        getrandom::fill(buf).expect("os random");
    }
}

pub struct RsaKey {
    n: BigUint,
    e: BigUint,
    block: usize,
}

impl RsaKey {
    pub fn from_hex_modulus(hex: &str) -> Result<Self, CryptoError> {
        let n = BigUint::from_bytes_be(&hex_decode(hex)?);
        if n.is_zero() {
            return Err(CryptoError::Number);
        }
        let block = n.bits().div_ceil(8) as usize;
        Ok(Self { n, e: BigUint::from(0x10001u32), block })
    }

    fn public(&self, input: &[u8]) -> BigUint {
        BigUint::from_bytes_be(input).modpow(&self.e, &self.n)
    }

    pub fn verify(&self, cipher: &[u8]) -> Result<Vec<u8>, CryptoError> {
        let mut out = Vec::new();
        for chunk in cipher.chunks(self.block) {
            let m = self.public(chunk).to_bytes_be();
            if m.len() != self.block - 1 || m[0] != 1 {
                return Err(CryptoError::Padding);
            }
            let zero = m.iter().skip(1).position(|&b| b == 0).ok_or(CryptoError::Padding)?;
            out.extend_from_slice(&m[zero + 2..]);
        }
        Ok(out)
    }

    pub fn encrypt(&self, msg: &[u8], rng: &mut impl Random) -> Result<Vec<u8>, CryptoError> {
        if msg.len() + 11 > self.block {
            return Err(CryptoError::TooLong);
        }
        let mut padded = vec![0u8; self.block];
        padded[1] = 2;
        let fill_end = self.block - msg.len() - 1;
        for b in &mut padded[2..fill_end] {
            let mut x = [0u8];
            while x[0] == 0 {
                rng.fill(&mut x);
            }
            *b = x[0];
        }
        padded[fill_end + 1..].copy_from_slice(msg);
        let c = self.public(&padded).to_bytes_be();
        let mut out = vec![0u8; self.block - c.len()];
        out.extend_from_slice(&c);
        Ok(out)
    }
}

pub struct DiffieHellman {
    prime: BigUint,
    generator: BigUint,
    private: BigUint,
    pub public_decimal: String,
}

impl DiffieHellman {
    pub fn new(prime: BigUint, generator: BigUint, rng: &mut impl Random) -> Result<Self, CryptoError> {
        let two = BigUint::from(2u32);
        if prime <= two || generator >= prime || generator == prime {
            return Err(CryptoError::Params);
        }
        let mut best: Option<(BigUint, String)> = None;
        for _ in 0..10 {
            let mut raw = [0u8; 30];
            rng.fill(&mut raw);
            raw.iter_mut().for_each(|b| *b = (*b as u16 * 255 / 256) as u8);
            let private = BigUint::from_bytes_be(&raw);
            let public = generator.modpow(&private, &prime).to_str_radix(10);
            let done = public.len() >= 64;
            if best.as_ref().is_none_or(|(_, p)| public.len() > p.len()) {
                best = Some((private, public));
            }
            if done {
                break;
            }
        }
        let (private, public_decimal) = best.unwrap();
        Ok(Self { prime, generator, private, public_decimal })
    }

    pub fn shared_key(&self, server_public: &BigUint) -> Result<Vec<u8>, CryptoError> {
        if *server_public < BigUint::from(2u32) {
            return Err(CryptoError::Params);
        }
        let shared = server_public.modpow(&self.private, &self.prime);
        Ok(if shared.is_zero() { vec![0] } else { shared.to_bytes_be() })
    }

    pub fn generator(&self) -> &BigUint {
        &self.generator
    }
}

pub fn parse_decimal(bytes: &[u8]) -> Result<BigUint, CryptoError> {
    let s = std::str::from_utf8(bytes).map_err(|_| CryptoError::Number)?;
    BigUint::parse_bytes(s.trim().as_bytes(), 10).ok_or(CryptoError::Number)
}

#[derive(Clone)]
pub struct Rc4 {
    s: [u8; 256],
    i: u8,
    j: u8,
}

impl Rc4 {
    pub fn new(key: &[u8]) -> Self {
        let mut s = [0u8; 256];
        s.iter_mut().enumerate().for_each(|(i, v)| *v = i as u8);
        let mut j = 0u8;
        if !key.is_empty() {
            for i in 0..256 {
                j = j.wrapping_add(s[i]).wrapping_add(key[i % key.len()]);
                s.swap(i, j as usize);
            }
        }
        Self { s, i: 0, j: 0 }
    }

    pub fn apply(&mut self, data: &mut [u8]) {
        for b in data {
            self.i = self.i.wrapping_add(1);
            self.j = self.j.wrapping_add(self.s[self.i as usize]);
            self.s.swap(self.i as usize, self.j as usize);
            let k = self.s[self.s[self.i as usize].wrapping_add(self.s[self.j as usize]) as usize];
            *b ^= k;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    pub struct Fixed(pub u8);
    impl Random for Fixed {
        fn fill(&mut self, buf: &mut [u8]) {
            for b in buf {
                self.0 = self.0.wrapping_mul(31).wrapping_add(7);
                *b = self.0;
            }
        }
    }

    #[test]
    fn rc4_known_vector() {
        let mut data = *b"Plaintext";
        Rc4::new(b"Key").apply(&mut data);
        assert_eq!(hex_encode(&data), "bbf316e8d940af0ad3");
    }

    #[test]
    fn hex_odd_length() {
        assert_eq!(hex_decode("abc").unwrap(), vec![0x0a, 0xbc]);
    }

    #[test]
    fn dh_agreement() {
        let p = BigUint::parse_bytes(b"115792089237316195423570985008687907853269984665640564039457584007913129639747", 10).unwrap();
        let g = BigUint::from(5u32);
        let a = DiffieHellman::new(p.clone(), g.clone(), &mut Fixed(1)).unwrap();
        let b = DiffieHellman::new(p, g, &mut Fixed(9)).unwrap();
        let pa = BigUint::parse_bytes(a.public_decimal.as_bytes(), 10).unwrap();
        let pb = BigUint::parse_bytes(b.public_decimal.as_bytes(), 10).unwrap();
        assert_eq!(a.shared_key(&pb).unwrap(), b.shared_key(&pa).unwrap());
    }
}
