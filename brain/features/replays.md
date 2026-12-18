# France Télévisions replays

The France TV programmes come as series, their broadcasts as episodes, and the standalone films and documentaries
as movies. Each plays through the same k7 descriptor and hdfauth signature as the lives (see
[france-tv.md](france-tv.md)), so `movie-url` and `episode-url` are `francetv::resolve` on the video's `si_id`.

## The listing

`load-catalog` lists, after the channels:

1. The curated programmes (`replays::CURATED`): the France 2 news bulletins, Télématin, Grand Soir 3, the France 5
   talk shows and a few magazines. They are listed even when France TV does not answer.
2. What every france.tv page shows (`replays::PAGES`, 32 pages): the channels France 2, 3, 4, 5 and franceinfo; La
   1ère and its nine stations; the partners france.tv hosts (LCP, Public Sénat, TV5Monde, France 24, INA, Radio
   France); slash, Okoo (`enfants`), Culturebox (`spectacles-et-culture`) and France TV Sport (`sport`); and the
   category pages (Séries & fictions, Documentaires, Cinéma, Divertissement, Info, Société, Mieux). Every `program`
   item is a series (its `program_path` is the series id), every `unitaire` item a movie (its `si_id` is the
   movie's id and `stream`), numbered or not: most numbered ones carry no programme link and no programme lists
   them (20 of 22 on 2026-12-09, Public Sénat's and LCP's among them). A curated programme found there takes the
   page's poster and description.

france.tv has no A-to-Z any more (observed 2026-12-09), so these pages are "all programmes". The category pages have
sub-category pages (`series-et-fictions_series-policieres` and 54 more) that were left out: 13.6 MB more to read for
about 60 more programmes and 60 more videos.

**Groups.** An item is grouped by its own brand, not by the page it was found on: its `channel` (`france-2`,
`la1ere/guadeloupe`, `france-3/grand-est`), else its `partner`, else its programme path's prefix (`tv5-monde_…`),
looked up as the page of that brand or of its parent (`france-3_grand-est` falls back to France 3). An item whose
brand has no page takes the page's group, `france.tv` for the category pages. Arte's programmes and films, which
france.tv also hosts, are left out: they are arte.tv's catalogue, which [arte.md](arte.md) lists already.

On 2026-12-09 this gave 1317 programmes and 520 videos (TV5Monde 183 and 122, France 2 109 and 22, Okoo 81 and 7,
the ten La 1ère groups 339 and 88, ...). Reading the 32 pages takes about 13 s and 30 MB. Each page's trimmed listing
is kept 6 hours on its own (`ftv:replays:<page>`, on disk): about 1.65 MB in all, none over 210 KB. A page that does
not answer, or answers empty, is kept empty for 10 minutes. After three pages in a row that do not answer, the pages
not kept are not asked in that load, so a France TV outage costs the catalog three requests rather than 32. When no
page answers, the curated programmes are listed alone: the catalog never fails because of the replays.

## Episodes

`episodes` asks for the programme's page and lists the `integrale` and `unitaire` items of its `playlist_video`
collections (Okoo's Donjons et chatons types all but its first episode `unitaire`), once each, in France TV's order
(newest first for the news; by season for fiction). Extracts (`extrait`) and the "to discover" suggestions are left
out. A programme France TV does not know answers 200 with a null `label`, which is an error.

Each episode carries its `si_id` as id and `stream`, its title, its season and number for fiction (none for a dated
broadcast, which Nightglass then labels by `aired`), the broadcast time, the duration, a 16:9 still and the end of
its availability (`end_date`: about 30 days for the news, years for some fiction). Descriptions lose their HTML.

## Playing

`movie-url` and `episode-url` accept back only a France TV video id (hex digits and dashes): the `stream` is any
text the host hands back, and it goes into the k7 address. The signed master is kept 300 s like a live's.

What plays (smoke, 2026-12-09): the partners' videos are hosted by France TV and go through k7 the same way, clear
HLS with `drm` false (LCP, Public Sénat, TV5Monde, France 24, INA, slash, Okoo, Culturebox, France TV Sport, La
1ère and its stations, the Cinéma page). k7 asked for no account even for videos france.tv marks `login: true`. A
video whose descriptor reports `drm` is still an error, as for the lives.

## Catch-up

Catch-up cuts a programme out of the last hours a live keeps: 4 hours on ten France TV lives (see
[france-tv.md](france-tv.md)), 8 hours on CStar (see [canalplus.md](canalplus.md)).

## Sources

- [src/replays.rs](../../src/replays.rs)
- [src/provider.rs](../../src/provider.rs)
- [tests/fixtures/ftv-channel-france-2.json](../../tests/fixtures/ftv-channel-france-2.json)
- [tests/fixtures/ftv-channel-tv5-monde.json](../../tests/fixtures/ftv-channel-tv5-monde.json)
- [tests/fixtures/ftv-channel-la1ere-guadeloupe.json](../../tests/fixtures/ftv-channel-la1ere-guadeloupe.json)
- [tests/fixtures/ftv-channel-films.json](../../tests/fixtures/ftv-channel-films.json)
- [tests/fixtures/ftv-program-journal-20h00.json](../../tests/fixtures/ftv-program-journal-20h00.json)
- [tests/fixtures/ftv-program-astrid-et-raphaelle.json](../../tests/fixtures/ftv-program-astrid-et-raphaelle.json)
