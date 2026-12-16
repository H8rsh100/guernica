# Guernica

> **Point it at any codebase or live endpoint. It tells you exactly what breaks when
> quantum arrives (your *quantum debt*), then migrates it with patches that carry
> machine-checked proof that the fix is real.**

Named after Picasso's *Guernica*: a system under attack, painted before the world
understood what it was looking at.

```
        +----------+     +-----------+     +----------+     +----------+
        | DISCOVER | --> |   DEBT    | --> | MIGRATE  | --> |   GATE   |
        | CBOM     |     | balance   |     | agent    |     | oracles  |
        | (scan)   |     | sheet     |     | patches  |     | + proofs |
        +----------+     +-----------+     +----------+     +----------+
         CycloneDX        Mosca-based       hybrid           KATs.Kani.
         CBOM 1.7         per-asset         X25519+          dudect.fuzz.
         source+deps      score, auto-      ML-KEM           external
         +live TLS        inferred from                    interop
                          the code itself
```

## Why this exists

NIST IR 8547 (final): **RSA/ECC deprecated after 2030, disallowed after 2035.**
Migration takes 5-15 years. The clock is already ticking.

Two gaps the research says nobody has filled:

1. **Quantum debt is never computed from code.** Existing harvest-now-decrypt-later
   tools are questionnaires. Guernica *infers* data half-life from retention configs,
   TTLs, log/backup policies, and ciphertext persistence, then scores it with Mosca's
   inequality per asset, in units you can put on a balance sheet.
2. **Green tests don't prove a migration.** Published 2026 evidence: coding agents
   produce *build-green concealed regressions* (artifacts that compile, pass tests,
   and are reported complete while still calling RSA underneath). Guernica's gate
   checks the **realized cryptographic property**, not the build status.

## Workspace

| Crate | Role |
|---|---|
| `guernica-scan` | Discovery, CycloneDX CBOM (source, deps, live TLS) |
| `guernica-debt` | The differentiator: inferred data lifetimes, quantum debt score |
| `guernica-mlkem` | Small verified core: ML-KEM + hybrid combiner, Kani-checked |
| `guernica-patch` | Migration pipeline gated by oracles, proof-carrying patches |

## Honest limitations (read this first)

- **This is research-grade code.** Hand-rolled crypto is the classic trap. We do not
  claim production-readiness and you should not either.
- **"Completely secure, zero flaws" does not exist.** What exists: a threat model,
  hard oracles, formal checks where feasible, and an honest list of what we do *not*
  protect against (see `docs/THREAT-MODEL.md`).
- The verified core has a **small, honest proof surface**, not a big hand-wavy one.

## Status

Current state: phases 0 and 1 complete, phases 2 to 4 in progress, CI green
on all three blocking jobs. See [docs/ROADMAP.md](docs/ROADMAP.md) for the
full checklist.

- [x] Phase 0: scaffold, CI, threat model, ground rules
- [x] Phase 1: quantum debt spike (`guernica-debt`: inference + Mosca scoring)
- [ ] Phase 2: discovery / CBOM (`guernica-scan`: model, source sweep,
      lockfile and TLS config scanners; schema validation still open)
- [ ] Phase 3: verified core (`guernica-mlkem`: FIPS 203 parameters,
      Barrett reduction, NTT, sampling, PRF, SHAKE/SHA-256 and byte
      encoding, each against an independent oracle; NIST KAT vectors,
      timing evidence and Kani proofs still open)
- [ ] Phase 4: migration gate (`guernica-patch`: oracle trait and
      all-or-nothing gate; evidence bundles and the agent loop still open)
- [ ] Phase 5: evaluate against published PQC-migration benchmarks

## Related work (we don't claim priority over any of these individually)

- *Agentic Cryptographic Debt* (Computers 15(9):625, 2026): defines concealed
  migration regression; measures agents failing. We build the detector/gate.
- *Can Coding Agents Migrate to PQC?* (arXiv 2512.12989): local-pass/external-fail.
  Our gate checks external interop.
- CycloneDX CBOM (ECMA-424): our emission format.
- Mosca's inequality (X+Y>Z): our scoring rule.

## License

MIT OR Apache-2.0
