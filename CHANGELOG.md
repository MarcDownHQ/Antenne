# Changelog

## [Unreleased]

## [0.6.0] - 2026-12-18

### Added

- Catch-up on CStar: "Replay" and "Watch from the start" on its programmes of the last 8 hours. A programme still on
  plays up to the moment it was opened.

## [0.5.0] - 2026-12-15

### Added

- **Install this version manually once** if you have Antenne 0.4.2 or earlier. Nightglass 0.19.0 and later can then check for updates under **Sources → Plugins** and install them after confirmation.

### Changed

- On compatible Nightglass versions, Antenne shows live channels immediately and loads replays from eight services in the background.

### Removed

- 20 Minutes TV Île-de-France no longer has a working live stream. The catalogue now has 106 live channels.

## [0.4.2] - 2026-12-10

### Fixed

- The M6+ sign-in prompt links to m6.fr's account sync page: the old pairing link now lands on the M6+ home page.

## [0.4.1] - 2026-12-09

### Fixed

- The channel list follows the TNT numbers: BFM TV, CNews, LCI and franceinfo: (13 to 16) and L'Équipe (21) no
  longer come after RMC Life (25).

## [0.4.0] - 2026-12-09

### Added

- RMC BFM Play replays: the programmes of RMC Story, RMC Découverte, RMC Life, BFMTV, BFM Business, Tech & Co, RMC
  Radio and Brut as series, with their seasons where they have them, and their single films and documentaries as
  movies. Widevine, with the same RMC BFM Play sign-in as the lives.
- France TV replays from every france.tv page, not only France 2 to 5 and franceinfo: La 1ère and its nine
  stations, the partners france.tv hosts (LCP, Public Sénat, TV5Monde, France 24, INA, Radio France), slash, Okoo,
  Culturebox, France TV Sport and the category pages, each grouped by its channel or brand (about 1300 programmes
  and 500 films and documentaries). Arte's are left to the arte.tv replays.
- M6+ replays: the programmes of the M6, W9, 6ter and Gulli pages as series (seasons and episodes from their titles)
  and their films and TV films as movies, grouped by channel, without the paid videos. Browsing needs no account;
  playing asks for the M6+ pairing code of the lives, then plays Widevine DASH.
- Novo19 replays, from Novo19's own platform: its series and magazines as series, every season in order, and its
  films and documentaries as movies, no account. Some play as clear HLS; the others are Widevine DASH and need
  Nightglass's CDM.
- Replays of LCP, Public Sénat, L'Équipe, CNews and T18, one group per channel: each channel's programmes as series
  (L'Équipe's by sport too) with their recent broadcasts, and T18's films as movies, from the channels' Dailymotion
  accounts and t18.fr. Clear HLS up to 1080p with French subtitles, no account.
- TV5Monde Plus replays, TV5Monde's free catalogue as published for France: its programmes as series with their
  seasons and episodes (documentaries, fiction, kids, 64' and the partner channels' journals), its films and
  documentaries as movies. Widevine DASH with an anonymous session, no account. Some France TV programmes it lists
  are blocked in France and say so. France 24's own site plays everything from YouTube and is not a source.
- TF1+ replays: the programmes tf1.fr lists for TF1, TMC, TFX, TF1 Séries Films, LCI and Novo19 as series, their free
  replays newest first, and their films and TV films as movies. Widevine DASH; LCI's replays, and TF1's news most of the
  time, play without an account, the others ask for the TF1+ sign-in the lives use.

### Fixed

- France TV programmes whose episodes france.tv types as standalone videos (Okoo's Donjons et chatons) list them all.

## [0.3.0] - 2026-12-09

### Added

- arte.tv replays: its series and magazines as series, their seasons in order, and its films, documentaries and
  programmes as movies, from the home page and the Séries, Documentaires, Cinéma, Émissions and Info pages. Clear HLS
  with every language version (French, German, original with subtitles, audio description), no account.

## [0.2.0] - 2026-12-09

### Added

- France TV replays: the news bulletins, magazines, talk shows and the programmes of the France 2, 3, 4, 5 and
  franceinfo pages as series, each broadcast an episode with its date, duration and expiry; their standalone films
  and documentaries as movies. Resolved at play time like the lives.
- A programme guide for 82 channels, from xmltvfr.fr's nightly XMLTV of the channels receivable in France.
- Catch-up on France 2, 3, 4, 5, franceinfo, LCP, Arte, TV5Monde, Mieux and France 24: "Replay" and "Watch from the
  start" on their programmes of the last 4 hours.

### Changed

- Built against the Nightglass plugin contract 0.6.0, from the `nightglass-plugin` crate: Antenne needs Nightglass
  0.7.0 or later; an older Nightglass does not load it.

## [0.1.0] - 2026-12-09

### Added

- A Nightglass source of 93 French live channels, no settings, added from its preset: France Télévisions
  (France 2 to 5, franceinfo, Arte, LCP, the France 3 editions, the france.tv channels and partners, Nouvelle-Calédonie
  La 1ère), Dailymotion lives (CNews, Public Sénat, T18, L'Équipe, B Smart, Sport en France, France Inter,
  Europe 1, RTL2, Fun Radio, Sud Radio, local stations), BFM TV, BFM Business, BFM2 and ten BFM local channels,
  Equidia and its racing feeds, KTO, Gong, TV Monaco, TG+, TVR and other local channels.
- Addresses are resolved at play time. Dailymotion lives play whole, audio included, through the Nightglass relay,
  cut down to a single encoder.
- M6, W9, Gulli and 6ter (TNT 6, 9, 12, 22) from M6+, as protected channels: Widevine DASH played by Nightglass with
  Google's CDM once protected content is on. Sign-in by the M6+ TV pairing code entered on m6.fr; Antenne keeps a
  device id and the account id, never a password, and asks for a new code when the device is removed from the
  account.
- RMC Story, RMC Découverte and RMC Life (TNT 23, 24, 25) from RMC BFM Play, as protected channels: Widevine HLS
  played by Nightglass with Google's CDM. Sign-in by the RMC BFM Play TV code entered on connect.rmcbfm.com; Antenne
  keeps the TV's refresh token, never a password, and asks for a new code when the TV is signed out.
- CStar (TNT 17) from canalplus.com, as a protected channel with no account: Widevine DASH played by Nightglass with
  Google's CDM, through the anonymous token canalplus.com gives every visitor. Google's desktop CDM gets its 540p
  only.
- TF1, TMC, TFX, TF1 Séries Films, Novo19 and LCI (TNT 1, 10, 11, 20, 19, 15) from TF1+, as clear HLS lives. LCI
  plays without an account; the others ask once for the TF1+ TV code entered on tf1.fr/tv. Antenne keeps the TV's
  refresh token, never a password, and asks for a new code when the TV is disconnected from the account.
- `antenne.wasm` is attached to each GitHub release.
- Built for the Nightglass plugin contract 0.5.0, which first ships in Nightglass 0.6.0; an older Nightglass does not
  load it.
