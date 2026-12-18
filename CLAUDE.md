# Antenne

A [Nightglass](https://github.com/MarcDownHQ/nightglass) plugin, built as a WebAssembly component (`wasm32-wasip2`),
that adds French live TV channels: France Télévisions, Dailymotion lives (CNews, L'Équipe, the radios), BFM, local
stations, the TF1+ channels (TF1, TMC, TFX, TF1 Séries Films, LCI, Novo19), which are clear, and the M6+ channels (M6,
W9, Gulli, 6ter) and the RMC BFM Play ones (RMC Story, RMC Découverte, RMC Life), which are Widevine; France TV's
replays (every france.tv channel and partner), arte.tv's, RMC BFM Play's, M6+'s, Novo19's, TV5Monde Plus's and TF1+'s,
and the Dailymotion ones of LCP, Public Sénat, L'Équipe, CNews and T18, as series and movies, a programme guide from
xmltvfr.fr, and catch-up on ten France TV lives and CStar. Start with `brain/BRAIN.md` to find how anything works; `ROADMAP.md`
is the agreed backlog, `TODO.md` the small work and open decisions.

## The brain

`brain/` is the committed knowledge base: architecture, features, the services, decisions, glossary. Navigate it
through `brain/BRAIN.md` and the two `index.md` files rather than grepping the tree; the `brain` skill has the full
routine.

- Keep it true to the code. A change that makes a brain doc wrong fixes that doc in the same branch.
- The code wins: if the brain disagrees with reality, correct the brain. The services win over both: they change
  without notice, and `brain/architecture/services.md` records what was observed and when.

## Clean room

What Antenne knows about the services comes from observing them: requests and answers, captured with curl and kept
as trimmed fixtures. Never read, copy or search third-party addon code for these services, and never cite it. A new
fact about a service goes into `brain/architecture/services.md` with the date it was observed.

## Invariants

- **The contract comes from the `nightglass-plugin` crate**, taken from Nightglass's git at a `contract-v*` tag; never
  copy the WIT into this repo. Antenne exports `progressive`, `filter` and `license`. Only `src/wasm.rs`
  touches the crate's bindings; everything else is plain Rust behind the `Http` and `Storage` traits of
  `src/host.rs`, so it builds and is tested natively.
- **Each call runs in a fresh instance.** Anything kept between calls goes through `Storage`, with a time to live no
  longer than what it keeps stays valid (see `brain/features/`). A storage failure never fails playback.
- **Host limits**: `describe` 10 s, other calls 5 min, `filter` 30 s. `filter` runs on every answer of a filtered
  relay, segments included: anything that is not a Dailymotion master or a marked catch-up playlist or manifest passes through
  untouched and fast.
- **DRM only through the host.** A protected channel's playback carries `drm` and Antenne only relays license
  messages through the `license` export; it never handles keys or media. A source that also has clear streams and
  reports DRM (France TV `video.drm`, Dailymotion `protected_delivery`) is still an error.
- **No password.** Accounts are paired by a code the viewer enters on the service's site; Antenne keeps a device id
  and an account id (M6+) or the TV's refresh token (RMC BFM Play, TF1+), never a password.
- **Tests never reach the network**: they run on `FakeHttp` and the fixtures in `tests/fixtures`. The live check is
  on demand: `cargo run -p antenne-smoke --release -- [CHANNEL...]`, and daily with `--canary` on the self-hosted
  runner (`.github/workflows/canary.yml`), which opens an issue per failing source.

## Conventions

- `CHANGELOG.md` `[Unreleased]` gets an entry with every user-facing change; it becomes the release notes.
- The Rust toolchain is pinned in `rust-toolchain.toml` and `.mise.toml` (with the `wasm32-wasip2` target); bump both
  together.
- Before finishing: `cargo fmt --all`, `cargo clippy --all-targets -- -D warnings`,
  `cargo clippy --target wasm32-wasip2 --release -- -D warnings`, `cargo test`. CI runs the same on the MarcDownHQ
  runner and builds the component.
- Line coverage stays at or above 98% (`scripts/coverage.sh --check`, a CI job). New code comes with tests that keep
  it there; `scripts/coverage.sh` ranks the files with the most uncovered lines.
- Comments only for a constraint the code cannot show. No em-dash anywhere.
- Releases go through the `release` skill.
