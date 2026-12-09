# TF1+ replays

The programmes tf1.fr lists for TF1, TMC, TFX, TF1 Séries Films, LCI and Novo19 as Nightglass series and movies, in
a group per channel (`src/tf1replay.rs`). Widevine DASH whose license Antenne relays; LCI's replays play without an
account and TF1's news mostly does, but not always (see [What plays](#what-plays)); the others ask for the same TF1+
sign-in as the lives ([tf1plus.md](tf1plus.md)).

## The listing

`tf1replay::listing` reads each channel's `https://www.tf1.fr/<channel>/programmes-tv`, a server-rendered Next.js
page whose programmes are `Program` objects in its flight data (the `self.__next_f.push` scripts, read by
`html::flight` and `html::flight_rows`). A channel's page also shows other channels' programmes and TF1+'s own
streaming catalogue (`mainChannel.slug` `tf1-plus`, `arte`...); only the programmes whose `mainChannel.slug` is the
channel's count, each once. A `typologyDetails.slug` of `film` or `telefilm` makes a movie, anything else (`serie`,
`emission`, `information`, `documentaire`, `spectacle`, `sport`) a series. The name is `name`, the poster
`decoration.portrait` (217x289), the plot `decoration.description`, the group the channel's name.

The pages show a selection, not the whole catalogue: on 2026-12-09, 233 series and 56 movies (TF1 46 + 4, TMC 40 +
11, TFX 25 + 11, TF1 Séries Films 3 + 14, LCI 39 + 0, Novo19 80 + 16), 164 KB trimmed, read in under a second. The
`programmes-tv/<category>` pages are larger (6 to 13 MB) and mostly TF1+'s own catalogue, so they are not read. The
trimmed listing is kept 6 hours under `tf1:listing` on disk, or 10 minutes when a page did not answer; when no page
answers nothing is kept and TF1+ adds nothing to the catalog.

Ids carry a `tf1:` prefix: `tf1:<channel>/<programme slug>` for a series or a movie, `tf1:<video uuid>` for an
episode. `provider::episodes`, `provider::video_url` and `provider::license` tell them from the other sources by it.

## Episodes

`tf1replay::episodes` reads `https://www.tf1.fr/<channel>/<slug>/videos/replay`, whose `Video` objects are the
programme's replays, at most 100 a slider. Only `type` `REPLAY` videos of that programme count (`program.slug`), each
once, and only those with a `FREE` offer: a video that only TF1+'s paid offers play (`SVOD`, `TVOD`, like Demain nous
appartient's "Avant-première") is left out. The page lists its seasons in no useful order (Demain nous appartient's
season 1 of 2018 first, then 10, then 9), so episodes are sorted by `date`, newest first. Season and number are the
video's `season` and `episode` when both are above zero (the 20h has season 26, episode 0). Title
`decoration.label`, plot `decoration.description`, thumbnail `decoration.image`, duration `playingInfos.duration`.
A replay page that answers a 404 or a 5xx is asked again once: tf1.fr sometimes answers so before a 200.

## Playing

`tf1replay::resolve` takes an episode's uuid, or a movie's programme, whose replay page usually holds the film as its
single replay; of its free replays, the one with the newest `date` plays. A listed film may have no free replay: TFX's
Last Christmas (`tf1:tfx/last-christmas`) was listed on 2026-12-09 with none, and playing it fails with "TF1+ has no
free replay". It asks mediainfo for `format=dash&pver=5029000` through `tf1plus::delivery`, the same call the lives make:
with the account's token once signed in, without one before. A refusal ("Permission insuffisante") asks the viewer
to sign in with the TV code. A Widevine delivery plays its manifest with `drm` (DASH, no certificate or PSSH: the
manifest carries them) and, in the context, `service` `tf1` and the `drms[]` Widevine address
(`https://<server>.prod.p.tf1.fr/acquire?...`, signed, `dgmw` for programmes, `dgw` for the news). A delivery without
`drm` would play directly with a browser User-Agent; any other key system is an error.

`tf1replay::license` posts the CDM's message as is to that address (`application/octet-stream`) and returns the
answer as is. The address is checked to be a TF1 `acquire` one before anything is sent: `https://`, a host of only lowercase
letters, digits, dots and hyphens ending in `.prod.p.tf1.fr`, then `/acquire?`, so a `?`, `#`, `\` or `@` cannot slip
another host in front of the suffix.

## What plays

Observed 2026-12-09, without an account: LCI's replays resolve to a DASH manifest the smoke tool reads (Widevine, 7
representations; the newest free replay of 34 of the 35 LCI programmes tried answered 200, La grande immersion's
403). TF1's 20h is not reliable: its newest replay answered 403 "Permission insuffisante" once that day, then all
seven listed replays answered 200 and read as DASH (9 representations) a few hours later; its 13h and Sept à huit
answered 200 too. A license for the 20h, asked with Chromium's own CDM, carried the manifest's key, marked `usable`,
valid 24 hours. The rest (Quotidien, Koh-Lanta, Demain nous appartient, the films) asks for the TF1+ sign-in: their playback signed in, and any replay played through Nightglass's own CDM, were not
verified here.

The manifest address is a JWT bound to the address that called mediainfo (its `cip` claim) and valid 4 hours;
Nightglass fetches it from the same machine, so that holds as long as the plugin and the player share an address.

## Sources

- [src/tf1replay.rs](../../src/tf1replay.rs)
- [services.md, TF1+](../architecture/services.md#tf1)
