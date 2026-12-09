# TF1+ lives

TF1, TMC, TFX, TF1 Séries Films, Novo19 and LCI (TNT 1, 10, 11, 20, 19 and 15). TF1+ hands out their lives as clear
HLS, so they are ordinary channels, not `protected`: no CDM, no relay, no `license`. LCI needs no account; the five
others need a free TF1+ one. Each entry carries its mediainfo live id (`L_TF1`, `L_TMC`, `L_TFX`,
`L_TF1-SERIES-FILMS`, `L_NOVO19`, `L_LCI`). Novo19 also has a Widevine live at Red Bee Media; TF1+'s clear one is
used instead. The replays share the sign-in and the mediainfo call (`tf1plus::delivery`), in DASH with Widevine:
see [tf1-replay.md](tf1-replay.md).

## Signing in: a TV device code

Antenne signs in as a TF1+ TV and never sees a password. `tf1plus::session`:

1. The access token: kept in memory until a minute before it expires (12 h). With it, nothing else is asked.
2. The refresh token: kept on disk (`tf1:refresh`) once signed in. It buys a new access token from the TV host's
   `oauth2`, and the answer always carries a new refresh token, which replaces the kept one: the old one is refused
   from then on. A refused refresh token is first checked against the kept one, in case another call has just
   replaced it; otherwise (400, 401 or 403: the viewer disconnected the TV, or it expired) it is dropped with
   everything else, and the viewer is asked for a code again.
3. Without a refresh token, Antenne asks for a device code, with a fresh random `funnel_id`, and fails with
   `action-required`: "Sign in to TF1+ with this code", `https://www.tf1.fr/tv?user_code=<code>` (the page opens with
   the code filled in), the code (`NNNN-NNNN`), and `retry-in` the polling interval the service gives (10 s). The
   device code, the code, the interval and the funnel id are kept on disk (`tf1:code`) for as long as the service
   says the code lives (300 s), so a code entered while the app was closed still counts. Each later call polls with
   the device code: still waiting (403 `authorization_pending`), the same prompt; expired, used or refused (400, 401,
   or another 403), a new code; confirmed, the refresh and access tokens.

## Playing

`tf1plus::resolve`:

1. The lookup, `mediainfo.tf1.fr/mediainfocombo/<live>?context=MYTF1&format=hls`, with the access token as the bearer
   once a sign-in exists (a kept access or refresh token), and without one before. So LCI plays without ever asking
   for a code.
2. A refused lookup (`delivery.code` not 200) drops the access token and tries once more with a renewed one, or,
   without a sign-in, starts one: the five channels that need an account show the code then. A second refusal is an
   error naming the service's reason (`Permission insuffisante`, ...).
3. The playback: `delivery.fallback.url` when the fallback is playable, else `delivery.url`; an address that is not
   `https` is an error. TF1 and TMC are then the broadcast feed rather than Broadpeak's ad-insertion one, whose
   playlists are a few hours long and which sits behind a 307. No relay, no `drm`, and one header, the browser
   `User-Agent`: TF1's CDN refuses libmpv's, which is what Nightglass's player sends otherwise.

The address carries a delivery token valid 4 h; a play longer than that was not observed (see `TODO.md`).

## What plays

On 2026-12-01 the six channels **played in Nightglass** (`3a75429`, master, debug build, Xvfb with software OpenGL),
with the owner's TF1+ account; every TV and web session made for the check was disconnected afterwards.

- **LCI before any sign-in**: played at once, no code asked.
- **Sign-in.** Playing TF1 showed "Sign in to TF1+ with this code", the `tf1.fr/tv` link and the code; once it was
  confirmed, TF1 played on its own 5 s later, without playing it again.
- **Each channel**: TF1, TMC, TFX and TF1 Séries Films at 720p, Novo19 at 1080p, LCI at 720p. The picture moves, the
  sound plays (RMS 877 to 1995 on a null sink), mpv's `avsync` median a few microseconds; its peaks (up to 47 ms)
  come with the frames the software renderer drops.
- **TF1 for 5 minutes**: no stall (305 s of media in 306 s), `avsync` median 0.004 ms, 95th percentile 22 ms.
- **A fresh start** of the app played the next channel without a code: the kept refresh token was renewed (the
  account's TV session stayed the same, its last use moving forward).
- **Signing out.** Disconnecting the TV in the account's "Appareils connectés", then starting the app again, brought
  the code back.

mpv logs a few `Packet corrupt` and `Invalid NAL unit size` lines in the first second of each channel, while it
probes the renditions, then none.

## Sources

- [src/tf1plus.rs](../../src/tf1plus.rs)
- [src/catalog.rs](../../src/catalog.rs)
- [src/provider.rs](../../src/provider.rs)
- [src/host.rs](../../src/host.rs)
- [tests/fixtures/](../../tests/fixtures/README.md)
