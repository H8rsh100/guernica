# Guernica Roadmap

Living checklist. Update this file as phases land; keep README.md's Status
section in sync (docs/DEVELOPMENT.md explains the loop).

## Phase 0: scaffold and CI (DONE)

- [x] Workspace with four crates (`scan`, `debt`, `mlkem`, `patch`)
- [x] AGENTS.md contract, threat model, honest-limitations README
- [x] CI: unit tests, rustfmt, clippy with warnings denied
- [x] Workspace lint profile: `unsafe_code` denied by default
- [x] Zero em dashes anywhere (repo ground rule)

## Phase 1: quantum debt spike (DONE)

- [x] Mosca's inequality with audited arithmetic and edge cases
- [x] Data half-life inference with confidence + evidence (never a guess)
- [x] Debt report aggregation: exposed, unscored, total exposure
- [x] Demo fixtures + integration test over them

## Phase 2: discovery / CBOM (IN PROGRESS)

- [x] CycloneDX-shaped CBOM model with evidence merge
- [x] Algorithm registry with IR 8547 dates
- [x] Source sweep with whole-word matching
- [x] Dependency scanning from lockfiles and manifests
- [ ] Live TLS handshake observation (static TLS config parsing is wired;
      observing an actual handshake is not)
- [ ] CBOM schema validation job in CI (against CycloneDX JSON schema)

## Phase 3: verified core (IN PROGRESS)

- [ ] NIST KATs for ML-KEM (FIPS 203) wired into CI from day one. The
      spec-derived vectors below are *not* those: NIST's official vectors
      remain the final authority and are still owed.
- [x] FIPS 203 NTT and inverse (Algorithms 9 and 10) with NTT-domain
      multiplication (Algorithms 11 and 12)
- [x] Centered binomial sampling (Algorithm 8), SampleNTT (Algorithm 7),
      and the section 4.1 PRF
- [x] Barrett reduction, exhaustively tested over all 65,536 inputs.
      Montgomery reduction is not used by this implementation, so there is
      nothing to test there.
- [x] ByteEncode/ByteDecode and Compress/Decompress (Algorithms 5 and 6,
      Definitions 4.7 and 4.8)
- [x] SHAKE128/SHAKE256 and SHA-256 against independent OpenSSL vectors
- [ ] K-PKE plus the FO transform (the pieces above are not yet wired
      into a key pair)
- [ ] dudect-style timing evidence
- [ ] Kani proofs: no overflow, decompress(compress(x)) error bounds
- [ ] Hybrid X25519+ML-KEM combiner + external interop check

## Phase 4: migration gate (IN PROGRESS)

- [x] `Oracle` trait + standard oracle set
- [x] All-or-nothing gate
- [ ] Evidence bundle attached to every kept patch
- [ ] Agent pipeline loop: propose, gate, reject or carry

## Phase 5: evaluation (NOT STARTED)

- [ ] Run against published PQC migration benchmarks
- [ ] Baselines named: liboqs, aws-lc, RustCrypto (AGENTS.md §5)
- [ ] Threat model and limitations reviewed against results
