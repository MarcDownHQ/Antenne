# Decisions

Each entry is a choice a reader might want to undo, with the reason not to.

## The name

Antenne is French for a TV aerial, and "à l'antenne" means on air: a source of French live channels. One word,
pronounceable in both languages, and the plugin id `antenne` fits the host's lowercase rule.

## Clean room: what Antenne knows comes from the services

The protocol knowledge comes from observing the services: we wrote a factual spec of their requests and answers by
probing them, and implemented from that spec and from fresh probes. The implementation never looked at third-party
addon code for these services. New facts are added the same way, with a date, in
[architecture/services.md](architecture/services.md), and the trimmed answers become fixtures.

## Plain Rust behind traits, wit-bindgen in one module

The resolvers take `&impl Http` and `&impl Storage`, which mirror the WIT imports, so the whole plugin but its glue
builds and is tested natively with fakes, recorded answers and native coverage. `src/wasm.rs` only converts records;
keeping logic out of it is what makes the 98% floor honest, since that file is not measured.

## No settings, one preset

Every channel but the M6+, RMC BFM Play and five of the TF1+ ones is public and free (CStar is Widevine but free, with
no account), and those sign in by a code at play time rather than through a setting. A preset lets the user add the source in one click. The catalog is compiled in rather than fetched: it costs no request, cannot fail, and the services have no
list that covers them all anyway.

## Dailymotion: the browser handshake, not HTTP/1.1 and cookies

The survey recommended fetching the master over HTTP/1.1 with the metadata cookies. A plugin cannot pick the HTTP
version, and re-measuring showed the refusals come from the client's fingerprint: with the host's Chrome handshake
the master answered every time over HTTP/2, while the cookies and a `Referer` made refusals likelier. So the
metadata and the master go with `browser: chrome`, the master with no header at all, and the relay presents the
same handshake.

## Dailymotion: the whole master, through a filtering relay

A single variant plays silent on channels whose audio is in renditions, so the player gets the whole master. Masters
that list two encoders on unrelated timelines play out of sync or silent when a player mixes them, so the relay
filters the master down to one encoder. The cost: the relay passes every segment through `filter` in a fresh
instance; `filter` returns anything that is not a Dailymotion master untouched. The other option, one variant plus
its audio as a `track`, avoids the relay but loses adaptive quality.

## France TV: no relay, a signature kept 5 minutes

The signed master plays directly, with no header, so there is no relay. Its `hdnea` query lasts 10 minutes and the
master is refused after it, while the path token keeps variants and segments playing for 6 hours: keeping the
signature 5 minutes saves two requests when zapping back without ever handing out a dead master.

## DRM only through the host, only where nothing clear exists

Antenne refused DRM until Nightglass could play Widevine itself (contract 0.5.0). It still refuses a protected stream
from a service that also has clear ones (France TV `video.drm`, Dailymotion `protected_delivery`): those are errors,
not a reason to switch to DRM. M6, W9, Gulli, CStar, 6ter and the three RMC channels have no clear live at all, so they are protected channels: the
CDM is Google's, downloaded by Nightglass when the viewer allows it, and Antenne only carries license messages. It
never touches keys or media.

## M6+: the TV pairing code, never a password

M6+ also signs in by email and password (Gigya), but a plugin that keeps a password is one more place it can leak
from. The M6+ smart-TV sign-in needs only a code the viewer enters on m6.fr, then a device id and an account id, which
are not secrets. The cost: one more step the first time, and a box token to renew every 30 minutes.

## M6+: the pairing is checked before each new token

M6+ keeps handing out box tokens and license tokens after the viewer removed the device from their account, so a
token says nothing about the pairing. Antenne asks for the device's paired users before each new token (every 30
minutes at most) and goes back to the code prompt when the account is no longer among them. One more request per
token is the price of honouring a removal.

## M6+: the license token travels in the playback's context

`stream-url` asks for DRMtoday's license token and puts it in `drm.context`, so the first license costs no extra
request and a missing pairing shows as a prompt before the player starts. A token can outlive its use (a long
playback, a renewal): a refused license is retried once with a fresh token.

## RMC BFM Play: the TV device code, never a password

RMC BFM Play also signs in by email and password, but Antenne keeps no password (see M6+ above). The service's TV
sign-in is a device code the viewer enters at connect.rmcbfm.com/device, after which Antenne keeps only the refresh
token. Unlike M6+, that token is the whole sign-in: when the viewer signs the TV out, renewal is refused and Antenne
asks for a code again, so nothing needs checking before each token.

## RMC BFM Play: the play token travels in the playback's context, with its license address

The live's page hands out DRMtoday's play token and the license address together, so `stream-url` puts both in
`drm.context` and `license` sends the message where the service said, provided it is on DRMtoday's host. A refused
license reads the page again for a fresh play token and tries once more.

## TF1+: the TV device code, LCI without one

TF1+ also signs in by email and password on the web, but Antenne keeps no password (see M6+ above): its TV host gives
a device code the viewer confirms at tf1.fr/tv, after which Antenne keeps the TV's refresh token. That token is
replaced at each renewal, so the newest one is always written back, and a refused one is retried with the kept one
before giving up, in case another call renewed it meanwhile. The lookup goes out without a token until a sign-in
exists, so LCI, which TF1+ gives anyone, never asks for a code.

## TF1+: the broadcast feed, with a browser User-Agent

For TF1 and TMC, mediainfo's main address is Broadpeak's ad-insertion feed, behind a 307 and with playlists hours
long; its `fallback` is the broadcast feed, with a one-minute window like the other channels. Antenne plays the
fallback when it is playable: it is what the TNT shows, and its playlists stay small. Novo19 is taken from TF1+, clear,
rather than from Red Bee Media, where it is Widevine. TF1's CDN refuses libmpv's User-Agent, so the playback names a
browser's, which costs nothing and needs no relay.

## Fixed addresses where the survey found static ones

KTO, Gong, viàMaTélé, BIP TV, Tébéo, TéléPaese, Figaro TV and Antenne Réunion serve unsigned, unchanging masters,
found by reading each page. Scraping the pages at play time would trade a rare address change for page layouts
that change more often. Rediscovering them is on the roadmap.

## canalplus.com: the web player's anonymous token, not an account

canalplus.com gives every visitor a Pass token from its public `createToken`, and that token's rights include the
free channels (CStar among them). Antenne asks for that token on each play, as the web player does on each visit, and
keeps nothing: there is no account, no code to enter and no setting. The Pass TV code sign-in exists but is not
needed for CStar.

## CNews stays on Dailymotion

canalplus.com also has CNews, and in the clear. On 2026-12-01 the two were compared (see
[features/canalplus.md](features/canalplus.md)): canalplus.com brings 5.1 sound, audio description, subtitles, an
8-hour window and the native 50 frames a second, but its top picture is 1080p at 4.5 Mbit/s against Dailymotion's
1080p at 7.8 Mbit/s. That is not clearly better, so CNews keeps its Dailymotion live; canalplus.com is the fallback if
that live goes away.

## TNT numbers only where confirmed

The survey's numbers were from memory. Only the national TNT channels get one, confirmed against ARCOM's current
numbering; nothing else is numbered rather than guessed.

## The guide: xmltvfr.fr's file, not a guide of Antenne's own

France TV exposes only what is on now, and Nightglass offers catch-up only from its guide. xmltvfr.fr publishes a
nightly XMLTV of 401 channels receivable in France with a day of past programmes, which Nightglass reads as is: the
plugin only names it and maps ids. iptv-org/epg was the alternative: a scraper to run and host ourselves, trimmed to
Antenne's channels, with nobody else's bandwidth involved. xmltvfr.fr is one person's free service, paid by
donations, with no licence stated for its data, and asks for the compressed files: Antenne names the gzipped France
file, not the raw 68 MB one nor the 782-channel one. If that service goes away or asks clients to stop, the same
`epg-url` and ids can point at a guide built with iptv-org/epg.

## Sources

- [src/dailymotion.rs](../src/dailymotion.rs)
- [src/francetv.rs](../src/francetv.rs)
- [src/catalog.rs](../src/catalog.rs)
- [src/wasm.rs](../src/wasm.rs)
- [src/m6plus.rs](../src/m6plus.rs)
- [src/rmc.rs](../src/rmc.rs)
- [src/canalplus.rs](../src/canalplus.rs)
- [src/tf1plus.rs](../src/tf1plus.rs)
