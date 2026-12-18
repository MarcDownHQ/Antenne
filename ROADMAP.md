# Roadmap

The agreed backlog, in delivery order, with the decisions taken on each item so they are not lost. Vocabulary
follows [brain/glossary.md](brain/glossary.md); the reasons behind the shape are in
[brain/decisions.md](brain/decisions.md). Small fixes and open questions go in [TODO.md](TODO.md).

## M0 - Foundation

- [x] Single Rust crate building a `wasm32-wasip2` component against the Nightglass contract (now the
      `nightglass-plugin` crate), with the logic in plain Rust behind `Http` and `Storage` traits. A workspace only for
      the live smoke check.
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

- [x] Programme guide: xmltvfr.fr's France XMLTV as the catalog's `epg-url`, an `epg-id` for 82 channels. Decided:
      a published guide the app reads itself rather than `catalog.programmes` built from the services, which only
      expose "now" (see decisions).
- [ ] France TV one-off event lives from `generic/directs` (items with neither `channel` nor `partner`), listed
      while they are on. Needs the catalog to make one network call, best effort.

## M3 - More channels

- [ ] La 1ère stations k7 refuses from mainland France (Guadeloupe, Guyane, Martinique, Mayotte, Polynésie,
      Réunion, Saint-Pierre-et-Miquelon, Wallis et Futuna): offer them to viewers whose France TV country allows them.
- [ ] Part-time lives (CNews Prime) listed with an "off air" error rather than left out.
- [ ] Rediscover fixed addresses from their pages (KTO, Gong, viàMaTélé, BIP TV, Tébéo) when they move.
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
- [x] The rest of france.tv's replays: La 1ère's stations, the partners (LCP, Public Sénat, TV5Monde, France 24,
      INA, Radio France), slash, Okoo, Culturebox, France TV Sport and the category pages, each page kept 6 hours.
- [x] arte.tv replays: its app pages' series, magazines and programmes, kept 6 hours; seasons numbered in their
      order; each video's clear HLS master from the player config.
- [x] RMC BFM Play replays: each channel's "Tous les programmes", kept 6 hours; programmes as series, single videos
      as movies; each video played as the lives are, Widevine behind the TV sign-in (playback not yet seen signed in).
- [x] M6+ replays: the four channel pages' programmes by channel, kept 6 hours; a programme's free videos from the
      TV middleware; Widevine DASH through the lives' pairing and DRMtoday.
- [x] Novo19 replays: its own platform's catalogue rails, kept 6 hours; seasons whole and in order; each video from
      Red Bee Media's entitlement with an anonymous session, clear HLS or Widevine DASH with its license relayed.
- [x] Dailymotion replays of LCP, Public Sénat, L'Équipe, CNews and T18: programmes from the accounts' playlists,
      tags or titles and from t18.fr's pages, kept 6 hours; each video's master through the relay at play time.
- [x] TV5Monde Plus replays: Red Bee's catalogue as published for France, kept 6 hours; each video's Widevine DASH
      with an anonymous session, the license relayed with the play's own address. France 24 is left out: its site
      plays everything from YouTube.
- [x] TF1+ replays: each channel's tf1.fr programmes page, kept 6 hours; a programme's free replays newest first;
      Widevine DASH from mediainfo with the lives' sign-in, the license relayed to its signed address.
- [x] Catch-up (`catchup-url`) on the ten France TV lives that keep 4 hours, cut to the guide's programme by the
      relay's filter.
- [x] Catch-up on CStar from canalplus.com's 8-hour DASH window, the manifest cut to the programme and made static.

## Later

- [ ] Catch-up on the Dailymotion lives that keep 4 hours with every segment dated (Public Sénat, T18, B Smart, Sport
      en France, Moselle TV and the five radios, observed on 2026-12-18), through the master filter they already
      have. CNews, L'Équipe and 8 Mont-Blanc keep a few minutes only.
- [ ] Catch-up on Antenne Réunion, which keeps 2 hours dated at its head.

- [ ] Line up audio and video at the live edge on Dailymotion by `PROGRAM-DATE-TIME` in `filter`, if players start
      silent for a few seconds.

## Not planned

- The other DRM or sign-in channels (the myCanal subscriber channels) for now: each is its own sign-in to build.
  canalplus.com's other free channels (CANAL+ en clair, CNews Prime, Europe 1 TV, Sport+, After Foot TV, CANAL+LIVE
  19, Red Bull TV) are listed in [brain/features/canalplus.md](brain/features/canalplus.md) and not planned.
- YouTube lives (RTL, TV7 Bordeaux, LMTV, TLC, TV Vendée) and France 24's replays: getting HLS out of YouTube is its
  own problem.
- Twitch (TL7's event channel).
