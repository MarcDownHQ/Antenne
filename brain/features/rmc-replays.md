# RMC BFM Play replays

RMC BFM Play's replays join the catalog as series and movies, with an `rmc:` prefix: the programmes of eight channel
pages, grouped by channel. Browsing them needs no account; playing one needs the same sign-in as the
[RMC BFM Play lives](rmc.md), and plays the same way.

## The listing

`rmcreplay::listing`, at every `load-catalog`:

1. The page of each channel, `bff.rmcplus.fr/v1/page?page_type=default&page_id=<channel>&model=androidtv-ott`, for
   RMC Story, RMC Découverte, RMC Life, BFMTV, BFM Business, Tech & Co, RMC Radio and Brut, in that order. The group
   is the channel's name.
2. The page's "Tous les programmes" rail, read again from its own address 200 tiles at a time (the most it gives; a
   larger page is a 404), until its total.
3. Each tile links to a page. A `fip` page whose tile has a length (`duree`) is a single film or documentary, listed
   as a movie whose `stream` is `rmc:<id>` (its id is also the video's). Any other `fip` or `default` page is a
   programme, listed as a series `rmc:fip:<id>` or `rmc:default:<id>`. A programme seen on two channels is listed
   once, under the first.

The trimmed listing is kept on disk under `rmc:listing` for 6 hours, or 10 minutes when a page did not answer; nothing
is kept when no page answers. On 2026-12-09 it held 971 entries, 701 movies and 270 series, about 370 KB, from 19
requests in about 3 s:

| Channel | Series | Movies |
| --- | --- | --- |
| RMC Story | 71 | 165 |
| RMC Découverte | 57 | 244 |
| RMC Life | 54 | 49 |
| BFMTV | 28 | 0 |
| BFM Business | 20 | 0 |
| Tech & Co | 4 | 0 |
| RMC Radio | 10 | 0 |
| Brut | 26 | 243 |

## A programme's videos

`rmcreplay::episodes` reads the programme's page and every rail of episode tiles (`type_tuile` `episode`, at most
20): "Replay" on a `fip` page; "Derniers replays", "Saison 6", "Episodes 1 à 24" or a theme on a `default` one. A rail
that gives fewer tiles than its total is read again from its own address. Each video is listed once, with its title,
description, length, broadcast date, end of availability and picture. `saison_episode` (`S7 E8`) gives the season
and number; when every video has them they are sorted by them, otherwise the page's order is kept (newest first for
the daily shows). Rails of other tiles ("Titres similaires") are left out.

## Playing

`rmcreplay::resolve` hands the video id to `rmc::resolve`, as a live's page id: the player page
(`page_type=player&page_id=<video id>`) with the account's token, its `video`, Widevine HLS and the DRMtoday license
through `rmc::license`. Without a sign-in, the viewer gets the lives' prompt, "Sign in to RMC BFM Play with this
code", and one sign-in serves lives and replays.

## What plays

Checked on 2026-12-09 without an account, from the smoke tool (`replay:rmc:<series>`, and the canary's
`replay:rmc:default:fip-edito-les-grandes-gueules`): the listing, the videos of Les Grandes Gueules (48), SOS Garage
(12), The Big Bang Theory (16) and Face à BFM (9), and the sign-in prompt with a code when one is played. DRMtoday's
Widevine address answers a bad challenge with 400 and `x-dt-resp-code: 20001`.

**Not verified**: a replay actually playing. The player page gives its `video` only to a signed-in account, so its
manifest, format and keys were not seen; Antenne expects them to be the lives' (HLS, Widevine, a play token), and an
answer in another format is an error that names it. This needs the owner's sign-in and Nightglass's CDM.

## Sources

- [src/rmcreplay.rs](../../src/rmcreplay.rs)
- [src/rmc.rs](../../src/rmc.rs)
- [src/provider.rs](../../src/provider.rs)
