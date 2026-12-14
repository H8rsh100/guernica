# AGENTS.md — Guernica

**One-line pitch:** Point Guernica at any codebase or live endpoint, and it tells you
exactly what breaks when quantum arrives (your *quantum debt*), then migrates it with
patches that carry machine-checked proof that the fix is real.

This file is the contract between the human maintainer and any AI agent working in
this repository. Agents MUST follow it. Humans review every diff that touches
secret-dependent code.

---

## 1. The prime directive: oracles judge, agents generate

**Never trust crypto on vibes.** No claim of correctness may rest on an agent's
reasoning. It must rest on a hard, mechanical pass/fail signal:

| Oracle | What it proves | Gate |
|---|---|---|
| NIST known-answer tests (KATs) | FIPS 203/204/205 conformance | CI, blocking |
| `cargo kani` | bounded proofs (no overflow, error bounds) | CI, blocking |
| dudect-style timing tests | no secret-dependent timing | CI, blocking |
| fuzzing (decapsulation path) | no panic/UB on malformed input | CI, blocking |
| External interop check | another implementation accepts our output | CI, blocking |
| Project test suite | migrations didn't break behavior | CI, blocking |

If an oracle fails, the work is not done. Do not weaken, skip, or delete an oracle to
make CI green. **Changing an oracle requires human approval and a written justification
in the PR description.**

## 2. Cryptographic rules

1. **No `unsafe` without a written justification** in the module doc comment,
   reviewed by a human. Default answer is no.
2. **No secret-dependent branches or array indices.** Secrets are handled via
   constant-time primitives only (see `guernica-mlkem::ct`).
3. **No heap allocation in the core crypto path.** Fixed-size arrays; `no_std`-friendly.
4. **Modular reduction (Barrett/Montgomery) is hostile territory.** Exhaustive tests
   over the full input range are mandatory. Most subtle bugs live here.
5. **Hand-rolled crypto is never "production-ready."** Never pitch it as such.
   The README must keep the honest-limitations section.
6. **No new crypto.** No new primitives, modes, or transforms. Standardized
   algorithms only (FIPS 203/204/205, RFC 7748, RFC 8446).
7. **Don't read reference implementations of code you are currently writing.**
   Build first, compare later (RustCrypto `ml-kem`, `libcrux` — for post-hoc
   comparison only, never copy).

## 3. Project shape

```
crates/
├── guernica-scan   # Discovery: CBOM builder (source, deps, live TLS) → CycloneDX CBOM
├── guernica-debt   # THE differentiator: auto-inferred data lifetimes → quantum debt score
├── guernica-mlkem  # Small verified core: ML-KEM + hybrid X25519 combiner (Kani proofs)
└── guernica-patch  # Migration pipeline: agent proposals gated by oracles (proof-carrying)
```

- `guernica-scan` emits **standard CycloneDX CBOM** (v1.7 / ECMA-424 fields). Do not
  invent a private format.
- `guernica-debt` must never ask the user a question a machine can read out of the
  code. Data half-life is *inferred* (retention configs, TTLs, log/backup policies,
  git history), with an explicit `confidence` and `evidence` field per inference.
  Unknown is a valid answer; **fabricated certainty is not.**
- `guernica-patch` gates on oracles, never on "tests pass" alone. Green tests do not
  prove a migration (see README §Related work).

## 4. Threat model (summary — full version in docs/THREAT-MODEL.md)

**In scope:** harvest-now-decrypt-later exposure from quantum-vulnerable public-key
crypto; concealed migration regressions (build-green but not actually migrated);
algorithm substitution by agents.

**Out of scope (say so loudly):** side channels beyond timing (power/EM), physical
attacks, quantum attacks on symmetric crypto (Grover → key length advice only),
compromised endpoints, malicious dependencies at build time.

## 5. Honesty policy

- Every benchmark names its baseline (liboqs, aws-lc, RustCrypto).
- Every limitation gets a written section, not a footnote.
- If we didn't test it, we don't claim it.
- Negative results are results. Report them.

## 6. Dependency policy

Workspace dependency surface is deliberately tiny. Adding a dependency requires:
(a) it is memory-safe and actively maintained, (b) justification comment in
`Cargo.toml`, (c) human approval. Crypto dependencies are forbidden in
`guernica-mlkem` (it *is* the crypto) except dev-dependencies used by oracles.

## 7. Commit / PR conventions

- Conventional commits: `feat:`, `fix:`, `test:`, `docs:`, `chore:`.
- Any diff touching secret-dependent code requires a human review checklist:
  [ ] no new secret-dependent branch/index, [ ] KATs green, [ ] kani green,
  [ ] dudect green, [ ] timing diff reviewed.
