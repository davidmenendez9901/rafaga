# Contributing to Ráfaga

Thanks for your interest! A few rules keep the project healthy.

## Setup

```sh
git config core.hooksPath .githooks   # enables the secret-scanning pre-commit hook
brew install gitleaks cargo-deny       # or the equivalent on your OS
```

## Before opening a pull request

- Run `./scripts/check.sh`: formatting, clippy (`-D warnings`), tests, `cargo-deny`, secret scan.
- Every engine feature ships with tests.
- Code, comments, commits and docs are in English. UI strings are localized (es, en).
- Use [Conventional Commits](https://www.conventionalcommits.org/) (`feat:`, `fix:`, `chore:` …), one logical change per commit.

## Never commit secrets

No `.env` files, API keys, Telegram `api_id`/`api_hash`, signing certificates, private keys or provisioning profiles. Use `.env.example` as a template for a local, git-ignored `.env`.

## Dependencies

New dependencies must pass `cargo deny check`. Only licenses compatible with GPL-3.0 are allowed (see `deny.toml`).

## Hard rules

Contributions must respect the hard rules in `plan.md` §6, including: never bypass Telegram's protected-content flag, YouTube's terms or any DRM.

## License

By contributing, you agree that your contributions are licensed under the GPL-3.0-or-later.
