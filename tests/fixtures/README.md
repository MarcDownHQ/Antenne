# Fixtures

Real answers of the services, captured with curl on 2026-11-20 and trimmed to what the tests need. Signed tokens are
shortened or replaced; the shapes are untouched.

The RMC BFM Play page (`rmc-page-rmc-story.json`) was captured signed in on 2026-11-30; its play token is replaced.

The canalplus.com answers (`canalplus-*.json`) were captured anonymously on 2026-12-01; the Pass, live and route
tokens are replaced and the channel list is cut to four channels.

The TF1+ mediainfo answers of the lives (`tf1-mediainfo-lci.json`, `-tf1`, `-refused`) were captured on 2026-12-01,
LCI and TFX without an account and TF1 signed in as a TV; they keep `delivery` and a few `media` fields, the delivery
tokens in the addresses replaced by `JWT` and Broadpeak's session id by `SESSION`.

The TF1+ replay answers were captured without an account on 2026-12-09. `tf1-mediainfo-replay.json` is a trailer's
Widevine DASH delivery (the replays' own need a sign-in, and have the same shape), the manifest token, which carries
the client's address, replaced and the license signature zeroed. The tf1.fr pages keep their Next.js flight data only,
cut to a few objects of the fields Antenne reads, rows split over two chunks with a text row among them:
`tf1-programmes-tv-tmc.html` (TMC's programmes: two series, a film, a TV film and a TF1+ series),
`tf1-replay-demain-nous-appartient.html` (three free replays, a paid preview, and a JT replay of another programme)
and `tf1-replay-love-actually.html` (a film's single replay).

The arte.tv answers (`arte-*.json`) were captured on 2026-12-09 and trimmed to the fields Antenne reads: the
Séries page with items from the Émissions, Cinéma and Info pages added, Twin Peaks' collection (two episodes a
season) and its season 2 page 2, Beforeigners' second season (numbered across the series), the collections of
ARTE Journal (clip subcollections) and Blow up (a magazine with video subcollections), and a programme's player
config.

The France TV replay pages (`ftv-channel-france-2.json`, `ftv-program-*.json`) were captured on 2026-12-05 from
`api-mobile.yatta.francetv.fr`; they keep a few collections and items each, and of every item only the fields Antenne
reads, with the 400 and 800 pixel images.

The RMC BFM Play replay answers (`rmc-replay-*.json`) were captured on 2026-12-09 without an account from
`bff.rmcplus.fr` (`model=androidtv-ott`), with images, analytics and buttons other than the first left out: RMC
Story's page (three rails, one tile each) and two pages of its "Tous les programmes" (five tiles then two, the total
set to seven), SOS Garage's programme page (three replays), The Big Bang Theory's page (two episodes per rail) and
Affaire Suivante's (two replays, an empty Cold Case rail and that rail's own page, two tiles each, totals set to two).

The France TV pages of TV5Monde, Guadeloupe La 1ère and Cinéma (`ftv-channel-tv5-monde.json`,
`ftv-channel-la1ere-guadeloupe.json`, `ftv-channel-films.json`) were captured on 2026-12-09 and trimmed the same way;
the Cinéma page has an Arte programme from the Séries & fictions page added.

The M6+ replay answers (`m6-layout-*.json`, `m6-videos-*.json`, `m6-video-*.json`) were captured on 2026-12-09 with
an anonymous TV box token, and trimmed to the fields Antenne reads: the first page of rows of the M6 channel page (a
few tiles a row, the video and ranking rows included) and its last page, a few videos of Lost (out of order, as the
middleware lists them) and of Patron incognito, and Lost's first episode with its DASH, Smooth and subtitle assets,
the CDN tokens in the addresses replaced by `t`.

The Novo19 answers (`novo19-*.json`) were captured anonymously on 2026-12-09: the catalogue and sport pages of
`novo19-bff.ouest-france.fr` and a few of their rails' "see more" tiles (Brut's selection, films, podcasts, a sport
rail of episodes), Enquête Chrono's details page and its two non-empty seasons cut to two episodes each, then Red Bee
Media's anonymous session and two entitlements (a Widevine episode, a clear documentary). The session token and the
play tokens (`ls_session`) are replaced.

The Dailymotion replay answers (`dm-*-videos.json`, `dm-lcp-playlists.json`, `dm-playlist-x7jcf9.json`,
`dm-publicsenat-search.json`, `dm-metadata-vod.json`) were captured on 2026-12-09 from `api.dailymotion.com` and the
player metadata; they keep a few videos or playlists each (descriptions cut to 120 characters), chosen for the
listing's cases: a programme seen twice or once, extracts, generic tags, an old or near-empty playlist, a duplicate
name. The t18.fr ones (`t18-*`) are from the same day: three cards of the Docs page, a programme's replays API page
cut to three, and the player tag of a replay's page.

The TV5Monde Plus answers (`tv5-*.json`) were captured on 2026-12-09 from `api.tv5mondeplus.com`: the first page of
films and of programmes published for France, cut to three items each, their `localized` to French and English
and their images to the poster, cover, thumbnail and other ones; the seasons with their episodes of a documentary
series (two seasons), Le journal de France 2 (three seasons sharing `2026`) and a programme with an empty season, two
episodes a season; a film's play answer, its license addresses' `ls_session` replaced by `JWT`; an anonymous session
answer with its token replaced.
