# M6+ lives

M6, W9, Gulli and 6ter. Their lives exist only as Widevine DASH, so they are the catalog's `protected` channels:
Nightglass greys them out until the viewer turns on protected content (which downloads Google's CDM), then plays
them through its relay, which gets the keys through Antenne's `license` export. Google's desktop CDM releases their
video only decoded, so the relay sends it through the CDM's own decoder and hands mpv the pictures with the
decrypted sound (Nightglass PR #48). Each
entry carries its M6+ channel code (`M6`, `W9`, `gulli`, `6T`).

## Signing in: a TV pairing code

Antenne registers as an M6+ smart TV and never sees a password. `m6plus::session`, at the start of every play:

1. The device id: a random UUID kept on disk (`m6:device`), made on the first play.
2. The account: kept on disk (`m6:account`) once paired. Without it, Antenne asks M6+ for a pairing code and fails
   with `action-required`: "Sign in to M6+ with this code", `https://www.m6.fr/mon-compte/synchroniser-mon-compte`,
   the code, and `retry-in` 3 (the TV apps poll every 3 s). The code is kept 300 s, on disk, so a code entered while
   the app was closed still counts. Each later call asks M6+ about that code: still waiting, the same prompt;
   forgotten (404), a new code; paired, the account it names.
3. The box token: a JWT for the device and the account, kept in memory until a minute before it expires (30 minutes).
   A new one comes from `getJwt`; there is no refresh token. Before asking, Antenne checks the account is still among
   the device's paired users: M6+ keeps handing out tokens, and license tokens, after the viewer removed the pairing,
   so this is the only way to notice. A removed pairing drops the account and brings the prompt back.

Every call to the users and auth services is signed: an HMAC-SHA1, keyed by the TV apps' public salt, of the path,
the body's fields sorted and URL-encoded, and the minute (see [services.md](../architecture/services.md)).

## Playing

`m6plus::resolve`:

1. The session, as above.
2. The live: the TV middleware lists the channel's assets; Antenne takes the `delta_dashcenc_h264` one marked `hd`,
   else any of that type. The Yospace (`noyo_*`) ones go through an ad server that does not resolve from France.
3. The license token: DRMtoday's upfront token for the account and the channel (`dashcenc_<code>`), asked with the box
   token. A 401, 403 or 498 drops the box token and asks once more with a new one.
4. The playback: the manifest, no headers, no relay, and `drm` with Widevine, DASH, no certificate, no `pssh` (the
   manifest has both), and a context of `{"channel", "token"}`.

`m6plus::license` posts the CDM's message as is to DRMtoday with the token from the context. DRMtoday answers JSON
whose `license` is the license in base64; Antenne returns the decoded bytes (a non-JSON answer passes as is). A
refused message gets one more try with a fresh token, for a playback that outlived its token. A refusal is told with
the HTTP status and DRMtoday's `x-dt-resp-code`. A replay's context names its `video` instead of a `channel`, and
a fresh token is asked for that video ([m6replay.md](m6replay.md)). The service certificate needs nothing special:
the CDM's certificate request goes the same way.

## What plays

On 2026-11-26, a Nightglass build of PR #48 with Google's Linux CDM 4.10.3112.0 (software, L3) got a usable key from
DRMtoday for each of the four channels, and Antenne's side (pairing, upfront token, license) worked end to end. They
did **not** play on that build: the CDM answers `kNoKey` to any video sample of several subsamples and releases video
only through its decoder. The four channels showed pictures and sound then only through a temporary shim, outside
Antenne, that merged each sample's protected ranges into one; that shim was a workaround of the CDM's rule, never
shipped.

Nightglass PR #48 plays such video through the CDM's decoder (`DecryptAndDecodeFrame`, CPU only), with the sound
on the decrypt-only path. On 2026-11-29 that path was checked on Axinom's public Widevine DASH test vector.

On 2026-11-30 the four channels **played through Nightglass #48's CDM decoder** (`67ae4bf`, debug build, Google's
Linux CDM 4.10.3112.0, Xvfb with software OpenGL), with the owner's M6+ account; the pairing was removed afterwards.

- **Pairing.** The app showed the code; once it was approved, M6 played on its own within 7.5 s, without playing the
  channel again.
- **M6 alone, 1080p** (`video-1920x1080-5000kbs`): first picture 2.4 s after the app started, pairing already
  approved. The picture moves, the sound plays, mpv's `avsync` stayed under 10 µs over 92 one-second samples, and
  no frame was dropped.
- **Multi-view, 4 tiles** (the app picks the 640x360 renditions): M6, W9, Gulli and 6ter all play. First picture
  after the app started, the tiles opening one after the other: M6 2.7 s, 6ter 3.0 s, W9 6.2 s, Gulli 7.7 s.
  `avsync` at most 9 ms, no frame dropped.

CPU, in % of one core, measured over 30 s:

| | M6 1080p | 4 tiles |
| --- | --- | --- |
| CDM helper (`nightglass-widevine`, one per stream) | 15.7 | 8.1 (all four) |
| Relay (the app's async workers) | 2.2 | 4.7 |
| mpv's own threads (demux, stream read, audio) | 1.1 | 3.2 |
| App main thread (mpv's picture drawn by software OpenGL, and the window) | 77.5 | 93.7 |
| WebKit page | 2.5 | 1.4 |

The main thread is mostly the software OpenGL of the test display, not the decrypting: in the same setup, the clear
France 2 at 1080p took 62.2 % there and four clear France TV tiles 81.9 %.

## Sources

- [src/m6plus.rs](../../src/m6plus.rs)
- [src/catalog.rs](../../src/catalog.rs)
- [src/provider.rs](../../src/provider.rs)
