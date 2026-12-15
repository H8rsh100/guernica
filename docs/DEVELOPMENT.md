# Development Workflow

## Local commands (mirror CI exactly)

```sh
cargo test  --workspace --all-targets      # oracles / unit tests
cargo fmt   --all -- --check               # rustfmt
cargo clippy --workspace --all-targets -- -D warnings
```

All three must be green before any push. CI runs the same commands
(.github/workflows/ci.yml); if it differs from local, fix CI, not the habit.

## The loop

1. Write or change code.
2. Run the three commands above.
3. Commit with a conventional message (below).
4. Push. Every change lands as its own commit; no mega-commits.

## Commit conventions

- `feat(scope):`, `fix(scope):`, `test(scope):`, `docs:`, `ci:`, `chore:`, `style:`
- Scopes that exist: `scan`, `debt`, `mlkem`, `patch`.
- **No em dashes in any commit message, file, or doc.** Repo ground rule.

## Review checklist for secret-dependent code (AGENTS.md §7)

- [ ] No new secret-dependent branch or array index
- [ ] Unit tests green
- [ ] clippy green with `-D warnings`
- [ ] rustfmt clean
- [ ] Timing evidence touched only with human review

## Ground rules that never bend

- Oracles judge, agents generate (AGENTS.md §1).
- Unknown is a valid answer; fabricated certainty is not.
- Hand-rolled crypto is never pitched as production-ready.
