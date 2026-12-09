# arte.tv replays

arte.tv's catalogue as Nightglass series and movies, in the group "Arte" (`src/arte.rs`). No account, clear HLS.

## The listing

`arte::listing` reads six pages of arte.tv's app API (`emac/v4/fr/app/pages/<code>/`): the home page, then Séries
(`SER`), Documentaires (`DOR`), Cinéma (`CIN`), Émissions (`EMI`) and Info (`ACT`). Every zone item counts once,
by its `programId`:

- `TV_SERIES` and `MAGAZINE` (an `RC-` collection id) become series;
- `SHOW` with `availability.hasVideoStreams` becomes a movie: films, documentaries, single programmes;
- `TOPIC`, `BONUS` (clips), `SHORTS` and `EXTERNAL` (links, newsletters) are left out.

The name is the title and the subtitle, the poster the `mainImage` at `400x225`, the plot `shortDescription`, the
expiry `availability.end`. The trimmed listing (390 entries on 2026-12-09: 271 movies, 96 series, 23 magazines) is
kept 6 hours under `arte:listing` on disk, or 10 minutes when a page did not answer. When no page answers, nothing is
kept and arte.tv adds nothing to the catalog.

Ids carry an `arte:` prefix (`arte:RC-028047`, `arte:132608-000-A`), which is how `provider::episodes` and
`provider::video_url` tell them from France TV's.

## Episodes

`arte::episodes` reads the collection (`emac/v4/fr/app/collections/<RC>`); the kind in its `collection_content_*`
zone decides how. A `TV_SERIES` lists its `collection_subcollection_*` zones as seasons, numbered in their order, then
its `collection_videos_*` zone without a season. Episodes are numbered by position in their season: arte.tv's
`episodeInfo` is not reliable (Affamés' second season says season 1; Beforeigners' second season numbers its
episodes 1, 8, 9... across the series, both observed 2026-12-09). A `MAGAZINE` has topic groups rather than seasons
(Blow up's "Top 5", "C'est quoi ?"), so it lists its `collection_videos_*` zone then its subcollections, all without
season or number, each video once. Only `SHOW` items count, so clip subcollections bring nothing. A zone whose first
page has a video follows `pagination.links.next`, only on arte.tv's API and ten pages at most; a zone of clips
(Court-circuit's 200 "Rencontres") is not paged.

## Playing

`arte::resolve` asks the player config (`api.arte.tv/api/player/v2/config/fr/<programId>`) and plays the first HLS
stream it lists directly: one master carrying every language version as an audio rendition (French, German,
audio description, the subtitled ones). An `error` in the config, or no HLS stream, is an error.

## Sources

- [src/arte.rs](../../src/arte.rs)
- [services.md, arte.tv](../architecture/services.md#artetv)
