//! Constant-time primitives: the only sanctioned way to branch on secrets.
//!
//! These are the building blocks every secret-dependent decision in
//! `guernica-mlkem` must use (AGENTS.md §2.2). They are deliberately tiny
//! so they can be checked by reading and by Kani.

/// Constant-time equality over byte slices.
///
/// Returns 0xFF when equal, 0x00 otherwise. The accumulator is XOR-based
/// and has no data-dependent early exit, so the work done does not depend
/// on where the first difference is.
///
/// Lengths differing is *not* secret information (it is visible from the
/// ciphertext size), so an early return there is acceptable.
pub fn ct_eq(a: &[u8], b: &[u8]) -> u8 {
    if a.len() != b.len() {
        return 0;
    }
    let mut diff: u8 = 0;
    for i in 0..a.len() {
        diff |= a[i] ^ b[i];
    }
    // Branchless map: diff == 0 -> 0xFF, diff != 0 -> 0x00.
    // If diff != 0, then diff | wrapping_neg(diff) has its high bit set.
    let nonzero = (diff | diff.wrapping_neg()) >> 7; // 1 if different, 0 if equal
    0u8.wrapping_sub(nonzero ^ 1) // 0xFF when equal, 0x00 when different
}

/// Constant-time select: returns `b` when `cond` is 0xFF, `a` otherwise.
///
/// `cond` must be a masked byte (0x00 or 0xFF). No branches, no table lookups.
pub fn ct_select(cond: u8, a: u8, b: u8) -> u8 {
    // mask = 0x00 when cond == 0, 0xFF when cond == 0xFF.
    let mask = 0u8.wrapping_sub(cond & 1);
    (a & !mask) | (b & mask)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ct_eq_detects_difference() {
        assert_eq!(ct_eq(b"abc", b"abc"), 0xFF);
        assert_eq!(ct_eq(b"abc", b"abd"), 0x00);
        assert_eq!(ct_eq(b"abc", b"ab"), 0x00, "length mismatch");
    }

    #[test]
    fn ct_eq_empty_slices() {
        assert_eq!(ct_eq(b"", b""), 0xFF);
    }

    #[test]
    fn ct_select_picks_correctly() {
        assert_eq!(ct_select(0xFF, 1, 2), 2);
        assert_eq!(ct_select(0x00, 1, 2), 1);
    }

    #[test]
    fn ct_select_works_for_all_byte_pairs() {
        // Exhaustive over a small grid: cheap, and catches mask bugs.
        for cond in [0u8, 0xFF, 0x01, 0x7F] {
            for a in 0..=255u8 {
                for b in [0u8, 1, 128, 255] {
                    let expected = if cond & 1 == 1 { b } else { a };
                    assert_eq!(ct_select(cond, a, b), expected, "cond={cond} a={a} b={b}");
                }
            }
        }
    }
}
