# Dailymotion replays

The replays of the channels whose own sites play their videos from Dailymotion: LCP, Public Sénat, L'Équipe, CNews
and T18 (`src/dmsites.rs`), as series (and T18's films as movies), one group per channel: "LCP", "Public Sénat",
"L'Équipe", "CNews", "T18". No account, clear HLS through the relay.

## The listing

Each channel's programmes come from its Dailymotion account, read on the public API (`api.dailymotion.com`), except
T18's. The account's own playlists are used only where they follow the programmes (LCP's do; CNEWS' and L'Équipe's
stopped in 2024 and 2018, Public Sénat's cover few of its programmes, T18 has none, all observed 2026-12-09).

- **LCP** (`LCP`): the playlists added to in the last 90 days with at least 2 videos, newest first, one per name
  (two "Prix de la photographie politique 2026" playlists exist). Series id `dm:lcp:<playlist id>`.
- **CNews** (`CNEWS`) and **L'Équipe** (`lachainelequipe`): the tag of each recent broadcast. CNEWS tags every
  broadcast with one programme slug (`la_matinale`); L'Équipe tags the programme or the sport (`LÉquipe du Soir`,
  `Biathlon`) among generic tags (`Live`, `Événements`, `Chaîne`, `Replays de compétition`, `Tous sports`...),
  which are skipped. Series id `dm:cnews:<tag>`, `dm:lequipe:<tag>`. A sport tag becomes a series like a
  programme (`Biathlon`, `Cyclo-cross`): a product choice, the sport's recent competitions are what a viewer of the
  channel looks for.
- **Public Sénat** (`publicsenat`): the programme a recent broadcast's title starts with, before ` - ` and at most 40
  characters (`Parlement hebdo - Règle d'or : quelles conséquences ?`), folded: lower case, without a trailing season
  or year (`2026`, `2025/2026`, `saison 2`), so `Mediterraneo` and `MEDITERRANEO 2025/2026` are one series. It is
  named after its mixed-case spelling over the capitals, then the shortest. Series id `dm:publicsenat:<folded>`.
- **T18**: the cards (`<a class="product-card">`) of t18.fr's home page and its seven category pages. A card on
  `/prog/<programme>` is a series (`dm:t18:<programme>`); any card whose path has a `/` (`/prog/<programme>/<video>`)
  is taken as a film (`dm:t18:<programme>/<video>`, its `stream` too), whatever the card shows.

The key after the channel is percent-encoded (`host::encode`) and decoded by `episodes`, so the ids stay ASCII:
`dm:lequipe:L%C3%89quipe%20du%20Soir`, `dm:publicsenat:100%25%20s%C3%A9nat`. Playlist ids, CNEWS tags and T18 paths
need no escape and read as they are.

Recent broadcasts are the account's videos longer than 15 minutes, newest first, three pages of 100 (about two weeks
on CNEWS), titles ending in `extrait` left out. A programme needs two broadcasts with different titles in them: a
documentary uploaded twice under one title (Public Sénat's `France - Cambodge, si loin, si proche`, 2026-12-09) is
not a programme. At most 30 series per channel. A tag series is named after the part of a title that spells its tag, accents and punctuation aside
(`100% Politique` for `100_politique`, `L'Équipe du Soir` for `LÉquipe du Soir`), else the programme before
`(Émission du` in a CNEWS title (`Édition de la Nuit` for `edition_nuit`), else the tag itself.

The trimmed listing (on 2026-12-09: LCP 24, CNews 30, Public Sénat 21, L'Équipe 17, T18 25 series and films, about
18 KB, 3.5 s to fetch) is kept 6 hours under `dmsites:listing` on disk, or 10 minutes when a page did not answer or a
channel listed nothing although its pages answered. When nothing answers, nothing is kept.

## Episodes

`dmsites::episodes`, by the series id, at most 50 videos, newest first:

- a playlist: its videos (`playlist/<id>/videos`), already newest first;
- a tag: the account's videos with that tag (`tags=`), longer than 15 minutes, without extracts;
- a Public Sénat programme: the pages the listing scans (the account's videos longer than 15 minutes, 100 a page),
  read until 50 titles name the programme, once folded, or the three pages run out; titles cut after the ` - `. The
  search (`search=`) was dropped: it found 14 of the 75 broadcasts of `100% Sénat` the listing saw (2026-12-09);
- a T18 programme: `t18.fr/api/products/<id>/replays?p=<n>`, the id ending the programme's slug, up to 5 pages until
  one is empty. It needs `X-Requested-With: XMLHttpRequest`.

No season or number: these are dated broadcasts. A Dailymotion episode's `stream` is `dm:<video id>`; a T18 one is
`dm:t18:<programme>/<video>`, since the API gives no Dailymotion id.

## Playing

`dmsites::resolve`:

- `dm:<video id>`: `dailymotion::resolve_video`, without an embedder: public videos need none.
- `dm:t18:<programme>/<video>`: the video's t18.fr page, whose player names a private Dailymotion id
  (`data-dailymotion-video-id="k..."`), resolved with `embedder=https://t18.fr/`, without which the metadata says
  "Content not Available".

`dailymotion::resolve_video` reads the player metadata like a live (same error and DRM checks), then fetches the
master (`cdndirector.dailymotion.com/cdn/manifest/video/<id>.m3u8`) with the Chrome handshake, up to 5 tries. The
first that answers is the playback, relayed with the Chrome handshake and the filter **off**: a video's master lists
one encoder, four variants up to 1080p with the audio muxed in, and a French subtitles rendition, so there is nothing
to pick. Without the handshake it is refused (403 `E005`), like a live's.

## What plays

Checked live on 2026-12-09 with the smoke tool (master, variant and first segment through the Chrome handshake):
the newest video of two to three programmes per channel, T18's private videos included. T18's films resolve the same
way as its replays; the canary checks `replay:dm:cnews:la_matinale`, `replay:dm:t18:chez-calvi-33869`, and
`dm-listing`, which fails unless every group has a programme.

## Known gaps

- Programmes are guessed from two weeks of broadcasts: a monthly programme can be missing, a one-off event broadcast
  twice under two titles becomes a series.
- A Public Sénat programme lists only the broadcasts of the three scanned pages, about two weeks.
- T18's category list and card markup are the site's; a redesign empties T18's group until fixed.

## Sources

- [src/dmsites.rs](../../src/dmsites.rs)
- [src/dailymotion.rs](../../src/dailymotion.rs)
- [services.md, Dailymotion](../architecture/services.md#dailymotion)
