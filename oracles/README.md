# Oracle Catalog

The heart of AGENTS.md §1: **agents generate, oracles judge.** An oracle is a
hard, mechanical pass/fail signal. No claim of correctness may rest on an
agent's reasoning.

## Rules

1. An oracle failure means the work is not done.
2. Never weaken, skip, or delete an oracle to make CI green.
3. Changing an oracle requires human approval + written justification in the PR.
4. An oracle that cannot run is reported as NOT RUN, never as pass.

## The set

| Oracle | Proves | Status | CI gate |
|---|---|---|---|
| Unit tests | Logic and edge cases of scoring/inference | Wired | Blocking |
| rustfmt | Style uniformity (no drift, no surprise diffs) | Wired | Blocking |
| clippy `-D warnings` | Lint hygiene, `unsafe_code` denied | Wired | Blocking |
| NIST KATs (FIPS 203) | ML-KEM conformance, byte for byte | Spec-derived vectors wired (Appendix A table, Python Algorithms 9-12); NIST's official vectors still owed | Blocking, will add |
| Kani | Bounded proofs: no overflow, error bounds | Planned (Phase 3) | Blocking, will add |
| dudect timing | No secret-dependent timing (statistical evidence) | Planned (Phase 3) | Blocking, will add |
| Fuzzing (decapsulation) | No panic/UB on malformed ciphertext | Planned (Phase 3) | Blocking, will add |
| External interop | An independent implementation accepts output | Planned (Phase 3) | Blocking, will add |
| Project test suite | Migration did not break behavior | Wired | Blocking |

## Why tests alone are not an oracle for migrations

Published 2026 evidence (Computers 15(9):625): coding agents produce
build-green concealed regressions, artifacts that pass tests while still
calling RSA underneath. Therefore `guernica-patch` gates on the *realized
cryptographic property* (reachable algorithm, external interop), not on
green builds.

## Adding an oracle

1. It must be mechanical: script or test, no human judgment in the loop.
2. It must fail loudly with a machine-readable reason.
3. Register it in this table with status and CI gate in the same PR.
4. Wire it into `.github/workflows/ci.yml` as a blocking job.
