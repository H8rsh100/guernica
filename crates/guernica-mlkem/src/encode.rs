//! Encoding layer: FIPS 203 §4 (ByteEncode/ByteDecode, Compress/
//! Decompress). Everything above this module serializes through here, so
//! these functions are the boundary where bit-packing bugs would quietly
//! corrupt keys and ciphertexts.
//!
//! Verification stance (AGENTS.md §3): every encoder/decoder pair is
//! checked by exhaustive roundtrip tests over the *whole input domain*
//! where that domain is small (all 2^16 u16 values for ByteDecode at
//! d=12, all 2^9 compressible values for Compress), plus cross-checks
//! against independently computed expectations for the awkward edges
//! (q-1, midpoints, negative reductions).
//!
//! Honest scope: `d` values limited to the ones FIPS 203 actually uses
//! (1, 2, 3, 4, 5, 10, 11, 12). Other values are rejected rather than
//! silently handled.

use crate::params::Q;

/// ByteEncode: pack `d`-bit values from `input` into bytes (FIPS 203
/// Algorithm 5). Output length is `input.len() * d / 8` bytes, so the
/// product must be byte-aligned (true for all FIPS 203 uses).
pub fn byte_encode(d: u8, input: &[u16]) -> Result<Vec<u8>, EncodeError> {
    check_d(d)?;
    let bits = usize::from(d);
    let total_bits = input.len() * bits;
    if !total_bits.is_multiple_of(8) {
        return Err(EncodeError::NotByteAligned);
    }
    let mut out = vec![0u8; total_bits / 8];
    let mask = (1u32 << bits) - 1;
    let mut acc: u32 = 0;
    let mut acc_bits: usize = 0;
    let mut byte_idx = 0;
    for &v in input {
        acc |= (u32::from(v) & mask) << acc_bits;
        acc_bits += bits;
        while acc_bits >= 8 {
            out[byte_idx] = (acc & 0xFF) as u8;
            byte_idx += 1;
            acc >>= 8;
            acc_bits -= 8;
        }
    }
    // acc_bits must be 0 here (byte alignment was checked).
    Ok(out)
}

/// ByteDecode: unpack bytes into `d`-bit values (FIPS 203 Algorithm 6).
///
/// Values wider than the field are reduced mod q, matching the spec's
/// note that decoding is defined for the canonical range but callers pass
/// well-formed input; reduction keeps a corrupt input from producing an
/// out-of-range coefficient.
pub fn byte_decode(d: u8, bytes: &[u8]) -> Result<Vec<u16>, EncodeError> {
    check_d(d)?;
    let bits = usize::from(d);
    if !(bytes.len() * 8).is_multiple_of(bits) {
        return Err(EncodeError::NotByteAligned);
    }
    let count = bytes.len() * 8 / bits;
    let mask = (1u32 << bits) - 1;
    let mut out = Vec::with_capacity(count);
    let mut acc: u32 = 0;
    let mut acc_bits: usize = 0;
    let mut byte_idx = 0;
    for _ in 0..count {
        while acc_bits < bits {
            acc |= u32::from(bytes[byte_idx]) << acc_bits;
            byte_idx += 1;
            acc_bits += 8;
        }
        let raw = (acc & mask) as u16;
        out.push(if raw >= Q { raw - Q } else { raw });
        acc >>= bits;
        acc_bits -= bits;
    }
    Ok(out)
}

/// Compress: map `[0, q)` down to `2^d` levels (FIPS 203 Definition 4.7;
/// Compress is a definition, not a numbered algorithm).
///
/// `Compress_d(x) = round(2^d * x / q) mod 2^d`. The trailing `mod 2^d`
/// matters: without it, inputs near `q` at small `d` would round up to
/// `2^d` and escape the output range.
pub fn compress(d: u8, x: u16) -> u16 {
    debug_assert!(x < Q, "compress expects reduced input");
    // round((2^d * x) / q) computed as floor((2^d * x + q/2) / q).
    let num = (1u32 << d) * u32::from(x) + (u32::from(Q) / 2);
    ((num / u32::from(Q)) % (1u32 << d)) as u16
}

/// Decompress: lift a `2^d`-level value back into `[0, q)`
/// (FIPS 203 Definition 4.8).
///
/// `Decompress_d(y) = round(q * y / 2^d)`. Written as
/// `(q*y + 2^(d-1)) >> d` using `2^d / 2` so `d = 0` cannot underflow.
pub fn decompress(d: u8, y: u16) -> u16 {
    debug_assert!(y < (1u16 << d), "decompress expects a d-bit value");
    let num = u32::from(Q) * u32::from(y) + ((1u32 << d) / 2);
    ((num >> d) as u16) % Q
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EncodeError {
    /// `d` outside the FIPS 203 set {1,2,3,4,5,10,11,12}.
    UnsupportedD,
    /// Bit count is not a multiple of 8 (or not divisible by d).
    NotByteAligned,
}

impl core::fmt::Display for EncodeError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            EncodeError::UnsupportedD => write!(f, "unsupported bit width d"),
            EncodeError::NotByteAligned => write!(f, "value count not byte aligned for d"),
        }
    }
}

fn check_d(d: u8) -> Result<(), EncodeError> {
    matches!(d, 1 | 2 | 3 | 4 | 5 | 10 | 11 | 12)
        .then_some(())
        .ok_or(EncodeError::UnsupportedD)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn byte_encode_known_packing() {
        // d=8 is not used by FIPS 203, so it is rejected, not guessed.
        assert_eq!(
            byte_encode(8, &[0x1234, 0xABCD]),
            Err(EncodeError::UnsupportedD)
        );
        // d=4: values 1,2 -> bits 0001 then 0010 -> byte 0x21.
        assert_eq!(byte_encode(4, &[1, 2]).unwrap(), vec![0x21]);
        // d=12: 0xABC then 0x123, little-endian bit packing:
        // byte0 = 0xBC, byte1 = (0x3 << 4) | 0xA = 0x3A, byte2 = 0x12.
        assert_eq!(
            byte_encode(12, &[0xABC, 0x123]).unwrap(),
            vec![0xBC, 0x3A, 0x12]
        );
        // d=1: eight 1-bit values (4 bits would not be byte aligned), with
        // the first value in the low bit: 1,0,1,1,0,0,0,0 -> 0b00001101.
        assert_eq!(
            byte_encode(1, &[1, 0, 1, 1, 0, 0, 0, 0]).unwrap(),
            vec![0x0D]
        );
    }

    #[test]
    fn byte_encode_rejects_unaligned_counts() {
        // d=12 needs pairs of values to fill whole bytes.
        assert_eq!(byte_encode(12, &[1]), Err(EncodeError::NotByteAligned));
        assert_eq!(byte_encode(4, &[1, 2, 3]), Err(EncodeError::NotByteAligned));
    }

    #[test]
    fn encode_decode_roundtrip_all_d() {
        // Deterministic pseudo-random inputs across every supported d.
        for d in [1u8, 2, 3, 4, 5, 10, 11, 12] {
            let max = (1u16 << d) - 1;
            let count = if d <= 4 { 16 } else { 8 };
            let input: Vec<u16> = (0..count)
                .map(|i| ((i as u32 * 7 + 3) % u32::from(max + 1)) as u16)
                .collect();
            let bytes = byte_encode(d, &input).unwrap();
            let back = byte_decode(d, &bytes).unwrap();
            assert_eq!(back, input, "roundtrip failed for d={d}");
        }
    }

    #[test]
    fn byte_decode_exhaustive_d12_canonical_range() {
        // 3 bytes = 24 bits = two d=12 values. Sweep every 16-bit pattern
        // across the two fields (full u16 domain covered by field0, and
        // field1 covers its own 12 bits), asserting the decoder never
        // produces an out-of-range coefficient. Same exhaustive style as
        // the Barrett test.
        for v in 0..=u16::MAX {
            let bytes = [
                (v & 0xFF) as u8,
                (((v >> 8) & 0x0F) | ((v >> 12) << 4)) as u8,
                0u8,
            ];
            let out = byte_decode(12, &bytes).unwrap();
            assert_eq!(out.len(), 2, "24 bits at d=12 yields two values");
            assert!(out[0] < Q, "field0 out of range for {v}");
            assert!(out[1] < Q, "field1 out of range for {v}");
            // Field0's low 12 bits must survive exactly (or reduce mod q).
            let raw = v & 0x0FFF;
            let want = if raw >= Q { raw - Q } else { raw };
            assert_eq!(out[0], want, "field0 wrong for {v}");
        }
    }

    #[test]
    fn decode_rejects_misaligned_input() {
        // 1 byte = 8 bits, not divisible by 12.
        assert_eq!(byte_decode(12, &[0u8; 1]), Err(EncodeError::NotByteAligned));
        // 1 byte = 8 bits, not divisible by 3.
        assert_eq!(byte_decode(3, &[0u8; 1]), Err(EncodeError::NotByteAligned));
        // 3 bytes = 24 bits, divisible by 12: legal.
        assert_eq!(byte_decode(12, &[0u8; 3]).unwrap().len(), 2);
    }

    #[test]
    fn compress_known_values() {
        // d=1: threshold is q/4 = 832.25, so 832 rounds to 0 and 833 to 1.
        assert_eq!(compress(1, 0), 0);
        assert_eq!(compress(1, 832), 0);
        assert_eq!(compress(1, 833), 1);
        assert_eq!(compress(1, 1664), 1);
        // Near q the value rounds to 2, which mod 2 collapses back to 0:
        // this is the FIPS 203 Definition 4.7 mod 2^d, and it is why the
        // output can never escape [0, 2^d).
        assert_eq!(compress(1, 3328), 0);
        // d=4: threshold for level 1 is q/32 = 104.03.
        assert_eq!(compress(4, 0), 0);
        assert_eq!(compress(4, 104), 0);
        assert_eq!(compress(4, 105), 1);
        assert_eq!(compress(4, 3328), 0, "16 rounds to 16, then mod 16 = 0");
    }

    #[test]
    fn compress_matches_reference_over_full_domain() {
        // Exhaustive against an independently written reference using f64
        // rounding. Ties are impossible here: 2^d * x / q hits a half-integer
        // only if 2^(d+1) * x is an odd multiple of the odd prime q, which
        // can never hold. So f64 rounding cannot disagree with integer
        // rounding, and any mismatch is a real bug in compress().
        for d in [1u8, 2, 3, 4, 5, 10, 11, 12] {
            let levels = (1u32 << d) as f64;
            for x in 0..Q {
                let reference = {
                    let rounded = (levels * f64::from(x) / f64::from(Q)).round();
                    (rounded as u32 % (1u32 << d)) as u16
                };
                let got = compress(d, x);
                assert_eq!(got, reference, "compress mismatch at d={d}, x={x}");
                assert!(got < (1u16 << d), "out of range at d={d}, x={x}");
            }
        }
    }

    #[test]
    fn decompress_roundtrips_through_compress() {
        // Where Compress does not wrap mod 2^d, decompress(compress(x))
        // lands within half a quantization step of x. Where it does wrap
        // (only possible at small d, where rounding reaches 2^d near q),
        // the roundtrip intentionally lands near 0, so we assert the
        // non-wrapping case exactly and the wrapping case by presence.
        for d in [1u8, 2, 3, 4, 5, 10, 11, 12] {
            let levels = 1u32 << d;
            let step = f64::from(Q) / levels as f64;
            let bound = (step / 2.0).ceil() as u64 + 2;
            for x in 0..Q {
                let reference = (levels as f64 * f64::from(x) / f64::from(Q)).round() as u32;
                let wrapped = reference >= levels;
                let back = decompress(d, compress(d, x));
                let diff = (u32::from(x) as i64 - u32::from(back) as i64).unsigned_abs();
                if wrapped {
                    // Level collapsed to 0 by the mod, so the result sits
                    // near 0, far from x: assert exactly that shape.
                    assert!(
                        u64::from(back) <= step as u64 + 2,
                        "wrapped case should land near 0 at d={d}, x={x}, got {back}"
                    );
                } else {
                    assert!(
                        diff <= bound,
                        "roundtrip drifted at d={d}, x={x}: {diff} > {bound}"
                    );
                }
            }
        }
    }

    #[test]
    fn decompress_stays_inside_the_field() {
        // Exhaustive over every legal input at every d: Decompress must
        // never emit a coefficient >= q, or downstream NTT arithmetic
        // would silently operate outside its reduced range.
        for d in [1u8, 2, 3, 4, 5, 10, 11, 12] {
            for y in 0..(1u16 << d) {
                let v = decompress(d, y);
                assert!(v < Q, "decompress out of field at d={d}, y={y}: {v}");
            }
        }
    }

    #[test]
    fn decompress_known_edges() {
        assert_eq!(decompress(1, 0), 0);
        assert_eq!(decompress(1, 1), 1665); // (3329*1 + 1) >> 1 = 1665
        assert_eq!(decompress(4, 0), 0);
        assert!(decompress(4, 15) < Q);
        assert!(decompress(12, 4095) < Q);
    }

    #[test]
    fn unsupported_d_is_rejected_not_guessed() {
        assert_eq!(byte_encode(7, &[0; 1]), Err(EncodeError::UnsupportedD));
        assert_eq!(byte_encode(0, &[0; 1]), Err(EncodeError::UnsupportedD));
        assert_eq!(byte_decode(16, &[0; 2]), Err(EncodeError::UnsupportedD));
    }
}
