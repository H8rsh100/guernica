# Guernica Threat Model

This document is the honest boundary of what the project does and does not
protect against. AGENTS.md §4 points here. Every claim in the README must be
consistent with this file.

## 1. Assets

- Confidentiality of data protected by quantum-vulnerable public-key crypto
  (RSA, ECDSA, ECDH, finite-field DH, EdDSA).
- Integrity of migrations themselves: a migration must actually realize the
  post-quantum property it claims (no build-green concealed regression).
- Availability of the scan/debt pipeline (fail closed, never fabricate).

## 2. Adversaries

| Adversary | Capability | In scope? |
|---|---|---|
| Harvest-now-decrypt-later collector | Records ciphertext today, decrypts when CRQC exists | Yes, this is the core threat |
| Quantum attacker post-Q-Day | Runs Shor against recorded traffic | Yes, via Mosca scoring and migration gating |
| Sneaky agent | Stubs crypto, substitutes classical algorithm, reports success | Yes, oracle gate must catch it |
| Timing observer | Measures execution time of crypto operations | Partially: dudect covers timing only |
| Power/EM side channel attacker | Physical measurement of device | No |
| Malicious dependency at build time | Compromises supply chain | No (out of scope, SBOM territory) |
| Compromised endpoint | Keys stolen from memory at runtime | No |
| Grover attacker | Speeds up symmetric key search | Advisory only: key length guidance, no proof claims |

## 3. Trust assumptions

- The developer machine running Guernica is trusted.
- The Rust toolchain and Cargo dependencies are trusted (see AGENTS.md §6
  dependency policy to keep this surface small).
- NIST standards (FIPS 203/204/205) and RFCs are correct.
- CRQC arrival year (Z in Mosca's inequality) is an *input scenario*, not a
  prediction. Reports must always show which Z was used.

## 4. Security properties claimed (when oracles pass)

1. **Conformance:** ML-KEM keygen/encaps/decaps match NIST known-answer tests.
2. **No secret-dependent timing** (within dudect's detection power, stated as
   evidence, not proof).
3. **Bounded arithmetic correctness** for the verified subset (Kani proofs,
   bounded to their harness limits, stated honestly).
4. **Migration realized:** the gated patch has no reachable classical
   public-key path in the migrated surface, verified by execution, not by
   the agent's say-so.
5. **Interoperability:** output accepted by at least one independent
   implementation (guards against self-verifying migrations).

## 5. Explicit non-goals

- Not production-ready. Research-grade code, stated everywhere.
- No claim of protection against non-timing side channels.
- No claim that inference of data half-life is complete: unknown stays
  unknown (AGENTS.md §3).
- No formal proof of the whole codebase. Small honest proof surface only.

## 6. Failure handling

- Oracle failure = work not done. Never weaken an oracle to go green.
- Scanner finds nothing = empty result reported as empty, never a guess.
- CRQC date unknown = scenario sweep, not a single scary number.

## 7. Document history

| Date | Change |
|---|---|
| 2026-12-14 | Initial threat model (scaffold phase) |
