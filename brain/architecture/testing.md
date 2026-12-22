# Testing

The gate, run before every commit and in CI:

```bash
cargo fmt --all --check
cargo clippy --all-targets --locked -- -D warnings
cargo clippy --locked --target wasm32-wasip2 --release -- -D warnings
cargo test --locked
cargo build --locked --release --target wasm32-wasip2
```

## Coverage

```bash
scripts/coverage.sh            # summary, then files ranked by uncovered lines
scripts/coverage.sh --check    # fails below 98% of lines (ANTENNE_COVERAGE_FLOOR)
scripts/coverage.sh --html     # browsable report
```

`cargo-llvm-cov` over the `antenne` crate, measured natively. `src/wasm.rs` only builds for wasm and is not counted;
it is kept to conversions with no logic. The smoke crate is not a default member, so it is not counted and its own tests run
only with `cargo test -p antenne-smoke`. CI runs `shellcheck scripts/*.sh` then the check.

## No network in tests

Every resolver takes `&impl Http` and `&impl Storage`. The tests use `testing::FakeHttp`, which answers by exact URL
or by prefix (a key ending in `*`), gives several answers for one key in turn (the last repeating) and records what
was sent, and `testing::FakeStorage`, which records each value's lifetime and can refuse writes.

`tests/fixtures/` holds real answers captured with curl on 2026-11-20, trimmed to what the tests read, with signed
tokens shortened or replaced: Dailymotion metadata and five masters (one per shape), France TV k7 (a live and a geo
refusal), geo and hdfauth, a BFM page fragment, the Kick, Equidia, EasyBroadcast and TV Monaco answers, `HDR_VISIO`
pages and viewer JSON, an RMC BFM Play live page captured signed in on 2026-11-30 (its
play token replaced), and three TF1+ mediainfo answers captured on 2026-12-01 (LCI without an account, TF1 signed
in with its fallback, TFX refused; the delivery tokens replaced by `JWT`). The TF1+ sign-in tests use answers
written inline in `src/tf1plus.rs`, shaped on those observed the same day. The M6+ tests use answers written inline in `src/m6plus.rs`, shaped on
those observed on 2026-11-26 (see [services.md](services.md)), since every real one carries an account id or a
token; the request signature is checked against a vector computed independently.

## The live check

```bash
cargo run -p antenne-smoke --release -- cnews france-2 bfmtv lcp
```

`smoke/` implements `Http` with the clients the Nightglass host uses (reqwest, and wreq with Chrome or Firefox
emulation when a request asks for a browser), resolves each channel through `provider::stream_url` (requests keep their method and body), then does what
the relay and the player would: fetch the master with the playback's headers and handshake, pass it through
`provider::filter` when the relay filters, and fetch the first variant and the first audio rendition. It fails a
channel whose master has no variant or no audio. A DASH live (CStar) is only read: it reports the adaptation sets,
the representations and whether Widevine is named, since the segments need the CDM. Building it needs cmake
(BoringSSL, in `.mise.toml`) and libclang. It cannot check the M6+ or RMC BFM Play channels: they need a sign-in and a CDM, so they are checked in
Nightglass itself, as CStar's playback is. Nor the TF1+ ones but LCI: it only sends GETs, and the others need a TV
sign-in (LCI passed on 2026-12-01). `replay:<programme_path>` (`replay:france-2_journal-20h00`) checks a France TV
programme instead: its episodes through `provider::episodes`, then its newest broadcast through `provider::video_url`
(Journal 20h00, Astrid et Raphaëlle and C dans l'air passed on 2026-12-05). An arte.tv series takes its `arte:` id
(`replay:arte:RC-014085`) and plays its first video (ARTE Journal, Twin Peaks and Eldorado passed on 2026-12-09).
A TF1+ programme takes its `tf1:<channel>/<programme>` id (`replay:tf1:lci/20h-rochebin`); a replay that asks for the
TF1+ sign-in reports how many replays it listed and the prompt instead of failing, except for a `--canary` pick outside
`SIGN_IN_PICKS` (TF1's 20h, LCI's 20h and LCI Live read as DASH, Quotidien, Demain nous appartient, Appels d'urgence and
FBI : Portés disparus listed and asked for the sign-in on 2026-12-09). `video:<stream>` resolves a movie or an episode
by its stream (`video:tf1:tf1/love-actually-949`). A DASH manifest's Widevine scheme is matched in any case: TF1's
writes it in capitals.

`dm-listing` runs `dmsites::listing` on an empty storage and fails unless every group (LCP, Public Sénat, L'Équipe,
CNews, T18) lists a programme (LCP 24, Public Sénat 21, L'Équipe 17, CNews 30, T18 25 on 2026-12-09).

`guide` downloads the guide and fails when it lists no programme for a channel of `catalog::EPG_IDS` (84 channels and
28,328 programmes on 2026-12-05, 81 since INA's went empty and TéléPaese and 20 Minutes TV left the catalog).

`replays` reads France TV's replay listing alone and reports its series, movies and groups, the time it took and
what it keeps. It fails when no France TV page answered.

`catchup:<channel>` (`catchup:france-2`) asks `provider::catchup_url` for the half hour that started two hours ago,
passes the master and the playlists through `provider::filter` as the relay would, and fetches the first segment of
the cut playlist (France 2, Arte and France 24 passed on 2026-12-05, about 235 segments each). On a DASH live it
reads the cut manifest and fails unless it is static: CStar's was a static manifest of exactly 1800 s on 2026-12-18.

`window:<channel>` reports how far back a live reaches: for HLS, the first variant's segments, their total length, how
many carry a `PROGRAM-DATE-TIME` and how many discontinuities; for DASH, the manifest's type and
`timeShiftBufferDepth`. `--windows` runs it on every channel that plays without an account (see
[services.md](services.md#live-windows) for what it found).

## The canary

```bash
cargo run -p antenne-smoke --release -- --canary
```

Checks one channel per kind of source instead: the first in the catalogue that plays without an account (LCI for TF1+),
and skips M6+ and RMC BFM Play, where every channel needs one. It also plays the newest Journal 20h00 as
`francetv-replay`, LCP's newest Questions au gouvernement as `francetv-partner-replay`, the whole replay listing as
`francetv-replays`, an ARTE Journal as `arte-replay`, lists Les Grandes Gueules' RMC BFM Play videos as `rmc-replay` and
Patron incognito's M6+ videos as `m6-replay` (both stop at the sign-in prompt, the only picks that may), the M6+ channel
pages as `m6-listing`, a Novo19 video as `novo19-replay`, the newest La Matinale of CNews as `dailymotion-replay`, a
Chez Calvi of T18 as `t18-replay`, a TV5Monde Plus video as `tv5monde-replay`, LCI's newest 20h as `tf1-replay`, half an
hour of France 2 from two hours back as `catchup:france-2` and of CStar as `catchup-dash`, and runs the `dm-listing` check as `dailymotion-listing` and
the `guide` check, so a renamed guide id opens an issue. The kinds are an exhaustive match, so a new source does not
build until it gets a name there. Any other pick that meets a sign-in prompt fails: TF1's own 20h asked for one on
2026-12-09, which is why the TF1+ replay pick is LCI's. Errors cut each address to its host and last path segment, since
the rest can carry a session.

`.github/workflows/canary.yml` runs it every morning (05:17 UTC) and on demand on the self-hosted runner
`zemmourz0zz`, which is in France, where GitHub's hosted runners are not: the geo-blocked lives would fail there. Each failing
kind gets an issue labelled `canary` (`Canary: <kind> fails`), commented on when its error changes and closed when it
passes again. An issue whose kind left the canary is closed as not planned by the next run that passes; a failing run
leaves it open, since it may have stopped before reaching every kind. A run that fails without a failing source (a build error, a crash) opens `Canary: the run itself fails`. The runner's group admits Antenne, a
public repository, so the workflow has no pull request trigger, and Antenne asks for approval before running any
outside contributor's workflow.

## Sources

- [src/testing.rs](../../src/testing.rs)
- [tests/fixtures/README.md](../../tests/fixtures/README.md)
- [smoke/src/main.rs](../../smoke/src/main.rs)
- [scripts/coverage.sh](../../scripts/coverage.sh)
- [.github/workflows/canary.yml](../../.github/workflows/canary.yml)
- [.github/workflows/ci.yml](../../.github/workflows/ci.yml)
