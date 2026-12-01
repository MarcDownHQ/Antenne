# Glossary

**Master**: an HLS playlist listing variants (`#EXT-X-STREAM-INF`) and, on some streams, audio or subtitle
renditions (`#EXT-X-MEDIA`). What a player opens first.

**Variant**: one quality of a stream, a media playlist named by the master. On many Dailymotion lives a variant is
video only.

**Rendition**: an alternative track a master names with `#EXT-X-MEDIA`, grouped by `GROUP-ID`; a variant's `AUDIO`
attribute names the audio group it plays with.

**Ladder**: the set of variants a master lists, from the smallest to the tallest. A cut-down ladder stops at 480p
where the full one reaches 1080p.

**Encoder**: on Dailymotion, the source a set of variants and renditions comes from. A master can list a primary and
a backup encoder; the backup's URIs carry another video id and its audio groups end in `-backup`.

**Relay**: Nightglass fetching a stream on the player's behalf and serving it on 127.0.0.1, with the headers and the
browser handshake the playback asks for.

**Filter**: the `filter` export; with `relay.filter`, every answer of the relayed stream passes through it.

**Browser handshake**: a request sent with a real browser's TLS and HTTP/2 fingerprint (`browser` in the WIT), not
just its User-Agent.

**Source**: in `catalog.rs`, how a channel's live is found: a Dailymotion video, a France TV broadcast id, a BFM
page, an API, a fixed address.

**si_id**: France Télévisions' broadcast id, a UUID, the key to k7.

**k7**: France TV's video descriptor service (`k7.ftven.fr`), which names a live's untokenised manifest.

**hdfauth**: France TV's token service (`hdfauth.ftven.fr`), which signs a manifest address.

**Embedder**: the page a Dailymotion video claims to be embedded in (`embedder=`); owners that restrict embedding
only serve pages of their own site.

**TNT**: French digital terrestrial television; its channel numbers are set by ARCOM, the regulator.

**Protected channel**: a channel whose live is encrypted with Widevine (`protected` in the WIT). Nightglass plays it
only once the viewer allows protected content, with Google's CDM.

**CDM**: Content Decryption Module, Google's Widevine library that Nightglass downloads and runs; it turns a license
into keys. Antenne only relays its messages.

**License token**: DRMtoday's "upfront" token for one account and one M6+ channel, sent as `x-dt-auth-token` with
every license request.

**Pairing code**: the five letters M6+ gives a TV, which the viewer enters at m6.fr/device-pairing to link that TV to
their account.

**Box token**: the 30-minute JWT M6+ gives a paired TV (`getJwt`), sent as a bearer token to its other services.

**Device code**: RMC BFM Play's TV sign-in. The TV gets a `device_code` it keeps to itself and a `user_code` (like
`434-JWP`) the viewer enters at connect.rmcbfm.com/device; once they did, polling with the device code gives the
TV its tokens.

**Refresh token**: the long-lived, opaque token RMC BFM Play gives a signed-in TV, which buys a new one-hour access
token. Antenne keeps it on disk; revoking it signs the TV out.

**Play token**: DRMtoday's token for one RMC BFM Play live, handed out with the live in its page, valid 24 h and sent as
`x-dt-auth-token` with every license request of that live.

**Pass token**: canalplus.com's identity token. Its public `createToken` gives one to any visitor, anonymous, with the
rights of free TV; `InitLiveTV` takes it.

**EPG id**: canalplus.com's channel number in its live TV (CStar 513, CNews 480), the key to a channel in `InitLiveTV`.

**Live token**: canalplus.com's token for one live TV session, from `InitLiveTV`, sent with every license request of
that session.
