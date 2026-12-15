<p align="center"><img src="icon.svg" alt="Antenne" width="128"></p>

# Antenne

French live TV and France TV, arte.tv, RMC BFM Play, M6+, Novo19, TV5Monde Plus, TF1+ and Dailymotion replays for [Nightglass](https://github.com/MarcDownHQ/nightglass).

Antenne is a Nightglass plugin: a WebAssembly component that adds a source of 107 French live channels. The national
public channels and the France 3 editions come from France Télévisions, TF1, TMC, TFX, TF1 Séries Films, LCI and Novo19
from TF1+, CNews, L'Équipe, T18 and the radios with a video live from Dailymotion, BFM TV and its local channels from
bfmtv.com, M6, W9, Gulli and 6ter from M6+, RMC Story, RMC Découverte and RMC Life from RMC BFM Play, CStar from
canalplus.com, plus Equidia, KTO, local stations and a few overseas channels. Every address is found at play time, since
most are signed and short-lived. France TV's replays come too, from every france.tv channel and partner (La 1ère's
stations, LCP, Public Sénat, TV5Monde, France 24, INA, Okoo, Culturebox, France TV Sport...): its programmes as series,
each broadcast as an episode, its films and documentaries as movies. So do arte.tv's: its series and magazines as
series, its films and documentaries as movies, every language version in one stream. And RMC BFM Play's: the programmes
of its eight channels as series, its single films and documentaries as movies, played with the same sign-in as its
lives. And M6+'s: the programmes of M6, W9, 6ter and Gulli as series and their films as movies, played through the same
M6+ pairing as the lives. And Novo19's, from its own platform: its series and magazines as series, its films and
documentaries as movies, some clear, most Widevine. And TV5Monde Plus's free catalogue: its programmes as series, its
films and documentaries as movies, in Widevine. And TF1+'s, for TF1, TMC, TFX, TF1 Séries Films, LCI and Novo19: each
channel's programmes as series, their films and TV films as movies, played as Widevine DASH; LCI's replays and, most of
the time, TF1's news need no account, the others the same TF1+ sign-in as the lives. And the replays LCP, Public Sénat,
L'Équipe, CNews and T18 put on Dailymotion, each channel's programmes as series.

**Status: 0.4.2.** A live check over the clear channels on 2026-12-09 played every one end to end but TéléNantes, whose
Dailymotion live was off air, along with a replay from every source that plays one without an account (France TV and its
partners, arte.tv, Novo19, TV5Monde Plus, TF1+ on LCI, LCP, CNews and T18 on Dailymotion), the guide and catch-up on
France 2; the RMC BFM Play and M6+ replays were listed and stopped at their sign-in prompt, as expected without an
account; on 2026-12-10 the M6+ prompt gave m6.fr's new sync page. The Widevine replays (TF1+, M6+, RMC BFM Play,
Novo19, TV5Monde Plus) returned a Widevine manifest but have not been played through Nightglass's CDM yet. A Dailymotion master is refused about once in twenty fetches; the Nightglass
relay asks it again since [PR #44](https://github.com/MarcDownHQ/nightglass/pull/44) (see [TODO.md](TODO.md)). Antenne
0.4.2 uses plugin contract 0.6.0 and requires Nightglass 0.7.0 or later; an older Nightglass does not load it. The M6+
channels played at 1080p on 2026-11-26 once two Nightglass decryption bugs were worked around outside Antenne, both
fixed since in Nightglass 0.6.0; the RMC BFM Play channels played at 1080p through Nightglass [PR
#48](https://github.com/MarcDownHQ/nightglass/pull/48) on 2026-11-30, with a short A-V drift at the stream's splices;
the six TF1+ channels played in Nightglass on 2026-12-01 (Novo19 at 1080p, the others at 720p). CStar played at 540p
through Nightglass's CDM decoder on 2026-12-01; canalplus.com licenses its 720p and 1080p only to stronger devices, and
since [PR #49](https://github.com/MarcDownHQ/nightglass/pull/49) Nightglass only picks the qualities the license gives a
key for. These fixes have not been checked live on a 0.6.0 build yet (see [TODO.md](TODO.md)). The programme guide comes
from [xmltvfr.fr](https://xmltvfr.fr/) for 82 channels. Catch-up covers the last 4 hours of France 2, 3, 4, 5,
franceinfo, LCP, Arte, TV5Monde, Mieux and France 24 (see [ROADMAP.md](ROADMAP.md)).

## Install

Antenne needs Nightglass 0.7.0 or later (Antenne 0.1.0 is the last that loads in Nightglass 0.6.0). Download
`antenne.wasm` from the latest [GitHub release](https://github.com/MarcDownHQ/Antenne/releases) into Nightglass's
plugin folder:

- Windows: `%APPDATA%\dev.marcdown.nightglass\plugins`
- macOS: `~/Library/Application Support/dev.marcdown.nightglass/plugins`
- Linux: `~/.local/share/dev.marcdown.nightglass/plugins`

If you copied the file manually, reload plugins and add Antenne under **Sources**. Installing from
**Sources → Plugins** in Nightglass versions with automatic setup adds Antenne without a second step,
including Antenne 0.4.2.

New Nightglass versions also accept a drop on the desktop window. The development build declares
a public update feed. Install a release containing that declaration once, then use **Sources → Plugins →
Check for updates** to check for later versions. Antenne 0.4.2 and earlier need a manual upgrade.

The development build uses contract 0.6.2. With a Nightglass version that supports progressive
catalogues, you can watch live TV while the eight replay services load. Antenne 0.4.2 and older
hosts still load the entire catalogue before showing channels.

### M6, W9, Gulli and 6ter

These four are Widevine and need a free M6+ account:

1. In Nightglass's Settings, turn on protected content (Widevine). Nightglass downloads Google's module; until then
   the four channels are greyed out.
2. Play one of them. Nightglass shows a five-letter code: open
   [m6.fr/mon-compte/synchroniser-mon-compte](https://www.m6.fr/mon-compte/synchroniser-mon-compte) on a phone or a computer, sign in to M6+ and enter it within five minutes.
3. Play the channel again. Antenne is now paired as a TV of that account; it keeps a device id and the account id,
   never a password. Removing the device from the M6+ account brings the code back on the next play.

### RMC Story, RMC Découverte and RMC Life

These three are Widevine and need a free RMC BFM Play account:

1. Turn on protected content, as for M6+.
2. Play one of them. Nightglass shows a code like `ABC-123` and a link to
   [connect.rmcbfm.com/device](https://connect.rmcbfm.com/device) with the code filled in: open it on a phone or a
   computer, sign in to RMC BFM Play and confirm within fifteen minutes. The channel starts on its own a few seconds
   later.
3. Antenne is now signed in as a TV of that account; it keeps the token the service gives a TV, never a password.
   Signing that TV out of the account brings the code back on the next play.

### CStar

CStar is Widevine but needs no account: turn on protected content, as for M6+, and play it. Antenne asks
canalplus.com for the anonymous token its web player gets, on each play, and keeps nothing.

### TF1, TMC, TFX, TF1 Séries Films and Novo19

These five are clear but need a free TF1+ account; LCI plays without one.

1. Play one of them. Nightglass shows an eight-digit code like `1234-5678` and a link to
   [tf1.fr/tv](https://www.tf1.fr/tv) with the code filled in: open it on a phone or a computer, sign in to TF1+ and
   confirm within five minutes. The channel starts on its own a few seconds later.
2. Antenne is now signed in as a TV of that account; it keeps the token the service gives a TV, never a password.
   Disconnecting that TV in the account's "Appareils connectés" brings the code back the next time Nightglass starts.

## How it works

The plugin includes a channel table with national TNT numbers and logos, grouped by category
(National, News, Sport, Thematic, International, Radio, Regional, Overseas, Local).
`load-live` returns this table and the guide URL immediately. Nightglass calls `load-batch` for each
replay service. Earlier hosts call `load-catalog` for everything at once.
`stream-url` resolves each channel when it is played.

- **France Télévisions**: the k7 descriptor names the live's HLS master, hdfauth signs it. The replays are listed
  from every france.tv page (channels, La 1ère stations, partners, Okoo, Culturebox, Sport, categories) and played
  the same way.
- **Dailymotion**: the player metadata gives a signed master, played whole (its audio is in separate renditions)
  through the Nightglass relay with a browser handshake. The relay's filter cuts the master down to one encoder,
  since many masters list a primary and a backup side by side on unrelated timelines.
- **BFM**: the live page names a static master.
- **M6+**: Antenne pairs itself with the viewer's account as an M6+ TV, takes the channel's Widevine DASH live and a
  DRMtoday license token, and sends the CDM's license requests to DRMtoday through the `license` export. Nightglass
  decrypts and plays it.
- **RMC BFM Play**: Antenne signs in as an RMC BFM Play TV by a device code, reads the channel's page for its Widevine
  HLS live and play token, and sends the CDM's license requests to DRMtoday through the `license` export.
- **canalplus.com**: Antenne takes the anonymous token canalplus.com's web player gets, the channel's stream route and
  its Widevine DASH live, and sends the CDM's license requests to canalplus.com's license server through the
  `license` export.
- **TF1+**: TF1's mediainfo gives a clear HLS live, the broadcast feed rather than Broadpeak's ad-insertion one. LCI
  needs no account; for the others Antenne signs in as a TF1+ TV by a device code. TF1's CDN refuses libmpv's
  User-Agent, so the playback carries a browser one.
- **arte.tv**: its app API lists the series, films and documentaries; a video's player config names a clear HLS
  master with every language version.
- **RMC BFM Play replays**: each channel's "Tous les programmes" lists the programmes and single videos without an
  account; a video plays like an RMC BFM Play live, Widevine HLS behind the TV sign-in.
- **M6+ replays**: the TV layout of each channel page lists its programmes, the TV middleware their free videos;
  playing one takes the M6+ pairing, the video's Widevine DASH manifest and a DRMtoday token for that video.
- **Novo19**: its site's backend lists the catalogue; Red Bee Media's API, with an anonymous session, gives a clear
  HLS or a Widevine DASH whose licenses Antenne relays to Red Bee.
- **Dailymotion replays**: LCP's playlists, the tags of CNews' and L'Équipe's broadcasts and the programme in Public
  Sénat's titles, read on Dailymotion's public API, and T18's programmes from t18.fr's pages (its videos are
  private); a video plays through the relay with the Chrome handshake, like a live.
- **TV5Monde Plus**: Red Bee's content API lists what is published for France; an anonymous session plays each
  video as Widevine DASH, and the license requests go to the address its play answer gives.
- **TF1+ replays**: each channel's tf1.fr programmes page lists its programmes, a programme's replay page its free
  replays; mediainfo hands out a Widevine DASH manifest and a signed license address, to which Antenne relays the
  CDM's messages.
- **The rest**: Kick, the Equidia racing API, EasyBroadcast, `HDR_VISIO` and Ultimedia players, TV Monaco's API,
  and a few fixed addresses.

Details live in [brain/](brain/BRAIN.md). Everything Antenne knows about these services comes from observing them.

## Development

```bash
cargo fmt --all
cargo clippy --all-targets -- -D warnings
cargo clippy --target wasm32-wasip2 --release -- -D warnings
cargo test
scripts/coverage.sh --check                       # 98% of lines
cargo build --release --target wasm32-wasip2       # target/wasm32-wasip2/release/antenne.wasm
cargo run -p antenne-smoke --release -- cnews france-2 bfmtv   # against the live services
cargo run -p antenne-smoke --release -- --canary   # one channel per source, what the daily canary runs
```

The toolchain (Rust with the `wasm32-wasip2` target) is pinned in `rust-toolchain.toml` and `.mise.toml`.

## Licence

MIT, see [LICENSE](LICENSE). The Nightglass contract (the `nightglass-plugin` crate) is MIT as well.
