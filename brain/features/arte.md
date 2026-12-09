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

`arte::episodes` reads the collection (`emac/v4/fr/app/collections/<RC>`). Its `collection_subcollection_*` zones are
the seasons, numbered in their order: the `episodeInfo.season` arte.tv gives is not reliable (Affamés' second season
says 1, observed 2026-12-09). Episode numbers are `episodeInfo.episode`. The `collection_videos_*` zone holds the
videos outside any season (a magazine's editions), listed without a season. Only `SHOW` items count, so a magazine's
clip subcollections bring nothing. A zone with more pages follows `pagination.links.next`, only on arte.tv's API and
ten pages at most.

## Playing

`arte::resolve` asks the player config (`api.arte.tv/api/player/v2/config/fr/<programId>`) and plays the first HLS
stream it lists directly: one master carrying every language version as an audio rendition (French, German,
audio description, the subtitled ones). An `error` in the config, or no HLS stream, is an error.

## Sources

- [src/arte.rs](../../src/arte.rs)
- [services.md, arte.tv](../architecture/services.md#artetv)
