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
  which are skipped. Series id `dm:cnews:<tag>`, `dm:lequipe:<tag>`.
- **Public Sénat** (`publicsenat`): the programme a recent broadcast's title starts with, before ` - ` and at most 40
  characters (`Parlement hebdo - Règle d'or : quelles conséquences ?`). Series id `dm:publicsenat:<programme>`.
- **T18**: the cards (`<a class="product-card">`) of t18.fr's home page and its seven category pages. A card on
  `/prog/<programme>` is a series (`dm:t18:<programme>`), a card on `/prog/<programme>/<video>` a film
  (`dm:t18:<programme>/<video>`, its `stream` too).

Recent broadcasts are the account's videos longer than 15 minutes, newest first, three pages of 100 (about two weeks
on CNEWS), titles ending in `extrait` left out. A programme seen once in them is left out; at most 30 series per
channel. A tag series is named after the part of a title that spells its tag, accents and punctuation aside
(`100% Politique` for `100_politique`, `L'Équipe du Soir` for `LÉquipe du Soir`), else the programme before
`(Émission du` in a CNEWS title (`Édition de la Nuit` for `edition_nuit`), else the tag itself.

The trimmed listing (113 series and 6 films on 2026-12-09: LCP 25, CNews 30, Public Sénat 23, T18 19 and 6 films,
L'Équipe 17, about 18 KB, 3.5 s to fetch) is kept 6 hours under `dmsites:listing` on disk, or 10 minutes when a page
did not answer. When nothing answers, nothing is kept.

## Episodes

`dmsites::episodes`, by the series id, at most 50 videos, newest first:

- a playlist: its videos (`playlist/<id>/videos`), already newest first;
- a tag: the account's videos with that tag (`tags=`), longer than 15 minutes, without extracts;
- a Public Sénat programme: the account's search for it (`search=`), longer than 15 minutes, only the titles that
  start with `<programme> - `, cut from them;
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
way as its replays; the canary checks `replay:dm:cnews:la_matinale` and `replay:dm:t18:chez-calvi-33869`.

## Known gaps

- Programmes are guessed from two weeks of broadcasts: a monthly programme can be missing, a one-off event seen twice
  becomes a series (Public Sénat's `France`).
- A Public Sénat episode list relies on Dailymotion's search; a programme whose broadcasts the search ranks low lists
  fewer than it has.
- T18's category list and card markup are the site's; a redesign empties T18's group until fixed.

## Sources

- [src/dmsites.rs](../../src/dmsites.rs)
- [src/dailymotion.rs](../../src/dailymotion.rs)
- [services.md, Dailymotion](../architecture/services.md#dailymotion)
