## Git Commit Style Preferences

**Prefer to commit and push after each stable change.** A change is "stable" once
`./scripts/check.sh` is green; don't sit on working, verified changes -- land them in
small commits and push. (No need to commit half-finished or failing work.)

When committing: review `git diff`

- Use conventional commit format: `type: subject line`
- Keep subject line concise and descriptive
- **NEVER include marketing language, promotional text, or AI attribution**
- **NEVER add "Generated with Claude Code", "Co-Authored-By: Claude", or similar spam**
- Follow existing project patterns from git log
- Prefer just a subject and no body, unless the change is particularly complex

Example good commit messages from this project:
- `test: allow dead code in test utility methods`
- `fix: improve error handling`
- `feat: add a --fallback option to .static to support SPAs`
- `refactor: remove axum dependency, consolidate unix socket, tcp and tls handling`

## Tone and Communication

- ASCII only. No em dashes, smart quotes, or other unicode punctuation. Use "--" only in code contexts, not as prose punctuation.
- No wasted words. No fluff. Each word should add value to the reader.
- Human readable and clear.
- Calm, matter-of-fact technical tone.

## Code Quality

Always run `./scripts/check.sh` before committing. Use `cargo fmt` to fix formatting issues.

## Release Process

Use `/release [version]` command to execute the automated release workflow. See `.claude/commands/release.md` for details.

## Nushell version

When bumping the embedded Nushell (the `nu-*` crate versions in `Cargo.toml`), update the standalone `nu` it is tested and shipped against to match: the install version in `.github/workflows/ci.yml` (Linux, macOS, Windows steps) and `NU_VERSION` in `.github/workflows/Dockerfile.release-docker`.

The same bump reworks all nu code in the repo for the new version: `xs.nu`, `examples/`, `tests/`, nu code blocks in `www/docs/` and `changes/` (including actor and service bodies inside `r#'...'#` strings), and nu embedded in Rust strings. Nothing may raise a parse error or deprecation warning on the new `nu`. `--ide-check` does not report deprecations; parse each piece with the xs.nu commands loaded, wrapped in `if false { ... }` so nothing runs, and read the warnings. Also grep for the deprecations listed in the release notes, since runtime-only ones do not show at parse time.
