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
- [ ] Dependency scanning (lockfiles/manifests)
- [ ] Live TLS handshake observation
- [ ] CBOM schema validation job in CI (against CycloneDX JSON schema)

## Phase 3: verified core (NOT STARTED)

- [ ] NIST KATs for ML-KEM (FIPS 203) wired into CI from day one
- [ ] NTT + centered binomial sampling + K-PKE + FO transform
- [ ] Exhaustive tests for Barrett/Montgomery reduction
- [ ] dudect-style timing evidence
- [ ] Kani proofs: no overflow, decompress(compress(x)) error bounds
- [ ] Hybrid X25519+ML-KEM combiner + external interop check

## Phase 4: migration gate (NOT STARTED)

- [ ] `Oracle` trait + standard oracle set
- [ ] All-or-nothing gate; evidence bundle attached to every kept patch
- [ ] Agent pipeline loop: propose, gate, reject or carry

## Phase 5: evaluation (NOT STARTED)

- [ ] Run against published PQC migration benchmarks
- [ ] Baselines named: liboqs, aws-lc, RustCrypto (AGENTS.md §5)
- [ ] Threat model and limitations reviewed against results
