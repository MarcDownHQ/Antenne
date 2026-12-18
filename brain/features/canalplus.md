# canalplus.com (CStar)

CStar (TNT 17, EPG id 513) plays from canalplus.com's own live TV, with no account. canalplus.com gives every
visitor an anonymous Pass token whose rights include its free channels; CStar is one of them, as Widevine DASH. The
old Dailymotion live of CStar is disconnected. What the service answers is in
[services.md](../architecture/services.md#canalpluscom).

## Resolving a live

`canalplus::resolve` makes three requests on each play and keeps nothing:

1. `createToken` with the web player's form: an anonymous Pass token.
2. `InitLiveTV` with that token, a random user key id (a UUID) and a device key id (`<milliseconds>-<12 hex>`, as the
   web player makes them up): the live token, the RMU token and the channel list. The channel is found by its EPG
   id; one whose `AccessRights.NoAccess` is not `"false"` is an error ("needs a subscription").
3. The channel's `WSXUrl` with the RMU token: the stream route, whose `primary` address is the DASH manifest (8 hours
   of DVR). The ad-switched manifest is not used.

The playback carries `drm` (DASH, no certificate, no pssh) and a context holding the EPG id, the live token and both
key ids. Antenne's catalog has the channel as `protected`.

## Licenses

`canalplus::license` wraps the CDM's message in base64 in canalplus.com's JSON (`EpgId`, `LiveToken`, the two key
ids, `Mode: "MKPL"`) and posts it to the Widevine license job; the answer's `LicenseInfo` is the base64 license. A
refusal comes as a 200 with `Status: "-1"`: Antenne resolves the channel again for a fresh live token and asks once
more, then gives up with the service's `TechnicalStatus`. `provider::license` picks canalplus.com by the context's
`service`.

## What plays

On 2026-12-01, through a clean build of Nightglass master (`3a75429`): its plugin host loaded `antenne.wasm`, the
relay opened CStar through Google's Linux CDM 4.10.3112.0 and its decoder.

- **Startup**: resolved in 0.4 s, the license and the decoded stream open in 2.5 s, first picture after 2.6 s.
- **The keys**: the license holds the audio key and the 540p key only. The 720p and 1080p keys are not in it, so
  Google's desktop CDM gets CStar at 540p (960x540, 25 frames a second, 2.1 Mbit/s).
- **540p for 94 s** (the cap of a small multi-view tile): 2346 pictures, none out of order, no gap over 40 ms, the
  picture moving and the sound at a mean of -25 dB.
- **720p or 1080p** (a large tile, the full player): the decoder refuses every picture ("No key for ...") and nothing
  plays, with no error, for over two minutes. Nightglass has to pick a representation its license covers (see
  [TODO.md](../../TODO.md)).

## Catch-up

The `primary` manifest keeps the last 8 hours (`timeShiftBufferDepth` PT8H), one period timed by a
`SegmentTimeline` per adaptation set, no splice. CStar's catalog entry carries `catchup-window: 28800`, and
`catchup-url` resolves the live as for playing it, then marks the manifest's address with
`antenne_window=<start>-<end>` (Akamai ignores it) and asks for a relay with the filter on, the `drm` unchanged.

`filter` on the marked manifest (`mpd::cut`) keeps, in each set, the segments that overlap the window, and makes the
manifest static: `type="static"`, no `availabilityStartTime`, `minimumUpdatePeriod` or `timeShiftBufferDepth`, the
period starting at 0 and each template's `presentationTimeOffset` moved to the window's start. Its
`mediaPresentationDuration` reaches the end of the longest set's last segment, since Nightglass drops a segment that
ends past it. Segments, named relative to the manifest, carry no mark and pass through.

A programme still on is cut at the newest segment when it is opened: Nightglass plays a dynamic manifest from its live
edge only, so "Watch from the start" plays up to that moment and stops (see [TODO.md](../../TODO.md)).

## CNews: compared, kept on Dailymotion

canalplus.com also has CNews (EPG 480), clear, for anonymous visitors. On 2026-12-01:

| | canalplus.com | Dailymotion (`x3b68jn`) |
| --- | --- | --- |
| Format | DASH, clear | HLS, clear |
| Top picture | 1080p, 50 frames a second, 4.5 Mbit/s (720p and 540p at 25) | 1080p "@60", 7.8 Mbit/s (720p, 480p "@60", 288p, 180p) |
| Sound | EC-3 5.1 and AAC stereo, with audio description | AAC stereo |
| Subtitles | Two TTML tracks | None |
| Window | 8 hours (`primary`), 5 minutes (`nodvr`), 1.92 s segments | 4799 segments listed |
| DRM | None | None (`protected_delivery` false) |
| Startup and reliability | Three requests before the manifest, none refused in the probes | Metadata then a signed master, refused about one fetch in twenty (see [dailymotion.md](dailymotion.md)) |

canalplus.com's picture is the broadcaster's own frame rate and its sound is richer, but its top picture has 40%
less bitrate. Not clearly better, so CNews stays on Dailymotion (see [decisions.md](../decisions.md)).

## canalplus.com's other free channels

As facts only, none in the catalog. An anonymous visitor's list (group 1 of `InitLiveTV`) also gives CANAL+ en clair
(EPG 601, clear: the free slots of CANAL+), CNews Prime (1172), Europe 1 TV (1173, clear), Sport+ (72), After Foot TV
(1215), CANAL+LIVE 19 (1153) and Red Bull TV (1211). The rest are encrypted and were not played.

## Sources

- [src/canalplus.rs](../../src/canalplus.rs)
- [src/mpd.rs](../../src/mpd.rs)
- [src/catchup.rs](../../src/catchup.rs)
- [tests/fixtures/canalplus-dvr-cstar.mpd](../../tests/fixtures/canalplus-dvr-cstar.mpd)
- [src/host.rs](../../src/host.rs)
- [src/catalog.rs](../../src/catalog.rs)
- [src/provider.rs](../../src/provider.rs)
