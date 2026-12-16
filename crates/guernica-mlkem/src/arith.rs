//! Modular arithmetic for q = 3329 (AGENTS.md §2.4: hostile territory).
//!
//! Barrett reduction here is verified by **exhaustive testing over its
//! entire u16 input domain** (65,536 cases) rather than spot checks, and
//! the fixup is a fixed-iteration branchless select so the operation count
//! does not depend on the value.
//!
//! Honest limits (stated in docs/THREAT-MODEL.md §5):
//! - `mul_mod` uses `/` on u32: correct, not constant-time. Montgomery
//!   multiplication lands before any KEM claim is made.
//! - Barret's fixup count is fixed (2 iterations), proven sufficient for
//!   the u16 domain in the exhaustive test.

use crate::params::Q;

/// Barrett constant: `ceil(2^26 / q) = 20159` for q = 3329.
const BARRETT_MU: u32 = 20159;

/// Barrett-reduce `a` into `[0, Q)`.
///
/// Input domain: any `u16`. `a * BARRETT_MU` fits in `u32` (max ~1.32e9),
/// and `t * Q <= a` holds throughout that domain, so no intermediate
/// overflow or underflow is possible.
pub fn barrett_reduce(a: u16) -> u16 {
    let t = (u32::from(a) * BARRETT_MU) >> 26;
    let r = (u32::from(a) - t * u32::from(Q)) as u16;
    // Post-Barrett: r in [0, Q] for this domain. One conditional subtract
    // lands in [0, Q); the second is a proven-unreachable safety net,
    // kept at fixed count for value-independent work.
    fixup(r)
}

/// Fixed-iteration branchless subtract: r -> r mod Q for r <= Q.
fn fixup(r: u16) -> u16 {
    let mut out = r;
    for _ in 0..2 {
        let diff = out.wrapping_sub(Q);
        // out >= Q (both < 2^15) iff no borrow iff diff's high bit is 0.
        let ge_bit = (diff >> 15) ^ 1; // 1 when out >= Q, else 0
        let ge_mask = 0u16.wrapping_sub(ge_bit); // 0xFFFF or 0x0000
        out = (diff & ge_mask) | (out & !ge_mask);
    }
    out
}

/// `(a + b) mod Q` for inputs below 2Q (safe for reduced operands).
pub fn add_mod(a: u16, b: u16) -> u16 {
    let s = a + b; // caller contract: a, b < Q => s < 2Q < u16
    let diff = s.wrapping_sub(Q);
    let ge_bit = (diff >> 15) ^ 1;
    let ge_mask = 0u16.wrapping_sub(ge_bit);
    (diff & ge_mask) | (s & !ge_mask)
}

/// `(a - b) mod Q` for reduced inputs (`a, b < Q`).
pub fn sub_mod(a: u16, b: u16) -> u16 {
    let d = a.wrapping_sub(b);
    let borrow_bit = d >> 15; // 1 when a < b
    let borrow_mask = 0u16.wrapping_sub(borrow_bit);
    d.wrapping_add(borrow_mask & Q)
}

/// `(a * b) mod Q`. Correct, not constant-time (uses `/`).
/// Inputs should be reduced (`< Q`); product fits `u32` for any u16 pair.
pub fn mul_mod(a: u16, b: u16) -> u16 {
    ((u32::from(a) * u32::from(b)) % u32::from(Q)) as u16
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn barrett_exhaustive_over_full_u16_domain() {
        // The whole domain, every single input: this is the oracle.
        for a in 0..=u16::MAX {
            let expected = (u32::from(a) % u32::from(Q)) as u16;
            assert_eq!(barrett_reduce(a), expected, "barrett wrong for input {a}");
        }
    }

    #[test]
    fn add_sub_mul_match_reference() {
        for a in [0u16, 1, 100, 3328, 3329] {
            for b in [0u16, 1, 100, 3328, 3329] {
                if a < Q && b < Q {
                    let sum = (u32::from(a) + u32::from(b)) % u32::from(Q);
                    let dif = (u32::from(a) + u32::from(Q) - u32::from(b)) % u32::from(Q);
                    assert_eq!(add_mod(a, b), sum as u16, "add {a} {b}");
                    assert_eq!(sub_mod(a, b), dif as u16, "sub {a} {b}");
                    assert_eq!(
                        mul_mod(a, b),
                        ((u32::from(a) * u32::from(b)) % 3329) as u16,
                        "mul"
                    );
                }
            }
        }
    }

    #[test]
    fn edge_cases_are_exact() {
        assert_eq!(barrett_reduce(0), 0);
        assert_eq!(barrett_reduce(Q - 1), Q - 1);
        assert_eq!(barrett_reduce(Q), 0);
        assert_eq!(barrett_reduce(Q + 1), 1);
        assert_eq!(barrett_reduce(u16::MAX), (65535u32 % 3329) as u16);
        assert_eq!(add_mod(Q - 1, 1), 0);
        assert_eq!(sub_mod(0, 1), Q - 1);
        assert_eq!(mul_mod(Q - 1, Q - 1), 1);
    }
}
