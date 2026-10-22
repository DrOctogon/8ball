//! Philox4x32-10 counter-based RNG (Salmon et al., "Parallel Random Numbers: As Easy as 1, 2, 3", SC'11).
//!
//! A draw is a pure function of (seed, stream, index, sub), so results do not depend on
//! thread count, block size or evaluation order (ADR-0005).

const M0: u32 = 0xD251_1F53;
const M1: u32 = 0xCD9E_8D57;
const W0: u32 = 0x9E37_79B9;
const W1: u32 = 0xBB67_AE85;

#[inline]
fn mulhilo(a: u32, b: u32) -> (u32, u32) {
    let p = u64::from(a) * u64::from(b);
    ((p >> 32) as u32, p as u32)
}

/// Raw Philox4x32-10 block function.
#[inline]
pub fn philox4x32_10(mut ctr: [u32; 4], mut key: [u32; 2]) -> [u32; 4] {
    for round in 0..10 {
        if round > 0 {
            key[0] = key[0].wrapping_add(W0);
            key[1] = key[1].wrapping_add(W1);
        }
        let (hi0, lo0) = mulhilo(M0, ctr[0]);
        let (hi1, lo1) = mulhilo(M1, ctr[2]);
        ctr = [hi1 ^ ctr[1] ^ key[0], lo1, hi0 ^ ctr[3] ^ key[1], lo0];
    }
    ctr
}

/// SplitMix64 finalizer; used to derive keys.
#[inline]
pub fn mix64(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// Stable 64-bit FNV-1a hash. Used to turn names (e.g. assumption ids) into stream ids;
/// must never change, or old receipts stop replaying.
pub fn stream_id(name: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in name.as_bytes() {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

/// An independent random stream: a Philox key derived from (seed, stream).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stream {
    key: [u32; 2],
}

impl Stream {
    pub fn new(seed: u64, stream: u64) -> Self {
        let k = mix64(seed ^ mix64(stream));
        Stream {
            key: [k as u32, (k >> 32) as u32],
        }
    }

    /// Four raw 32-bit words for (index, sub).
    #[inline]
    pub fn words(&self, index: u64, sub: u32) -> [u32; 4] {
        philox4x32_10([index as u32, (index >> 32) as u32, sub, 0], self.key)
    }

    /// A uniform in the open interval (0, 1) with 52 bits of resolution.
    #[inline]
    pub fn uniform(&self, index: u64, sub: u32) -> f64 {
        let w = self.words(index, sub);
        to_open_unit((u64::from(w[0]) << 32) | u64::from(w[1]))
    }

    /// A raw 64-bit value (for permutation keys).
    #[inline]
    pub fn u64(&self, index: u64, sub: u32) -> u64 {
        let w = self.words(index, sub);
        (u64::from(w[2]) << 32) | u64::from(w[3])
    }
}

/// Map 64 random bits to (0, 1): top 52 bits, offset by half a step so 0 and 1 are impossible.
/// (With 53 bits the largest value, 1 − 2^-54, would round to exactly 1.0.)
#[inline]
pub fn to_open_unit(bits: u64) -> f64 {
    ((bits >> 12) as f64 + 0.5) * (1.0 / 4_503_599_627_370_496.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    // Known-answer tests from Random123 (kat_vectors, philox4x32_10).
    #[test]
    fn known_answers() {
        assert_eq!(
            philox4x32_10([0; 4], [0; 2]),
            [0x6627e8d5, 0xe169c58d, 0xbc57ac4c, 0x9b00dbd8]
        );
        assert_eq!(
            philox4x32_10([u32::MAX; 4], [u32::MAX; 2]),
            [0x408f276d, 0x41c83b0e, 0xa20bc7c6, 0x6d5451fd]
        );
        assert_eq!(
            philox4x32_10(
                [0x243f6a88, 0x85a308d3, 0x13198a2e, 0x03707344],
                [0xa4093822, 0x299f31d0]
            ),
            [0xd16cfe09, 0x94fdcceb, 0x5001e420, 0x24126ea1]
        );
    }

    #[test]
    fn uniforms_are_open_and_well_spread() {
        let s = Stream::new(42, stream_id("x"));
        let n = 200_000;
        let mut sum = 0.0;
        let mut buckets = [0u32; 10];
        for i in 0..n {
            let u = s.uniform(i, 0);
            assert!(u > 0.0 && u < 1.0);
            sum += u;
            buckets[(u * 10.0) as usize] += 1;
        }
        assert!((sum / n as f64 - 0.5).abs() < 0.003);
        for b in buckets {
            assert!((f64::from(b) / n as f64 - 0.1).abs() < 0.003, "{buckets:?}");
        }
        assert!(to_open_unit(0) > 0.0 && to_open_unit(u64::MAX) < 1.0);
    }

    #[test]
    fn streams_differ() {
        let a = Stream::new(1, stream_id("a"));
        let b = Stream::new(1, stream_id("b"));
        let c = Stream::new(2, stream_id("a"));
        assert_ne!(a.uniform(0, 0), b.uniform(0, 0));
        assert_ne!(a.uniform(0, 0), c.uniform(0, 0));
    }

    #[test]
    fn stream_ids_are_pinned() {
        // FNV-1a reference values; changing stream_id breaks replay of old receipts.
        assert_eq!(stream_id(""), 0xcbf2_9ce4_8422_2325);
        assert_eq!(stream_id("a"), 0xaf63_dc4c_8601_ec8c);
    }
}
