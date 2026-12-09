# France Télévisions replays

The France TV programmes come as series, their broadcasts as episodes, and the standalone films and documentaries
as movies. Each plays through the same k7 descriptor and hdfauth signature as the lives (see
[france-tv.md](france-tv.md)), so `movie-url` and `episode-url` are `francetv::resolve` on the video's `si_id`.

## The listing

`load-catalog` lists, after the channels:

1. The curated programmes (`replays::CURATED`): the France 2 news bulletins, Télématin, Grand Soir 3, the France 5
   talk shows and a few magazines. They are listed even when France TV does not answer.
2. What the channel pages of France 2, 3, 4, 5 and franceinfo show: every `program` item as a series (its
   `program_path` is the series id), every `unitaire` item as a movie (its `si_id` is the movie's id and `stream`).
   A curated programme found there takes the page's poster and description.

The pages are about 500 KB to 1 MB each; their trimmed listing (about 380 entries, 200 KB) is kept for 6 hours
(`ftv:replays`, on disk), or 10 minutes when one of the pages did not answer, so a missing channel comes back soon.
When no page answers, nothing is kept and the curated programmes are listed alone: the
catalog never fails because of the replays.

## Episodes

`episodes` asks for the programme's page and lists the `integrale` items of its `playlist_video` collections, once
each, in France TV's order (newest first for the news; by season for fiction). Extracts (`extrait`) and the
"to discover" suggestions are left out. A programme France TV does not know answers 200 with a null `label`, which
is an error.

Each episode carries its `si_id` as id and `stream`, its title, its season and number for fiction (none for a dated
broadcast, which Nightglass then labels by `aired`), the broadcast time, the duration, a 16:9 still and the end of
its availability (`end_date`: about 30 days for the news, years for some fiction). Descriptions lose their HTML.

## Playing

`movie-url` and `episode-url` accept back only a France TV video id (hex digits and dashes): the `stream` is any
text the host hands back, and it goes into the k7 address. The signed master is kept 300 s like a live's.

## Not done: catch-up on a live channel

Nightglass offers catch-up only from its programme guide, on a past programme of a channel with a `catchup-window`.
Antenne sends no guide (France TV exposes only what is on now), so `catchup-url` stays an error. The France TV live
playlists keep the last 4 hours, which is the window catch-up could use once there is a guide.

## Sources

- [src/replays.rs](../../src/replays.rs)
- [src/provider.rs](../../src/provider.rs)
- [tests/fixtures/ftv-channel-france-2.json](../../tests/fixtures/ftv-channel-france-2.json)
- [tests/fixtures/ftv-program-journal-20h00.json](../../tests/fixtures/ftv-program-journal-20h00.json)
- [tests/fixtures/ftv-program-astrid-et-raphaelle.json](../../tests/fixtures/ftv-program-astrid-et-raphaelle.json)
