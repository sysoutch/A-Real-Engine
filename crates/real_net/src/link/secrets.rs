//! What a relay wants for a login. It is old and weak as encryption goes, but
//! the connection between the players has its own, which the relay cannot read.

use aws_lc_rs::hmac;

pub const SIGNATURE: usize = 20;

/// HMAC with SHA-1 over all parts after each other.
pub fn sign(key: &[u8], parts: &[&[u8]]) -> [u8; SIGNATURE] {
    let key = hmac::Key::new(hmac::HMAC_SHA1_FOR_LEGACY_USE_ONLY, key);
    let mut context = hmac::Context::with_key(&key);
    parts.iter().for_each(|part| context.update(part));
    let mut signature = [0; SIGNATURE];
    signature.copy_from_slice(context.sign().as_ref());
    signature
}

/// The key for everything that is asked with a login. (RFC 8489, 9.2.2)
pub fn login_key(user: &str, realm: &str, password: &str) -> [u8; 16] {
    md5(format!("{user}:{realm}:{password}").as_bytes())
}

const BLOCK: usize = 64;
const TURNS: [[u32; 4]; 4] = [
    [7, 12, 17, 22],
    [5, 9, 14, 20],
    [4, 11, 16, 23],
    [6, 10, 15, 21],
];

/// MD5 (RFC 1321), which only relays still want.
fn md5(data: &[u8]) -> [u8; 16] {
    let mut text = data.to_vec();
    text.push(0x80);
    while text.len() % BLOCK != BLOCK - 8 {
        text.push(0);
    }
    text.extend((data.len() as u64 * 8).to_le_bytes());
    let mut state = [0x6745_2301u32, 0xefcd_ab89, 0x98ba_dcfe, 0x1032_5476];
    for block in text.as_chunks::<BLOCK>().0 {
        let word = |at: usize| {
            let bytes = &block[at * 4..at * 4 + 4];
            u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])
        };
        let [mut a, mut b, mut c, mut d] = state;
        for step in 0..BLOCK {
            let (mixed, at) = match step / 16 {
                0 => ((b & c) | (!b & d), step),
                1 => ((d & b) | (!d & c), (5 * step + 1) % 16),
                2 => (b ^ c ^ d, (3 * step + 5) % 16),
                _ => (c ^ (b | !d), (7 * step) % 16),
            };
            let constant = (((step + 1) as f64).sin().abs() * 2f64.powi(32)) as u32;
            let sum = a
                .wrapping_add(mixed)
                .wrapping_add(constant)
                .wrapping_add(word(at));
            let turned = sum.rotate_left(TURNS[step / 16][step % 4]);
            (a, d, c, b) = (d, c, b, b.wrapping_add(turned));
        }
        for (old, new) in state.iter_mut().zip([a, b, c, d]) {
            *old = old.wrapping_add(new);
        }
    }
    let mut sum = [0; 16];
    for (place, word) in sum.as_chunks_mut::<4>().0.iter_mut().zip(state) {
        place.copy_from_slice(&word.to_le_bytes());
    }
    sum
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|byte| format!("{byte:02x}")).collect()
    }

    /// The examples of RFC 1321, RFC 5769 and RFC 2202.
    #[test]
    fn they_are_what_others_get() {
        assert_eq!(hex(&md5(b"")), "d41d8cd98f00b204e9800998ecf8427e");
        assert_eq!(
            hex(&md5(b"message digest")),
            "f96b697d7cb7938d525a2f31aaf161d0"
        );
        let long = "1234567890".repeat(8);
        assert_eq!(
            hex(&md5(long.as_bytes())),
            "57edf4a22be3c955ac49da2e2107b67a"
        );
        let signature = sign(b"Jefe", &[b"what do ya want ", b"for nothing?"]);
        assert_eq!(hex(&signature), "effcdf6ae5eb2fa2d27416d5f184df9c259a7c79");
    }
}
