# Roadmap

The agreed backlog, in delivery order, with the decisions taken on each item so they are not lost. Vocabulary
follows [brain/glossary.md](brain/glossary.md); the reasons behind the shape are in
[brain/decisions.md](brain/decisions.md). Small fixes and open questions go in [TODO.md](TODO.md).

## M0 - Foundation

- [x] Single Rust crate building a `wasm32-wasip2` component against Nightglass's `wit/provider.wit` (vendored),
      with the logic in plain Rust behind `Http` and `Storage` traits. A workspace only for the live smoke check.
- [x] CI on the MarcDownHQ runner: format, clippy (host and wasm), tests, the component builds, 98% line coverage.
- [x] Release workflow: a `v*` tag attaches `antenne.wasm` and its SHA-256 to a GitHub release.
- [x] Name chosen: Antenne, the French word for a TV aerial and for a broadcaster's airtime.

## M1 - Live channels

- [x] Compiled-in catalog of the channels the probes found playable: 95 in nine groups, national TNT numbers,
      logos. Decided: no settings, one preset; channels whose live is DRM, YouTube-only, geo-refused from mainland
      France or gone are left out and listed in [brain/features/catalog.md](brain/features/catalog.md).
- [x] Dailymotion: the whole master, relayed with a Chrome handshake and filtered to one encoder; fresh metadata on
      a refused master; a cut-down ladder asked again. Decided: no cookies, no HTTP/1.1 (see decisions).
- [x] France Télévisions: k7 then hdfauth, both token shapes, DRM refused, the signed master kept 5 minutes.
- [x] BFM, Kick, Equidia, EasyBroadcast, `HDR_VISIO`, Ultimedia, TV Monaco and fixed addresses.
- [x] Live smoke check with the host's own HTTP clients (`smoke/`).

## M2 - What is on

- [ ] Programme guide as `catalog.programmes` (the contract allows it). The services only expose "now" for
      France TV (`generic/directs`, one call for every national live) and a full XMLTV for TV Monaco. Decide first
      whether "now and next" is worth a catalog call that can fail.
- [ ] France TV one-off event lives from `generic/directs` (items with neither `channel` nor `partner`), listed
      while they are on. Needs the catalog to make one network call, best effort.

## M3 - More channels

- [ ] La 1ère stations k7 refuses from mainland France (Guadeloupe, Guyane, Martinique, Mayotte, Polynésie,
      Saint-Pierre-et-Miquelon, Wallis et Futuna): offer them to viewers whose France TV country allows them.
- [ ] Part-time lives (CNews Prime) listed with an "off air" error rather than left out.
- [ ] Rediscover fixed addresses from their pages (KTO, Gong, viàMaTélé, BIP TV, Tébéo, TéléPaese) when they move.
- [x] M6+ (M6, W9, Gulli, 6ter) as protected channels, on Nightglass contract 0.5.0. Decided: sign-in by the M6+ TV
      pairing code only, never a password; the pairing checked before each box token, since M6+ keeps issuing
      tokens after a removal; the license token carried in the playback's context.
- [x] RMC BFM Play (RMC Story, RMC Découverte, RMC Life) as protected channels. Decided: sign-in by the TV device
      code only, never a password; the refresh token is the whole sign-in; the play token and its license address
      carried in the playback's context.
- [x] CStar from canalplus.com as a protected channel. Decided: no account, the anonymous token canalplus.com's web
      player gets, asked for on each play; CNews stays on Dailymotion after a comparison (see decisions).
- [x] TF1+ (TF1, TMC, TFX, TF1 Séries Films, Novo19, LCI) as clear lives. Decided: sign-in by the TF1+ TV device
      code for the five that need an account, LCI without one, the broadcast feed over Broadpeak's ad-insertion one,
      and Novo19 from TF1+ rather than its Widevine live at Red Bee.

## M4 - Replays

- [x] France TV replays as series, episodes and movies: curated programmes plus the channel pages' listing, kept 6
      hours; each broadcast resolved through k7 and hdfauth at play time.
- [ ] Catch-up (`catchup-url`) on the France TV lives, whose playlists keep the last 4 hours. Needs the programme
      guide of M2: Nightglass only offers catch-up on a past programme of its guide.

## Later
- [ ] Line up audio and video at the live edge on Dailymotion by `PROGRAM-DATE-TIME` in `filter`, if players start
      silent for a few seconds.

## Not planned

- The other DRM or sign-in channels (the myCanal subscriber channels) for now: each is its own sign-in to build.
  canalplus.com's other free channels (CANAL+ en clair, CNews Prime, Europe 1 TV, Sport+, After Foot TV, CANAL+LIVE
  19, Red Bull TV) are listed in [brain/features/canalplus.md](brain/features/canalplus.md) and not planned.
- YouTube lives (RTL, TV7 Bordeaux, LMTV, TLC, TV Vendée): getting HLS out of YouTube is its own problem.
- Twitch (TL7's event channel).
