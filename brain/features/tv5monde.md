# TV5Monde Plus replays

TV5Monde's free catalogue, TV5Monde Plus, as Nightglass series and movies, in the group "TV5Monde Plus"
(`src/tv5monde.rs`). No account; every video is Widevine DASH. TV5Monde's own site (`tv5monde.com`) is now a portal
to TV5Monde Plus, and its news site only has short clips, so TV5Monde Plus is where its programmes are.

France 24 has no source here: france24.com plays every show, edition and bulletin from YouTube (observed
2026-12-09), like the YouTube lives left out of the catalog. France TV also carries some France 24 programmes; they
come with France TV's replays.

## The listing

`tv5monde::listing` reads Red Bee's content API for TV5Monde Plus, as published for France
(`content/asset?assetType=<kind>&onlyPublished=true&allowedCountry=FR`), 100 items a page, ten pages at most per kind,
stopping at the first short page. When the tenth page is full too, more may be left, and the listing is kept as if a
page had not answered:

- `MOVIE` becomes a movie: films and documentaries. One under 10 minutes is a clip and is left out.
- `TV_SHOW` becomes a series: documentary series, fiction, kids, news programmes (64', the partner channels'
  journals).
- `EPISODE`, `CLIP` and `PODCAST` assets are not listed.

`includeFields` keeps the answer to the fields Antenne reads (about 8 KB an item instead of 18). The name is the
French title, the plot the French `shortDescription` or else `description`, the poster the `poster` image (else
`cover`) at `?w=400`, the expiry the latest `toDate` and the air date the earliest `fromDate` of the publications
naming France in their `countries`, or of all of them when none does. The listing is kept 6 hours under
`tv5:listing` on disk, or 10 minutes when a page did not answer. It keeps each poster as its path under
`assets.tv5mondeplus.com/imagescaler002/tv5monde/tv5mondeplus/assets/`, rebuilt into a full address when read, and
each plot cut to 300 characters; were it still over 900 KB, it would be kept without plots, well under the 1 MiB
the host allows a stored value. On 2026-12-09, 553 movies and 724 series kept about 600 KB with their plots. When
no page answers, nothing is kept and TV5Monde Plus adds nothing to the catalog.

Ids carry a `tv5:` prefix (`tv5:107519472_74079A`), which is how `provider::episodes` and `provider::video_url` tell
them from the other sources'.

## Episodes

`tv5monde::episodes` asks a programme's seasons with their episodes in one call
(`content/asset/<id>/season?onlyPublished=true&includeEpisodes=true`). Seasons without a published episode are left
out; the others are ordered by number and their episodes by `episode`. A season keeps its number (`1`, `2026`)
unless several share it: a daily news programme has one season per run (Le journal de France 2 has three `2026`
seasons, the 13h and 20h editions among them), and these are then numbered by position. An episode's thumbnail is its
`thumbnail` image, else `cover` or `other` (most episodes only have `other`).

## Playing

`tv5monde::resolve` asks the entitlement (`v2/.../entitlement/<id>/play`) with an anonymous Red Bee session
(`v2/.../auth/anonymous`, kept a week under `tv5:session`; a 401 replaces it once). It plays the `DASH` format's
`mediaLocator` with `drm` (DASH, no certificate, no PSSH: the manifest carries it) and puts in the context the asset
id, that format's Widevine `licenseServerUrl` and the play token's end (`playTokenExpiration`). `provider::license` sends contexts whose service is `tv5monde` to
`tv5monde::license`, which posts the CDM's message to that address as is and returns the answer's body. The address
carries its own token (`ls_session`, valid an hour after the play): when that token has ended or ends within a
minute, a fresh play gives a new address before anything is sent. Otherwise a 401, or a 403 other than a parse error
(`LICENSE_REQUEST_PARSE_ERROR`, `SIGNED_MESSAGE_PARSE_ERROR`: the message itself is wrong, a new token will not
help), gets a fresh play and the message is sent once more. How Red Bee answers a really expired token was not
observed: a forged one gets 500 "Unknown error".

`GEO_BLOCKED` is an error saying TV5Monde Plus does not offer the video in this country; any other refusal names
Red Bee's `message`.

## What plays

Checked live on 2026-12-09 from France: the listing; the episode lists of 64' Actu, a documentary series (two
seasons) and Le journal de France 2; the DASH manifest of a film and of 64' Actu and the documentary series' first
episodes (Widevine, reachable); the license server answering a certificate request with its service certificate and a
malformed challenge with `403 SIGNED_MESSAGE_PARSE_ERROR`. Sampling the France listing, 25 of 25 films and 23 of
25 programmes played (the other two `GEO_BLOCKED`: France TV programmes such as Un si grand soleil and Le journal
de France 2 are blocked in France although listed).

Not verified: decrypted playback, which needs Nightglass and its CDM. The license path is the same relay as the
other Widevine sources and is covered by the unit tests.

## Sources

- [src/tv5monde.rs](../../src/tv5monde.rs)
- [services.md, TV5Monde Plus](../architecture/services.md#tv5monde-plus)
- [services.md, France 24](../architecture/services.md#france-24)
