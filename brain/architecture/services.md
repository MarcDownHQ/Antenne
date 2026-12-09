# The services

What each service answers, as observed by probing it from a residential connection in France. The first survey was
written on 2026-11-20 as a factual spec of requests and answers; building Antenne the same day re-checked every
fact the code relies on and corrected a few (marked **Corrected**). A service can change any day: when one breaks,
probe it again and update this page with the date.

"Browser UA" below means a desktop Chrome User-Agent string (`host::BROWSER_UA`).

## Dailymotion

**Metadata**: `GET https://www.dailymotion.com/player/metadata/video/<id>?embedder=<page, URL-encoded, or empty>`
with `Referer: https://www.dailymotion.com/`. JSON, always 200:

- `qualities.auto[0].url`: the HLS master, `https://cdndirector.dailymotion.com/cdn/live/video/<id>.m3u8?sec=<signed>&dmTs=…&dmV1st=…`.
- `protected_delivery`: false for every live here.
- `error` instead of `qualities` when it cannot play, with `title` and `raw_message`: "Live déconnecté" (exists,
  not broadcasting), "Contenu non disponible" (embedding restricted: pass `embedder` with a page on the owner's
  site), "Contenu privé." (wrong embedder).
- Sets `v1st`, `ts` and `dmvk` cookies, which `dmV1st` and `dmTs` echo.

**Master**: a refused fetch is a 403 `text/html` with `X-Error-Code: E005`.

- **Corrected.** The survey measured HTTP/1.1 with the metadata cookies as reliable and HTTP/2 as nearly always
  refused, with curl. With a browser's TLS and HTTP/2 handshake (wreq emulating Chrome 149 or Firefox 151, as the
  Nightglass host does), the master answered 200 on 35 of 35 fresh metadata with Chrome and 12 of 12 with Firefox,
  over HTTP/2, with no extra header. Adding the metadata cookies made it fail (1 of 12); adding a `Referer` made it
  worse (9 of 23). The app's own client without the handshake got 4 of 23 (16 of 23 with a browser UA and a
  `Referer`). curl over HTTP/1.1 needs a browser UA: curl's own is always refused.
- A signed master that answered 200 still answers 403 about once in twenty fetches at random, and the next fetch of
  the same address succeeds (12 refusals in 244 fetches, over 40 sequences of repeated fetches).
- **Seen live.** Some signed addresses list a cut-down ladder (240p to 480p) and keep listing it on every fetch;
  fresh metadata gives a full one (CNews: 6 then 10 variants). How often varies: that afternoon, CNews gave the
  full ladder on 1 fresh metadata in 19, so three tries mostly end on 480p.

**Master shapes**:

- Audio muxed in the variants, no `EXT-X-MEDIA` (T18, L'Équipe, Fun Radio, B Smart, local stations).
- Audio in `EXT-X-MEDIA:TYPE=AUDIO` renditions, groups `group_A1` (64 kb/s, 240p and 380p) and `group_A2`
  (128 kb/s, 480p and up), `NAME` `fre` or `und`, no `LANGUAGE`. The video variants have no audio: one alone plays
  silent.
- Primary and backup encoders side by side: every variant twice with the same attributes, the backup's audio groups
  suffixed `-backup`, its URIs under another video id (CNews `x3b68jn` and `x5idxxp`, RTL2 `x2tzzpj` and `x7rkbk4`,
  Fun Radio `xxtuy6` and `x7rk9ec`). The two encoders run on unrelated timelines (media sequence numbers far apart,
  `PROGRAM-DATE-TIME` seconds to hours apart). Masters have also been reported with two encoders and no suffix,
  told apart only by the audio `NAME` (`und` against `fre`).
- URIs are absolute, on `live*.<region>.cf.dmcdn.net/sec2(<token>)/…/<video id>/…`, often with a `#cell=` fragment.
  Media playlists are fMP4 (`.m4s`), 3 s segments, with `PROGRAM-DATE-TIME`, no key; they and the segments need no
  header or cookie.

**Lives on an account**: `GET https://api.dailymotion.com/user/<name>/videos?fields=id,title,onair&flags=live` lists
an account's lives and backups; `live_onair=1` only those on air (for CNews it returned only the backup).

## France Télévisions

**Country**: `GET https://geoftv-a.akamaihd.net/ws/edgescape.json` (301 to `geo-info.ftven.fr`) gives
`reponse.geo_info.country_code`.

**Descriptor (k7)**: `GET https://k7.ftven.fr/videos/<si_id>?country_code=<cc>&os=ios&capabilities=drm&diffusion_mode=tunnel_first&offline=false`
with a browser UA. `os=ios` gives HLS. Under `video`: `url` (untokenised, 403 alone), `format` (`hls`), `drm`
(false for every live here), `token` (today the string `https://hdfauth.ftven.fr/esi/TA?format=json`; formerly an
object with an `akamai` URL), `workflow` `token-akamai`. A viewer outside the rights area gets HTTP 422 with
`{"code":2009,"message":"Il semblerait que vous soyez dans une zone où nous n'avons pas les droits de diffusion (France hexagonale)",…}`
(six La 1ère stations from mainland France). **Corrected**: Wallis et Futuna La 1ère, which the survey saw playing
from mainland France, was refused the same way on every call later that day.

**Signature**: `GET <token URL>&url=<URL-encoded video.url>`. With `format=json` the answer is `{"url": "…"}`,
without it the bare address. The signed address adds a path segment (base64 of `exp=…~acl=/*~hmac=…`) and a
`?hdnea=exp=…~acl=/*~hmac=…` query.

- **Corrected.** The two tokens differ: the path token expires after 6 hours, the `hdnea` query after 10 minutes
  (600 s). Two minutes past the query's expiry, the master answered 403 (with or without the query), while a
  variant playlist (with or without the query) and its segments still answered 200. A playback keeps going; a
  signed master is only reusable for a few minutes.

**Streams**: HLS, 6 variants up to 1080p, audio in renditions (`fr`, plus `qaa` original version and `qad` audio
description on the main channels), subtitles, TS segments with clear-key AES-128 (keys fetchable with a plain GET).

**Lists**: `GET https://api-mobile.yatta.francetv.fr/generic/directs?platform=apps` lists every national live with
`si_id`, label and images (`logo` and `carre` on `medias.france.tv`; none for the france.tv-only channels), plus
one-off events with neither `channel` nor `partner`. No channel numbers.

**Replays** (observed 2026-12-05, `api-mobile.yatta.francetv.fr/apps/…?platform=apps`, browser UA):

- `channels/<channel>` (`france-2`, `france-3`, `france-4`, `france-5`, `franceinfo`, `la1ere`; `generic/channels`
  lists them) is the channel's page, 0.5 to 1 MB: `collections`, each with `items` of type `program` (`label`,
  `program_path`, `description`, `images`), `unitaire` (a standalone video: `title`, `si_id`, `duration`,
  `broadcast_begin_date`, `end_date`, HTML `description`) or `integrale` (one broadcast). France 2 showed 58
  programmes and 8 standalone videos, France 4 51 and 41.
- `program/<program_path>` is a programme's page, up to 3 MB: `label`, and `collections` of type `playlist_video`
  holding `integrale` items (Journal 20h00: one collection of 250; Astrid et Raphaëlle: one per season, with `season`
  and `episode`), others of `extrait` items, and `playlist_mixed` or `playlist_to_discover` suggestions. An unknown
  path answers 200 with `label: null` and no item. Each `integrale` has its `si_id`, `title`, `broadcast_begin_date`,
  `duration` and `end_date` (the end of its availability: 30 days for Journal 20h00, until 2030 for some fiction).
- Images: `images` of types `vignette_3x4`, `vignette_16x9`, `carre`, `background_16x9` and more, each with
  `urls` by width (`w:400`, `w:800`, ...) on `medias.france.tv`.
- A replay's `si_id` goes through k7 and hdfauth exactly like a live: `is_live: false`, `format` `hls`, `drm`
  false for a news broadcast, a fiction episode and a standalone film, `video.url` on `cloudreplay.ftven.fr`,
  signed with the same two tokens. `os=android` gives DASH instead.
- (observed 2026-12-09) `channels/<page>` answers for far more than the channels: La 1ère's stations
  (`la1ere_guadeloupe`, the `region_path` of the `region` items of `channels/la1ere`), the partners (`lcp`,
  `public-senat`, `tv5-monde`, `france-24`, `ina`, `radio-france`, `arte`), `slash`, `sport`, `enfants` (Okoo) and
  `spectacles-et-culture` (Culturebox: `www.france.tv/okoo/` and `/culturebox/` 301 to these), and the categories
  (`series-et-fictions`, `documentaires`, `films`, `jeux-et-divertissements`, `info`, `societe`, `mieux`), 0.2 to 2.7
  MB each. An unknown page answers 200 with an empty `item` and no collection (`okoo`, `culturebox`, `tv5monde`).
  `categories/<category>` is the same page plus `sous_categorie` items (`url_complete`
  `series-et-fictions_series-policieres`), each a page of its own under `channels/`. Collections hold at most 20 to
  25 items; no page, query or `www.france.tv` address lists all programmes A to Z (`programmes-a-z`,
  `toutes-les-emissions` and the like answer 404; `toutes-les-videos` is a paged list of recent videos).
- (observed 2026-12-09) A `program` item names its brand in `channel` (a string: `france-2`, `la1ere/guadeloupe`,
  `france-3/grand-est`) or, for a partner, `partner` (`{"partner_path": "tv5-monde"}`); its `program_path` starts
  with the same brand (`tv5-monde_en-haute-mer`, `la1ere_guadeloupe_guadeloupe-soir-19h30`) or with a category
  (`documentaires_documentaires-sport_…`). A `unitaire` names it in `channel.channel_path` or
  `partner.partner_path`, or not at all. Some `unitaire` items are episodes (with `season` and `episode`), and
  some programmes type their episodes `unitaire` inside `playlist_video`.
- (observed 2026-12-09) The partners' videos are on France TV's own CDN (`cloudingest.ftven.fr/<partner>/…`) and
  play through k7 and hdfauth like the rest, `drm` false: Arte, TV5Monde, INA, LCP, Public Sénat, France 24 and
  Radio France. Videos marked `login: true` played without an account. Arte's programmes on france.tv are arte's
  own catalogue (six titles picked from it were all found by arte.tv's search).

**Live window** (observed 2026-12-05): a France 2 live variant lists 1875 segments of 7.68 s, the last 4 hours, with
one `PROGRAM-DATE-TIME` at its head. Asking for a time range with `vbegin`/`vend`, `t` or `start`/`end` (Unix
seconds or ISO times) changed nothing: the whole 4 hours came back.

## BFM

`GET https://www.bfmtv.com/<path>` (for example `en-direct/`, `economie/en-direct/`, `en-direct/bfm2/`,
`lyon/en-direct/`). The `bitmovin-player-container` div carries `data-video-url`, the master on
`live-cdn-<code>-euw1.<brand>.bct.nextradiotv.com/master.m3u8`. An unknown path is a 404 page that still names the
national master. `en-direct/bfm2` 301s to `en-direct/bfm2/`. **Seen live**: the master now 307s to a per-session
address (`?bpkio_sessionid=…`); 4 variants up to 540p, muxed audio, TS.

## The other players

- **Kick**: `GET https://kick.com/api/v2/channels/<slug>/info` with `Accept: application/json`,
  `Referer: https://player.kick.com/`, browser UA. `playback_url` is an AWS IVS master with a `token` JWT;
  `livestream` is null when off air; an unknown slug is a 404. TG+ is `tgplus`.
- **Equidia**: `GET https://api.equidia.fr/api/public/racing/equidia-mobileapp-ios-1/<feed>` with
  `User-Agent: Equidia/6036 CFNetwork/1220.1 Darwin/20.3.0` and `Referer: https://fr.equidia.app/`. `primary`
  (formerly `stream_url_pri`) and `backup` are signed hexaglobe addresses. Feeds `equidia-live2`,
  `equidia-racingtrot`, `-racingmag`, `-racinggalop`, `-racing1` to `-racing8`: all answered 200.
- **EasyBroadcast**: `GET https://<tenant>.player.easybroadcast.io/api/events/<event>` gives `stream` and
  `token_authentication`. **Corrected**: a JSON boolean (`false` for TVR), where the survey saw the string
  `"False"`. With tokens on, `https://token.easybroadcast.io/all?url=<stream>` returns a query to append (not
  exercised).
- **`HDR_VISIO`**: the page's `HDR_VISIO` div (double or single quoted class) has
  `data-url="/visionneuse/visio_v9_js.php?key=live1&amp;habillage=<n>"`; that path plus `&mode=html` returns JSON
  whose `files.auto` is a DASH manifest on `*.live-kd.com`; `playlist.m3u8` in place of `manifest.mpd` serves HLS.
  viàVosges (`/Direct.html`, `habillage=2`) and TV7 Colmar (home page, `habillage=0`).
- **Ultimedia (Digiteka)**: the player page has `<script id="dtkplayer-conf" type="application/json">`, the live
  at `video.src.live.src`. 20 Minutes TV's player is
  `https://www.ultimedia.com/deliver/generic/iframe/mdtk/01521514/zone/1/showtitle/1/src/qvrlxxf`.
- **TV Monaco**: `GET https://videos.tvmonaco.com/api/media/v7/media/le-direct` with
  `Referer: https://videos.tvmonaco.com/content/le-direct` gives `external_stream.url` (an okast master) and
  `external_stream.epg_url` (an XMLTV file).
- **Fixed addresses**, all answering a master on 2026-11-20: KTO, Gong, viàMaTélé, BIP TV, Tébéo, TéléPaese (a media
  playlist, no master), Figaro TV Île-de-France, Antenne Réunion, TVR's EasyBroadcast stream, 20 Minutes TV. On 2026-12-09 TéléPaese's
  address answered 404 and its sites were parked, and k7 refused Réunion La 1ère from mainland France like the other
  La 1ère stations.

## M6+

Observed on 2026-11-26 with the owner's free M6+ account. These lives are Widevine only; there is no clear variant.

**Lives**: `GET https://hbbtv.middleware.6play.fr/6play/v2/platforms/smarttv/services/6play/live?channel=<code>`
with `X-Customer-Name: m6web` (no sign-in needed, the answer is the same with a box token). Codes `M6`, `W9`,
`gulli`, `6T`, comma-separated for several. `<code>[0].live.assets[]` has `type`, `video_quality` and
`full_physical_path`: `delta_dashcenc_h264` `hd` is
`https://sr-m6web.live.6cloud.fr/out/v1/6play/6play-<m6|w9|gulli|6ter>/cmaf_cenc00/dash-short-hd.mpd` (302 to an
`edge-*` host), `sd` is `dash-short-hd720.mpd`; 6ter also lists Yospace `noyo_*` assets. `service_display.images`
carries small logos (none for Gulli).

**Manifests**: dynamic DASH, `cenc`, one `default_KID` for every adaptation set (video, three audio languages),
Widevine and PlayReady `ContentProtection` with a `cenc:pssh`. Video 360p to 1080p (`avc1.640028`, 5 Mb/s at 1080p,
25 fps), 2.56 s segments (64 frames, 120 AAC frames).

**TV signing**: every call to `6play-users.6play.fr` and `front-auth.6cloud.fr` below carries `X-Customer-Name:
m6web`, `x-auth-device-id: <device id>`, `X-Auth-Token-Timestamp: <unix seconds>` and `X-Auth-Token`: lowercase hex
HMAC-SHA1 keyed by the TV apps' public salt `da39a3ee5e6b4b0d3255bfef95601890afd80709`, over the path (with `/v2`),
then the body's fields sorted by name as `key=value` URL-encoded and joined by `&` (nothing for a GET), then
`floor(unix seconds / 60)`. Unsigned calls answer 498.

**Pairing** (box id `deviceid-<device id>`, box type `smarttv`):

- Start: `POST /v2/platforms/smarttv/box` with JSON `{"boxType":"smarttv","boxId":…}` gives `{"token":"<5 letters>"}`.
  The viewer enters it at `https://www.m6.fr/device-pairing`.
- Poll: `GET /v2/platforms/smarttv/boxTypes/smarttv/boxIds/<box id>/tokens/<code>/status`: `{"status":"waiting",
  "uid":null}`, then `{"status":"paired","uid":"<account>"}` once entered (and still `paired` minutes later); 404 for
  an unknown or expired code.
- Paired users: `GET /v2/platforms/smarttv/boxTypes/smarttv/boxIds/<box id>/users`, an array of accounts (`uid`,
  profile fields), `[]` once unpaired.
- Box token: `GET https://front-auth.6cloud.fr/v2/platforms/smarttv/getJwt` signed, plus `x-auth-box-id`,
  `x-auth-box-type: smarttv` and `X-Auth-gigya-uid: <account>`: `{"token":"<JWT>"}`, 30 minutes (`exp - iat` 1800).
- Unpair: `DELETE /v2/platforms/smarttv/users/<account>/boxTypes/smarttv/boxIds/<box id>` with the same headers, 204.
  **After unpairing, `getJwt` still answers 200 with the account in the token, and the upfront token below is still
  granted**: only the paired users list shows the pairing is gone.

**License token**: `GET https://drm.6cloud.fr/v1/customers/m6web/platforms/smarttv/services/6play/users/<account>/live/dashcenc_<code>/upfront-token`
with `Authorization: Bearer <box token>` and `X-Customer-Name: m6web` gives `{"token":"<JWT>"}` for all four codes
(the web platform `m6group_web` also answers). It has no `exp`; it carries the policy: SD and audio tracks allow a
software CDM, HD needs hardware security, output protection not enforced. The same token served several license
calls in a row.

**License**: `POST https://lic.drmtoday.com/license-proxy-widevine/cenc/` with `x-dt-auth-token: <license token>`,
`Content-Type: application/octet-stream` and the CDM's message as the body. The answer is JSON:
`{"status":"OK","license":"<base64>","service_version_info":{…},…}`; with `?specConform=true` it is the bare
license. A service certificate request (`08 04`) is answered the same way. A malformed message or a missing token is
a 400 HTML page with `x-dt-resp-code: 10001`. With Google's Linux CDM 4.10.3112.0 (`secLevel` 3,
`PLATFORM_UNVERIFIED` in `x-dt-client-info`) the license made the live's key usable, and it decrypted 1080p.

**Replays**, observed 2026-12-09, from France, without an account:

- Anonymous box token: the signed `getJwt` above with `x-auth-box-id` and `x-auth-box-type` but no
  `X-Auth-gigya-uid` answers a 30-minute JWT (`auth_method` `timestamp`, the device, the viewer's geo). The web
  platform `m6group_web` signs its own `getJwt` differently; the TV salt does not reproduce it.
- Layouts: `GET https://layout.6cloud.fr/front/v1/m6web/smarttv/main/token-web-32/service/<service>/layout?blockPage=<n>&nbPages=<k>`
  with `Authorization: Bearer <box token>` and `X-Customer-Name: m6web` (498 without the token, 400 without
  `blockPage`). Services `m6replay`, `w9replay`, `6terreplay`, `gulli` (`gullireplay` and an unknown one fall back to
  the M6+ home, `6play`); `program/<id>/layout` the same way. `blockPage` pages the rows (about 10 a page, four
  pages for M6, `pagination.nextPage` null on the last), `nbPages` the tiles of each row. A page weighs 100 to
  270 KB. Rows (`blocks[].content.items[].itemContent`) carry `title` (empty on the ranking tiles, whose name is
  in `extraTitle`), `extraDetails` (`Série | Drame`, `Film | Comédie`, `Téléfilm | Romance`,
  `Jeunesse | Film jeunesse`), `image.id`, `pictos` with a `service-icon` (`m6replay`, `w9replay`, `6terreplay`,
  `gulli`, `6play`), and `action.target`: `layout` with `value_layout` `{type: program|video|folder, id}`, or for an
  anonymous viewer `lock` with `reason` `requireConsent` around the video's target. A program page has a row per
  season (`Saison 1`...) with `S1 E1 - <title>` tiles. Channel pages also promote the other channels' programmes.
- Images: `https://images-fio.6play.fr/v2/images/<id>/raw` serves the original (a 145 KB JPEG); resized variants
  need the site's `hash` (403 otherwise).
- Middleware, no token: `GET https://hbbtv.middleware.6play.fr/6play/v2/platforms/smarttv/services/6play/programs/<id>`
  (title, `service_display.code`, `count.vi`, `contains_freemium`, `freemium_products`);
  `programs/<id>/videos?csa=6&limit=<n>&offset=<n>` (`csa` and `offset` required, `limit` capped at 100, `csa=1`
  hides the videos rated above all ages), an array of videos: `id` `clip_<n>`, `type` `vi` (full) or `vc`, `title`
  (`S1 E1 - Le réveil (1/2)` for a series), `description`, `duration`, `publication_date` (`2026-10-02 00:00:00`),
  `display_image.external_key`, `freemium_products`, `purchasable`, in no useful order for a series. An unknown
  programme gives `[]`. The `programs?...` listing answers 403, with or without a token.
- Video: `videos/clip_<n>?with=clips` adds `clips[0].assets[]`: `usp_dashcenc_h264` `sd` (`upTo720p`) and `hd`
  (`upTo1080p`), legacy TV variants, `usp_smoothpr_h264` (PlayReady Smooth) and SDH subtitles (WebVTT, TTML);
  `full_physical_path` is `https://lbcdn.6cloud.fr/resource/m6web/...mpd?expiration=<+10 h>&...&token=<JWT>`, a 302
  to a `*.cdn.bedrock.tech` edge, no header needed. 404 for an unknown video. The manifest is static DASH from
  Unified Streaming, `cenc`, one `default_KID`, Widevine and PlayReady with `cenc:pssh`, 2 to 3 s segments.
- Paid videos: none of the 153 programmes of the channel pages' first two row pages had a video with
  `freemium_products` or `purchasable` (every programme `contains_freemium: true`, `freemium_products: []`); the
  pages list "M6+ MAX OTT" among the services, but no tile carried a pack picto or another lock reason.
- License token: `GET .../users/<account>/videos/clip_<n>/upfront-token` (same host and headers as the live's)
  gives `{"token"}` whose `crt` names the `assetId` `clip_<n>` and the lives' policy. **It is granted to the
  anonymous box token and an account id that does not exist, for any `clip_<digits>`** (`videos/<digits>` alone is a
  404); whether DRMtoday then licenses a real key for it was not tried, having no CDM here. DRMtoday answers that
  token with 400 `10001` for a malformed message and a license for a certificate request.

## RMC BFM Play

Observed on 2026-11-30 with the owner's free RMC BFM Play account, from the service's public TV and web endpoints.
These lives are Widevine only; there is no clear variant (`bfmtv.com/rmc-story/en-direct/` is a 404 that names the BFM
TV master).

**TV sign-in** (`connect.rmcbfm.com`, AWS Cognito behind it; client id `6vkrdqltsl3uknu1d7ahra1lta`, public, no
secret). Bodies are form-encoded; JSON is refused with 415.

- Start: `POST /api/device/authorize` with `client_id` and `scope=openid`: `device_code` (a UUID), `user_code` (like
  `434-JWP`), `verification_uri` `https://connect.rmcbfm.com/device`, `verification_uri_complete`
  (`…/device?user_code=<code>`), `expires_in` 900, `interval` 5.
- Poll: `POST /api/device/token` with `grant_type=urn:ietf:params:oauth:grant-type:device_code`, `device_code` and
  `client_id`. Waiting: 200 `{"STATUS":"PENDING"}` (`SLOW_DOWN` when polled too fast). Approved: 200
  `{"deviceCode","request_status":"ACCEPTED","access_token","id_token","refresh_token"}`, once; the next poll is 400
  `{"errorCode":"NO_AUTH_REQUEST_FOUND"}`, as is an unknown code.
- Tokens: the access and id tokens are JWTs of 1 h (`exp - iat` 3600); the refresh token is opaque.
- Renewal: `POST /oauth2/token` with `grant_type=refresh_token`, `client_id` and `refresh_token`: 200
  `{"access_token","id_token","refresh_token","expires_in":3600,"token_type":"Bearer"}`, the same refresh token back.
- Sign out: Cognito's `RevokeToken` (`POST https://cognito-idp.eu-west-3.amazonaws.com/`, `X-Amz-Target:
  AWSCognitoIdentityProviderService.RevokeToken`, `{"Token":<refresh>,"ClientId":…}`) answers 200 `{}`; the renewal
  then answers 401 `{"errorCode":"EXPIRED_REFRESH_TOKEN"}`.

**Lives**: `GET https://bff.rmcplus.fr/v1/page?page_type=player&page_id=<id>&model=androidtv-ott` with
`Authorization: Bearer <access token>`. Ids `rmc_story`, `rmc_decouverte`, `rmc_life`. Without a valid token the
answer is still 200, `sections[0].authent` true, and no `video`. Signed in, `sections[0].video` has `url`
(`https://live-cdn-<rmcstor|rmcdeco|rmclife>-rmcbfm-fr-euw1.rmc.bct.nextradiotv.com/master.m3u8`), `format` `hls`,
`is_live`, `debut_live`, `fin_live` (the current programme), and `drm`: `play_token` (a JWT of 24 h, `exp - iat`
86400), `play_token_expires_at`, and the license servers, `widevine.license_server_url` being
`https://lic.drmtoday.com/license-proxy-widevine/cenc/?specConform=true`.

**Streams**: the master answers 307 to itself with a Broadpeak.io session (`bpkio_sessionid`), the server-side ad
insertion. Version 6, independent segments, one French AAC audio rendition and three H.264 variants: 1080p
(`avc1.4D4028`, 6.5 Mb/s), 720p (3.5 Mb/s), 540p (2 Mb/s), 25 fps. The master has 15 `EXT-X-SESSION-KEY` lines; each
media playlist has an `EXT-X-KEY` `METHOD=SAMPLE-AES` for Widevine (a `pssh` in a `data:` URI), PlayReady and
FairPlay (`skd://drmtoday?assetId=RMC_STORY…`). fMP4 with `EXT-X-MAP`, `cbcs` (`schm`) with a 1:9 pattern, 6 s
segments on the `live-origin-*` host, a window of 11, `EXT-X-PROGRAM-DATE-TIME`.

**License**: DRMtoday as for M6+, with `x-dt-auth-token: <play token>`; with `specConform=true` the answer is the bare
license.

**Replay catalogue** (observed 2026-12-09, no account, `model=androidtv-ott`, `Accept: application/json`). The same
`/v1/page` takes `page_type` among `fip`, `fip-edito`, `mosaique`, `player`, `direct`, `recherche`, `default`,
`reglages`, `screensaver`, `profil`, `appairage`, `mes-videos`, `didomi` (400 naming them otherwise) and a `page_id`
(404 when unknown). `page_type=default&page_id=accueil` is the home page; each channel has a `default` page
(`rmc-story`, `rmc-decouverte`, `rmc-life`, `bfmtv`, `bfm-business`, `tech-co`, `rmc-radio`, `brut`, listed by the
home's "Nos programmes par chaine" rail). A page is `{id, titre, sections}`; a section of `type` `rail` has `titre`,
`type_tuile` (`default`, `episode`, `categorie`), `items` (often fewer than, or none of, its `total_items`) and an
`endpoint`, `/composant/contenu/<slug>?source=cms&type=rail&page_id=<page>`. The endpoint, under `/v1`, gives the rail
alone, `{items, total_items}`, `page_size` up to 200 (more is a 404) and `page_number` from 1; `page` and `offset` are
ignored. Each channel page has a "Tous les programmes" rail: 236 tiles on RMC Story, 301 RMC Découverte, 103 RMC Life,
28 BFMTV, 20 BFM Business, 6 Tech & Co, 16 RMC Radio, 269 Brut, 8 tiles on two channels. A tile has `id`,
`background_image` (`url` on `io-fsly.cdn.rmcplus.fr`, `alt` the title), `description`, `etiquette` and
`call_to_actions[0].endpoint`, a `/page?page_type=fip&page_id=<id>` or `/page?page_type=default&page_id=<slug>`.

- A tile with `etiquette.duree` (`51m`, `1h14m`) is one video: its `fip` page's `herobannerFIP` item has a `regarder`
  button to `page_type=player&page_id=<the same id>`, and no episode rail (701 such tiles across the channels).
- Any other tile is a programme: its `fip` page has a "Replay" rail of `episode` tiles; a `default` page
  (`fip-edito-les-grandes-gueules`, `the-big-bang-theory`) has several ("Derniers replays", "Saison 6", "Episodes 1 à
  24", themes), which overlap. An episode tile's `id` is the video id (digits, or `EE0014`, `50000000001142C` for the
  BFM and RMC Radio shows), with `etiquette.duree`, `etiquette.saison_episode` (`S7 E8`, absent for daily shows), and
  `immersif` (or the tile itself) with `titre`, `description`, `info_diffusion.date` (broadcast) and
  `info_publication.date` with `texte` "Disponible jusqu'au %DATE".

**Replay playback**: the player page of a video id answers like a live's: without an account 200 with
`sections[0].authent` true and no `video` (also with `model=web`, unlike the lives). Its `video` was not seen: no
signed-in session was used on 2026-12-09.

## canalplus.com

Observed anonymously from France on 2026-12-01, first in a headless browser on the site's own live page, then replayed
with plain HTTP (no browser headers or cookies needed past the page itself).

- **Page**: `www.cstar.fr` 301s to `https://www.canalplus.com/chaines/cstar/`, which answers 403 without browser
  headers. The page embeds `window.__data` (offer zone `cpfra`, offer location `fr`, a CMS token for
  `hodor.canalplus.pro`) and the player config `https://player.canalplus.com/one/configs/v2/14/mycanal/prod.json`.
  Antenne needs neither.
- **Anonymous Pass token**: `POST https://pass-api-v2.canal-plus.com/provider/services/cpfra-fr/public/createToken`,
  form `portailId=vbdTj7eb6aM.&media=web&vect=INTERNET&passIdType=pass&noCache=false` (no cookie, any user agent),
  answers `response.passToken` (925 characters) and `userData` with `isAuthenticated: false`, `isGeoblocked`,
  `isVpnFiltered`, `macroEligibility: "ALD_TVGRAT,OFFER,SERVICES"` and
  `microEligibility` holding `ALD_TVGRAT:[RCST,RPRO,RCNW,RIFS]`: free TV rights, CStar's among them.
- **Live channels**: `POST https://ltv.services.canalplustech.pro/api/V4/zones/cpfra/devices/3/apps/1/jobs/InitLiveTV`,
  JSON `{"ServiceRequest":{"InData":{"PassData":{"Id":0,"Token":<pass>},"UserKeyId":<uuid>,"DeviceKeyId":<ms>-<12
  hex>,"PDSData":{"GroupTypes":"1"},"UseRmuTokenPlaceHolder":true}}}`. The web player makes up both key ids. The
  answer has `LiveToken`, `RMUToken` and `PDS.ChannelsGroups.ChannelsGroup[].Channels[]`, each with `EpgId`,
  `Name`, `NumZap`, `NoEncrypt` (only on clear channels), `StreamType: "DASH"`, `WSXUrl` (with a `{RMUToken}`
  placeholder) and `AccessRights.NoAccess`. Group 1 (9 channels) is what an anonymous visitor may watch; group 2 (206)
  is the subscribers' list, all `NoAccess: "true"`. A bad body is a 500.
- **What an anonymous visitor gets** (group 1, `NoAccess: "false"`): CANAL+ en clair (EPG 601, clear), Sport+ (72),
  Red Bull TV (1211), After Foot TV (1215), CStar (513, Widevine), CNews (480, clear), CNews Prime (1172), Europe 1
  TV (1173, clear) and CANAL+LIVE 19 (1153). CANAL+ en clair carries only the free slots of CANAL+.
- **Stream route**: `GET` the `WSXUrl` with the RMU token (`https://routemeup.canalplus-bo.net/plfiles/v2/metr/
  dash-ssl-event/cstar-hd.json?token=...`): `primary`, `dvr` and `nodvr` addresses on Akamai
  (`dsh-m015-live-aka-canalplus.akamaized.net/__token__.../live/disk/cstar-hd/dash-fhddvr-event/cstar-hd.mpd`), the
  token in the path, plus an `adswitched` ad-insertion manifest.
- **Manifest**: dynamic DASH, 1.92 s segments, `timeShiftBufferDepth` 8 h (`primary`, `dvr`) or 5 min (`nodvr`).
  CStar: H.264 from 360p to 1080p (1080p at 4.5 Mbit/s and 50 frames a second, the rest at 25), EC-3 5.1 and AAC
  stereo in French, original version (`qaa`) and audio description (`qad`), two TTML subtitle tracks. Widevine,
  PlayReady and a third system (`adb41c24-...`), four keys: audio, SD, 720p and 1080p. CNews: the same ladder from
  540p, clear.
- **License**: `POST https://ltv.services.canalplustech.pro/api/V4/zones/cpfra/devices/31/apps/1/providers/Widevine/
  jobs/GetLicence`, JSON `{"ServiceRequest":{"InData":{"EpgId":513,"LiveToken":...,"UserKeyId":...,"DeviceKeyId":
  ...,"ChallengeInfo":<base64 challenge>,"Mode":"MKPL","PersistentLicense":"false"}}}`; the answer's
  `ServiceResponse.OutData.LicenseInfo` is the base64 license (`LicenseDuration` 108000). A refusal is a 200 with
  `Status: "-1"` and `ErrorData.TechnicalStatus` (a challenge it cannot read:
  `C0041002_UNABLE_TO_EXTRACT_KEYID_FROM_CHALLENGE`).
- **Sign-in**, not needed for CStar: the Pass identity has a TV code page,
  `https://account.int.canalplus.com/{offerLocation}/{offerLinguisticRegion}/tvscreen/login/code?display=tv&...`.

## TF1+

Observed on 2026-12-01 with the owner's free TF1+ account, signed in as a TV.

**Lookup**: `GET https://mediainfo.tf1.fr/mediainfocombo/<live>?context=MYTF1&format=hls`, with `Authorization: Bearer
<TV access token>` once signed in. Lives: `L_TF1`, `L_TMC`, `L_TFX`, `L_TF1-SERIES-FILMS`, `L_LCI`, `L_NOVO19`.
Always HTTP 200; the real status is `delivery.code`:

- 200 with `delivery.url`, the HLS master. Without a token, only `L_LCI` answers 200; the five others answer 403
  `"Permission insuffisante"`. With the TV token all six answer 200, `delivery.level` `"Short"`, `stream-id`
  `<live>_hls_nodrm_nomax`, no `drms`.
- `L_TF1` and, since the 2026-11-25 survey, `L_TMC` point at Broadpeak's ad-insertion hosts
  (`alive-tf1-hls-ssai…`, `alive-tmc-hls-ssai…`) and add `delivery.fallback` with its own `code` and `url`, the
  plain broadcast feed (`alive-<ch>-hls.cdn-0.diff.tf1.fr/<JWT>/prod/<CH>/cmaf/out/<CH>.m3u8`). The ad-insertion
  master first answers 307 to a relative address with `bpkio_sessionid`, and its media playlists hold about 3,650
  segments (3.9 h); the fallback's hold about 15 (1 min). mpv 0.41's ffmpeg follows the 307 and resolves the variants
  against the redirected address (12 s of `L_TF1` played from it).
- The path's JWT is the delivery token, valid 4 h.

**Streams**: clear fMP4 HLS, no `EXT-X-KEY`; 720p at most (Novo19 1080p), AAC audio in separate renditions. **TF1's CDN
refuses some User-Agents with a 403**, on the master as on the segments: `Lavf`, `libmpv`, `VLC/3.0`,
`Python-urllib` and `Python` are refused; curl's, a browser's, `mpv 0.39`, `nightglass`, an empty one and no header at
all pass. The playback therefore carries `User-Agent: <browser UA>`, which Nightglass hands mpv for the master and the
segments.

**TV sign-in**: host `https://smart-tv-vidaa.prod.p.tf1.fr/user/token`, JSON bodies, no client id.

- `POST device/code` with `{"funnel_id": "<random UUID>"}`: `device_code`, `user_code` (`NNNN-NNNN`),
  `verification_uri` `https://www.tf1.fr/tv`, `verification_uri_complete` with `?user_code=`, `expires_in` 300,
  `interval` 10.
- `POST oauth2` with `{"grant_type": "urn:ietf:params:oauth:grant-type:device_code:with_consent_ids", "device_code",
  "consent_ids": [], "funnel_id"}`: 403 `{"error": "authorization_pending"}` until the code is confirmed, then 200
  `access_token` (12 h), `expires_in` 43200, `refresh_token`, `right` `"SHORT"`. An expired or used device code
  answers 401 `expired_token`.
- `POST oauth2` with `{"grant_type": "smart_tv_refresh_token_with_consent_ids", "refresh_token", "consent_ids": []}`:
  a new access token and a **new refresh token**; the old one then answers 401 `"unexpected refresh token: not
  found"`.
- The viewer confirms the code at `tf1.fr/tv`, signed in to TF1+.

**Signing a TV out**: the account page's "Appareils connectés" lists each refresh session (the TV shows as
`SmartTV`) and disconnects one. After that, its refresh token answers 401 as above; an access token it already
issued keeps working until it expires (seen: still 200 at mediainfo right after).

**Live windows** (observed 2026-12-05 on every France TV live of the catalog): France 2, 3, 4, 5 and franceinfo
(`simulcast-b`), LCP, Arte, TV5Monde, Mieux and France 24 (`simulcast-frmedias`) list 1875 segments of 7.68 s, the
last 4 hours, one `PROGRAM-DATE-TIME` at the head, no discontinuity. France TV Sport (`live-sport-p`) and INA
(`live-ssai-p`) keep 4 hours with ad splices (`EXT-X-DISCONTINUITY`). The 25 France 3 editions
(`simulcast-fr3regions-p`) and the france.tv channels (`live-thema`, `live-series`, `live-lmdm`) keep about a minute.
Asking for a time range with `vbegin`/`vend`, `t` or `start`/`end` (Unix seconds or ISO times) changed nothing, and
an unknown query parameter on the master or a variant is ignored.

## arte.tv

Observed 2026-12-09, from France, with no account and a browser User-Agent.

- **Pages**: `https://api-cdn.arte.tv/api/emac/v4/fr/app/pages/<code>/` (`HOME`, `SER`, `DOR`, `CIN`, `EMI`, `ACT`;
  100 to 550 KB each) answer `{value: {zones: [{code, title, content: {data, pagination}}]}}`. An item has
  `programId` (`RC-028047` for a collection, `132608-000-A` for a programme), `kind.code` (`TV_SERIES`, `MAGAZINE`,
  `SHOW`, `TOPIC`, `BONUS`, `SHORTS`, `EXTERNAL`), `title`, `subtitle`, `shortDescription`, `duration` (seconds),
  `mainImage.url` with a `__SIZE__` to replace (`400x225` and `940x530` answer, `400x600` is refused) and
  `availability` (`start`, `end` in ISO 8601 UTC, `hasVideoStreams`). The `web` pages are the same with the
  collections' episodes behind per-page zone ids; `pages/<RC>` answers 404.
- **Collections**: `.../app/collections/<RC>` gives the zones `collection_content_<RC>`, `collection_videos_<RC>` and
  one `collection_subcollection_<RC>_<sub>` per season, with their items inline and `pagination` (`pages`,
  `totalCount`, `links.next`, an absolute address on the same API, 20 items a page). `episodeInfo` has `season`,
  `episode`, `totalEpisodes`; its `season` can be wrong and its `episode` can count across the series (Beforeigners'
  season 2: 1, 8, 9...). The content zone's `kind.code` is `TV_SERIES` or `MAGAZINE`; a series' videos zone is empty.
  A magazine's subcollections are topic groups: `BONUS` clips (ARTE Journal), `SHOW` editions (Blow up, which also
  lists most of them in `collection_videos`) or `MANUAL_CLIP` (Court-circuit). An unknown collection answers 404.
- **Player config**: `https://api.arte.tv/api/player/v2/config/fr/<programId>` gives `data.attributes` with
  `metadata`, `rights` (`begin`, `end`), `restriction.geoblocking` (`DE_FR`, `EUR_DE_FR`, `ALL`...), `error` (null
  when playable) and `streams`: one `API_HLS_NG_MA` stream, an unsigned
  `manifest-arte.akamaized.net/api/manifest/v1/Generate/<uuid>/fr/<qualities>/<programId>.m3u8` with every version
  (VF, VOSTF, German, audio description) as an audio rendition, up to 1080p. No DRM seen. An unknown id answers
  404 `{"code":404,"message":"Not Found"}`.

## Novo19

Observed 2026-12-09, from France, with no account; the pages through curl, the site's own calls through a headless
Chromium (no Widevine in it, so its player stops before asking for a stream).

- **The site**: `novo19.fr`, `novo19.tv` and their `www.` redirect to `novo19.ouest-france.fr`, a Next.js site
  ("StepInTV" backend, signature `core-26.6.2_redbee-26.6.2_novoplus-1.2.4`) on Red Bee Media: customer
  `OuestFrance`, business unit `novoplus`, Exposure at `https://exposure.api.redbee.live`.
- **Pages**: `https://novo19-bff.ouest-france.fr/api/1/public/frontends/web/pages/by-path/<path>` (`categories`,
  `series`, `films`, `sport`, `details/<slug or asset id>`...) answers `{page: {type, id, title, rails, content}}`. A
  rail has `id`, `type` (`CAROUSEL`, `BANNER`), `title` and `src`, its tiles' address, which answers
  `{tiles: [...], more?}` with at most ten tiles; `more.href` (`/voir-plus/rail/<page>/<rail id>`) leads to a
  `MOSAIC` page whose `src`, `.../pages/BFF%7Crail-see-more,rail,<page>,<rail id>/sections/mosaic/tiles`, lists the
  whole rail (180 tiles for documentaries and magazines). A tile has `id`, `type` (`SERIE`, `VOD`, `EPISODE`,
  `COLLECTION`, `STATIC`), `title`, `subtitle`, `description`, `thumbnail.src`, `duration` (seconds), `href` and
  `source: {provider: redbee, type, id}` (`TV_SHOW`, `MOVIE`, `EPISODE`, `PODCAST`, `COLLECTION`); no availability
  dates. Answers are cached a minute (`cache-control: public, max-age=60`). An unknown path answers 404
  `CONTENT_NOT_FOUND`.
- **A series**: `details/<asset id>` works like the slug; `content.type` is `SERIE`, one rail per season ("Saison N",
  or "Les épisodes") plus `reco`. A season's own mosaic,
  `.../pages/BFF%7Cseason-see-more,serie,<series id>,<rail id>/sections/mosaic/tiles`, lists it whole (C Jamy's 33
  episodes); its tiles are `EPISODE` with a subtitle `S<season>E<episode>`, newest first. A season out of its rights
  window is still a rail, with no tile.
- **Anonymous session**: `POST /v2/customer/OuestFrance/businessunit/novoplus/auth/anonymous` with
  `{"device":{"name":"Browser","type":"WEB"},"deviceId":"<uuid>"}` (the `deviceId` is required) answers
  `{sessionToken, expirationDateTime}`, valid 30 days.
- **Entitlement**: `GET .../novoplus/entitlement/<asset id>/play` with `Authorization: Bearer <sessionToken>` answers
  `formats`: `DASH`, `HLS`, `SMOOTHSTREAMING`, each a `mediaLocator` on
  `5eb46ec-az-westeurope-fsly.cdn.redbee.live/ouestfrance/novoplus/assets/<asset>/materials/<id>/vod-idx.ism/`
  (Unified Streaming, unsigned) and a `drm` map. A protected video's DASH has `com.widevine.alpha` (license URL, empty
  `certificateUrl`) and `com.microsoft.playready`; its HLS lists FairPlay, PlayReady and Widevine. A clear video has no `drm`
  on any format: fMP4 HLS, five variants up to 1080p 25 fps, one AAC 128k rendition. Also `playToken` (an hour),
  `ads.adMarkers` (a VMAP tag, client-side ads, not stitched), `productId` `anonymous_product_565BFFb`. Without a
  header 400; a bad session 401 `INVALID_SESSION_TOKEN`; an unknown asset 404 `UNKNOWN_ASSET`. All 172 movies of the
  catalogue answered an anonymous session: 36 clear, 136 Widevine.
- **License**: `POST https://exposure.api.redbee.live/v2/license/customer/OuestFrance/businessunit/novoplus/widevine?contentId=<asset>&ls_session=<play token>`
  with `Content-Type: application/octet-stream` (415 without): a service certificate request (`08 04`) answers 200
  (702 bytes), a bogus challenge 403 `SIGNED_MESSAGE_PARSE_ERROR`, a forged `ls_session` 400 "Invalid play token". The
  manifest names Widevine's system id in upper case and carries its PSSH.
- **Live**: the site's `/player/novo19` is Red Bee's Widevine live, the one TF1+ makes unnecessary.

## xmltvfr.fr

Observed 2026-12-05. `https://xmltvfr.fr/xmltv.php` lists three guides, each as `.xml`, `.xml.gz`, `.zip` and `.xz`:
complete (782 channels, 17 MB gzipped), TNT and France (401 channels, 9.3 MB gzipped, 68 MB raw). The files are
rebuilt about 04:38 Paris time (`last-modified`), served behind Cloudflare with `cache-control: max-age=14400`. The
France file ran from about 38 hours back to 8 days ahead, 111,476 programmes. Channel ids are CamelCase with a country
suffix (`France2.fr`, `LEquipe21.fr`), some keeping a channel's former name (`NT1.fr` for TFX, `Numero23.fr` for RMC
Story, `Cherie25.fr` for RMC Life). Placeholder schedules exist: Europe 1 TV is "La chaine EUROPE 1" in 3-hour blocks.
On 2026-12-09, 23 of the France file's 401 channels were declared with no programme, among them `INA70s.fr`, which
had some on 2026-12-05.

## Numbers and logos

- **TNT numbers** (ARCOM numbering since 2025, per its deliberation 2025-06, read off the French Wikipedia table
  that cites it): TF1 is 1, France 2 2, France 3 3, France 4 4, France 5 5, M6 6, Arte 7, LCP 8, W9 9, TMC 10, TFX 11, Gulli 12, BFM TV 13,
  CNews 14, LCI 15 (it left 26 for the news block on 6 June 2025), franceinfo 16, CStar 17, T18 18, Novo19 19 (on air
  since 1 September 2025), TF1 Séries Films 20, L'Équipe 21, 6ter 22, RMC Story 23, RMC Découverte 24, RMC Life 25
  (which replaced Chérie 25 on 1 October 2025). The TF1 group's were checked against the press coverage of the 2025
  renumbering on 2026-12-01. No service answer carries a number.
- **Télérama icons**: `https://focus.telerama.fr/500x500/0000/00/01/clear-<n>.png`, 500x500 PNGs; the 20 first used
  answered 200. Added on 2026-11-26 and checked by eye: M6 118, W9 119, Gulli 482, 6ter 1403. On 2026-11-30: RMC
  Story 1402, RMC Découverte 1400, RMC Life 1399 (Chérie 25's id, now drawing the RMC Life logo). On 2026-12-01:
  CStar 458, TF1 192, TMC 195, TFX 446, TF1 Séries Films 1404, LCI 112, Novo19 4138 (found by scanning ids), each
  checked by eye.
- **Dailymotion avatars**: `owner.avatar_720_url`, `s1/s2.dmcdn.net/u/<hash>/720x720`.

## Sources

- [tests/fixtures/](../../tests/fixtures/README.md)
- [smoke/src/main.rs](../../smoke/src/main.rs)
- [src/m6plus.rs](../../src/m6plus.rs)
- [src/rmc.rs](../../src/rmc.rs)
- [src/canalplus.rs](../../src/canalplus.rs)
- [src/tf1plus.rs](../../src/tf1plus.rs)
