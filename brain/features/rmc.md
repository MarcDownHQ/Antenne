# RMC BFM Play lives

RMC Story, RMC Découverte and RMC Life (TNT 23, 24 and 25). Their lives exist only as Widevine HLS, so they are the
catalog's `protected` channels, like the M6+ ones: Nightglass greys them out until the viewer turns on protected
content, then plays them through its relay, which gets the keys through Antenne's `license` export. Each entry
carries its RMC BFM Play page id (`rmc_story`, `rmc_decouverte`, `rmc_life`).

## Signing in: a TV device code

Antenne signs in as an RMC BFM Play TV and never sees a password. `rmc::session`, at the start of every play:

1. The access token: kept in memory until a minute before it expires (1 h). With it, nothing else is asked.
2. The refresh token: kept on disk (`rmc:refresh`) once signed in. It buys a new access token from
   `connect.rmcbfm.com/oauth2/token`; a newer refresh token in the answer replaces the kept one. A refused refresh
   token (400 or 401: the viewer signed the TV out, or it expired) is dropped with everything else, and the viewer is
   asked for a code again.
3. Without a refresh token, Antenne asks the service for a device code and fails with `action-required`: "Sign in to
   RMC BFM Play with this code", `https://connect.rmcbfm.com/device?user_code=<code>` (the page opens with the code
   filled in), the code, and `retry-in` the polling interval the service gives (5 s). The device code, the code and
   the interval are kept on disk (`rmc:code`) for as long as the service says the code lives (900 s), so a code
   entered while the app was closed still counts. Each later call polls with the device code: still waiting, the same
   prompt; forgotten (400), a new code; approved, the refresh and access tokens.

## Playing

`rmc::resolve`:

1. The live's page, `bff.rmcplus.fr/v1/page` for the page id and the Android TV model, with the access token as the
   bearer. The page gives its `video` only to a signed-in account; without it (or on a 401 or 403), the access token
   is dropped and renewed once, and a second miss is `auth-failed`.
2. The playback: the `video.url` HLS master, no headers, no relay, and `drm` with Widevine, HLS, no certificate, no
   `pssh` (each media playlist's `EXT-X-KEY` has one), and a context of `{"service": "rmc", "channel", "license",
   "token"}`: the page id, the page's Widevine license address and its play token. A video that is not HLS, or whose
   license address is not on DRMtoday's host, is an error.

`rmc::license` posts the CDM's message as is to the context's license address with the play token, through the same
DRMtoday code as M6+ (`src/drmtoday.rs`). The address asks for `specConform=true`, so the answer is the bare license;
a JSON answer is unwrapped as for M6+. A refused message reads the page again for a fresh play token and tries once
more. `provider::license` picks RMC BFM Play by the context's `service` and M6+ otherwise.

## What plays

On 2026-11-30 the three channels **played through Nightglass #48's CDM decoder** (`13d3828`, debug build, Google's
Linux CDM 4.10.3112.0, Xvfb with software OpenGL), with the owner's RMC BFM Play account; every TV and web session
made for the check was revoked afterwards.

- **Sign-in.** The app showed the code and the link; once the code was confirmed, the channel played on its own 2 s
  later, without playing it again.
- **Each channel, 1080p** (the app picks the 1080p variant): the picture moves, the sound plays, mpv's `avsync` stayed
  under 4 ms.
- **RMC Story for 13 minutes**: no stall, no drift (media time kept to wall time), `avsync` at most 10 ms, 27 frames
  dropped out of about 19,400, most while the CPU was sampled. Its playlist had no discontinuity in that time.
- **RMC Découverte across a splice.** Its playlist carried two `EXT-X-DISCONTINUITY` tags where Broadpeak cut the
  segments to 6.12 s and 5.36 s. Six seconds in, the decoded video's timestamps stepped back by 0.6 s (mpv: "Invalid
  video timestamp: 5.96 -> 5.36"), sound and picture drifted 1.2 s apart, and mpv caught up on its own within 10 s.
  Nightglass #48 does not handle `EXT-X-DISCONTINUITY` yet (see [TODO.md](../../TODO.md)). A second run that crossed
  no splice was clean.
- **Signing the TV out** (revoking the refresh token): the next play asked for a new code.

CPU at 1080p, in % of one core, over 30 s: CDM helper (`nightglass-widevine`) 11.9, the relay's workers 1.9, mpv's
own threads 1.3, WebKit 3.5, and the app's main thread 83.2, mostly the software OpenGL of the test display, as for
M6+ (see [m6plus.md](m6plus.md)).

## Sources

- [src/rmc.rs](../../src/rmc.rs)
- [src/drmtoday.rs](../../src/drmtoday.rs)
- [src/catalog.rs](../../src/catalog.rs)
- [src/provider.rs](../../src/provider.rs)
