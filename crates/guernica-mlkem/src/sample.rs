//! Centered binomial distribution (CBD) sampling: FIPS 203 §8.4.
//!
//! Given `64 * eta` bytes of uniformly random input, produce 256 noise
//! coefficients. Each coefficient consumes `2 * eta` bits of the stream
//! and returns `(#first eta bits) - (#next eta bits)`, so every value lies
//! in `[-eta, +eta]`.
//!
//! Honest scope (read this): this is the *distribution* only. The PRF that
//! generates the input bytes (SHAKE256 keyed by s and r) lands in a later
//! commit, together with the FIPS 203 sample-by-rejection routine for
//! `SampleNTT`. Keeping the bit-level function separate lets the tests
//! check it against hand-computed bit vectors, which is the only way to be
//! sure the bit order convention is right.
//!
//! Bit order convention (stated, not assumed): bit `i` of the stream is
//! `(bytes[i / 8] >> (i % 8)) & 1`, i.e. least significant bit first
//! within each byte.

use crate::params::Q;

/// Sample error: input too short for the requested eta.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SampleError;

impl core::fmt::Display for SampleError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "sample input too short for eta")
    }
}

/// Bytes required for one CBD draw at this eta: `64 * eta`.
pub fn bytes_needed(eta: u8) -> usize {
    64 * usize::from(eta)
}

/// Draw 256 signed noise coefficients in `[-eta, +eta]` from `bytes`.
///
/// Fails (returns `Err`) when `bytes` is shorter than `64 * eta`, so a
/// truncated PRF output can never silently produce weaker noise.
pub fn cbd(eta: u8, bytes: &[u8]) -> Result<[i16; 256], SampleError> {
    if eta == 0 || eta > 4 {
        return Err(SampleError); // FIPS 203 uses eta in {2, 3} only.
    }
    let need = bytes_needed(eta);
    if bytes.len() < need {
        return Err(SampleError);
    }
    let eta_usize = usize::from(eta);
    let mut out = [0i16; 256];
    for (i, coeff) in out.iter_mut().enumerate() {
        let base = i * 2 * eta_usize;
        let mut d: i16 = 0;
        for b in 0..eta_usize {
            d += bit(bytes, base + b) as i16;
        }
        for b in eta_usize..2 * eta_usize {
            d -= bit(bytes, base + b) as i16;
        }
        *coeff = d;
    }
    Ok(out)
}

/// Convert signed CBD noise to a polynomial coefficient reduced mod `q`
/// (negative values become `q - |d|`).
pub fn to_mod_q(d: i16) -> u16 {
    debug_assert!((-4..=4).contains(&d), "CBD output outside plausible range");
    let v = i32::from(d).rem_euclid(i32::from(Q));
    v as u16
}

#[inline]
fn bit(bytes: &[u8], i: usize) -> u8 {
    (bytes[i / 8] >> (i % 8)) & 1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_zero_bytes_give_zero_noise() {
        let bytes = [0u8; 64 * 3];
        for eta in [2u8, 3] {
            let d = cbd(eta, &bytes).unwrap();
            assert!(d.iter().all(|&c| c == 0), "eta={eta} zero input");
        }
    }

    #[test]
    fn all_one_bytes_give_zero_noise() {
        // Every coefficient sees eta ones then eta ones: difference is 0.
        let bytes = [0xFFu8; 64 * 4];
        for eta in [2u8, 3] {
            let d = cbd(eta, &bytes).unwrap();
            assert!(d.iter().all(|&c| c == 0), "eta={eta} ones input");
        }
    }

    #[test]
    fn hand_computed_single_bit_vector() {
        // byte 0 = 0b0000_0001, rest zero. LSB-first: only bit 0 is set.
        // eta=2: coeff 0 consumes bits 0..4 -> d = 1 - 0 = 1.
        //        coeff 1 consumes bits 4..8 -> 0.
        let mut bytes = [0u8; 64 * 2];
        bytes[0] = 0b0000_0001;
        let d = cbd(2, &bytes).unwrap();
        assert_eq!(d[0], 1);
        assert_eq!(d[1], 0);
        assert!(d[2..].iter().all(|&c| c == 0));

        // byte 0 = 0b0000_0100 -> bit 2 set. eta=2: coeff 0 consumes
        // bits 0..4, so bit 2 lands in the *second* half: d = 0 - 1 = -1.
        let mut bytes = [0u8; 64 * 2];
        bytes[0] = 0b0000_0100;
        let d = cbd(2, &bytes).unwrap();
        assert_eq!(d[0], -1, "bit 2 cancels into the negative half");
        assert!(d[1..].iter().all(|&c| c == 0));
    }

    #[test]
    fn hand_computed_eta3_vector() {
        // eta=3: coeff 0 takes bits 0..6, coeff 1 takes bits 6..12.
        // byte 0 = 0b0010_1101 -> bits (lsb first): 1,0,1,1,0,1,0,0
        // coeff 0 first half: bits 0,1,2 = 1+0+1 = 2
        // coeff 0 second half: bits 3,4,5 = 1+0+1 = 2 -> d = 0
        // coeff 1 first half: bits 6,7 + bit 8 = 0+0+0 = 0 -> d = 0
        let mut bytes = [0u8; 64 * 3];
        bytes[0] = 0b0010_1101;
        let d = cbd(3, &bytes).unwrap();
        assert_eq!(d[0], 0);
        assert_eq!(d[1], 0);
    }

    #[test]
    fn outputs_stay_in_range() {
        // Patterned input: byte 0 = 0b0000_0011 sets only bits 0 and 1,
        // which is the maximum positive draw (+2) for eta=2 and eta=3.
        for eta in [2u8, 3] {
            let mut bytes = vec![0u8; bytes_needed(eta)];
            bytes[0] = 0b0000_0011;
            let d = cbd(eta, &bytes).unwrap();
            assert!(
                d.iter()
                    .all(|&c| (-i16::from(eta)..=i16::from(eta)).contains(&c)),
                "eta={eta} out of range"
            );
            assert_eq!(d[0], 2, "eta={eta} top two bits are +2");
            assert!(
                d[1..].iter().all(|&c| c == 0),
                "eta={eta} rest of pattern is zero"
            );
        }
    }

    #[test]
    fn long_one_run_cancels_but_stays_in_range() {
        // All-ones input: every coefficient sees eta ones then eta ones.
        let bytes = [0xFFu8; 64 * 4];
        for eta in [2u8, 3] {
            let d = cbd(eta, &bytes).unwrap();
            assert!(
                d.iter()
                    .all(|&c| (-i16::from(eta)..=i16::from(eta)).contains(&c)),
                "eta={eta} out of range"
            );
            assert!(d.iter().all(|&c| c == 0), "eta={eta} ones cancel");
        }
    }

    #[test]
    fn short_input_is_an_error_not_a_guess() {
        let bytes = [0u8; 63 * 2];
        assert_eq!(cbd(2, &bytes), Err(SampleError));
        assert_eq!(cbd(0, &[0u8; 8]), Err(SampleError));
        assert_eq!(cbd(5, &[0u8; 640]), Err(SampleError));
    }

    #[test]
    fn reduction_maps_negatives_into_field() {
        assert_eq!(to_mod_q(0), 0);
        assert_eq!(to_mod_q(1), 1);
        assert_eq!(to_mod_q(-1), Q - 1);
        assert_eq!(to_mod_q(-2), Q - 2);
        assert_eq!(to_mod_q(3), 3);
    }

    #[test]
    fn bytes_needed_matches_fips() {
        assert_eq!(bytes_needed(2), 128);
        assert_eq!(bytes_needed(3), 192);
    }
}
