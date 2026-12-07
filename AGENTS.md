# AGENTS.md

Hard rules for humans and coding agents in this repo.

- Never build, test or run emulators or simulators on a developer's machine. GitHub Actions compiles and tests everything. Commit, push to `master`, and read the results with `gh run`.
- The main branch is `master`.
- Commit small changes with a short conventional message. No attribution lines.
- Comments are 1-2 lines and state a non-obvious constraint.
- Docs read like a competent human wrote them: direct, concrete, no marketing filler.
- Dead code is deleted. No speculative abstractions.
- Every behaviour change needs a test. A test is seen to fail once before it counts.
- Keep the Rust and TypeScript versions' semantics the same. A behavior change lands in both, with a test in both.
- A scan resolves exactly once: a code, a coded failure, or a cancel. It never hangs.
- One scan runs at a time. The gate is freed on every exit: an answer, `stop`, a timeout, or a dropped call.
- The error codes and messages are a public contract shared by Rust and TSX. Change both tables and both tests together.
- This repo does not capture frames. `FrameSource` is the seam the camera repo ([SuperNSH/nsh-camera](https://github.com/SuperNSH/nsh-camera)) implements; until one is registered, a scan answers `ERR_QR_UNSUPPORTED`.
- Decoding and generation never panic on user data: bad sizes, oversized payloads and corrupt codes come back as coded errors or empty results.
- Status claims in README and docs must match what CI runs. A claim with no passing run is unverified.

## Releasing

Add a `## [X.Y.Z] - YYYY-MM-DD` entry at the top of `CHANGELOG.md` and push to `master`. The Changelog Release workflow bumps the versions, tags `vX.Y.Z`, creates the GitHub release with that entry as its notes and publishes to crates.io. Do not bump versions or push tags by hand. A crates.io version cannot be replaced, so CI must be green before the entry lands. To finish a release that stopped halfway: `gh workflow run changelog-release.yml`, or `gh workflow run publish.yml -f tag=vX.Y.Z` for an older tag.
