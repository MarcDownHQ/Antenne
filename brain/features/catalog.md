# The catalog

`load-live` returns the compiled-in `catalog::CHANNELS` without any settings or network calls.
The compatibility export `load-catalog` also fetches the replay listings. Each entry has an id (the
channel id Nightglass hands back to `stream-url`), a name, a group, an optional TNT number, an optional logo and a
`Source`, which says how to find its live.

## Channels

107 channels in nine groups:

| Group | Count | Channels |
| --- | --- | --- |
| National | 21 | TF1, France 2, 3, 4, 5, M6, Arte, LCP / Public Sénat, Public Sénat (its own Dailymotion feed), W9, TMC, TFX, Gulli, CStar, T18, Novo19, TF1 Séries Films, 6ter, RMC Story, RMC Découverte, RMC Life |
| News | 8 | BFM TV, CNews, LCI, franceinfo:, BFM Business, BFM2, B Smart, France 24 |
| Sport | 15 | L'Équipe, France TV Sport, Sport en France, Equidia, Equidia Racing Trot, Mag, Galop, Racing 1 to 8 |
| Thematic | 7 | France TV Docs, France TV Séries, La chaîne des Maternelles, INA, Mieux, KTO, Gong |
| International | 1 | TV5Monde |
| Radio | 5 | France Inter, Europe 1, RTL2, Fun Radio, Sud Radio |
| Regional | 35 | The 25 France 3 editions, 10 BFM local channels |
| Overseas | 2 | Nouvelle-Calédonie La 1ère, Antenne Réunion |
| Local | 13 | viàMaTélé, viàVosges, TV7 Colmar, 8 Mont-Blanc, Moselle TV, TéléNantes, BIP TV, Figaro TV Île-de-France, 20 Minutes TV Île-de-France, Tébéo, TG+, TVR, TV Monaco |

By source: 42 France TV, 14 Dailymotion, 13 BFM, 12 Equidia, 8 fixed addresses, 6 TF1+, 4 M6+, 3 RMC BFM Play, 2 `HDR_VISIO`, 1 each
canalplus.com, Kick, EasyBroadcast, Ultimedia and TV Monaco.

The four M6+ channels, the three RMC BFM Play ones and CStar are `protected`: their lives are Widevine, which
Nightglass plays only once the viewer turns on protected content. The M6+ and RMC BFM Play ones need an account signed
in by a code (see [m6plus.md](m6plus.md) and [rmc.md](rmc.md)); CStar needs none (see
[canalplus.md](canalplus.md)). Every other channel is clear; five of the six TF1+ ones need a free account signed in
by a code all the same (see [tf1plus.md](tf1plus.md)).

## Numbers and logos

Only the national TNT channels carry a number: TF1 (1), France 2 (2), France 3 (3), France 4 (4), France 5 (5), M6 (6),
Arte (7), LCP (8), W9 (9), TMC (10), TFX (11), Gulli (12), BFM TV (13), CNews (14), LCI (15), franceinfo (16),
CStar (17), T18 (18), Novo19 (19), TF1 Séries Films (20), L'Équipe (21), 6ter (22), RMC Story (23), RMC Découverte (24), RMC Life (25). Public Sénat shares LCP's slot and gets
none. The numbers come from ARCOM's current numbering (see [services.md](../architecture/services.md)).
`load` lists the numbered channels first, by number, then the others in the order of `CHANNELS`: Nightglass keeps
the catalog's order, so a grouped order would put BFM TV (13) after RMC Life (25).

Logos, in order of preference: France TV's square (`carre`) images, Dailymotion account avatars, Télérama's
500x500 icons, Kick's profile picture for TG+. The France 3 editions use the France 3 logo. 38 channels have none.

The catalog's `stream` is `https://antenne.invalid/<id>`, a stand-in: the host drops a channel whose stream is not
a network address, and the real one is only known at play time.

## The guide

The catalog's `epg-url` is xmltvfr.fr's guide of the channels receivable in France
(`https://xmltvfr.fr/xmltv/xmltv_fr.xml.gz`); Nightglass downloads it itself, gzip and all, and matches each channel
by its `epg-id`. `catalog::EPG_IDS` gives the guide's id for 82 channels, checked by hand against the guide's display
names and programmes on 2026-12-05: the national, TNT and France TV channels, the 25 France 3 editions (France 3
NoA is `France3NouvelleAquitaine.fr`, whose programmes are NoA's), BFM and its local channels (under their former
ids: BFM Lyon is `TeleLyonMetropole.fr`), and most local stations.

Without a guide: INA (`INA70s.fr` is declared but empty since 2026-12-09), Public Sénat, B Smart, France TV Sport, La
chaîne des Maternelles, the Equidia racing feeds, the radios but Europe 1, Nouvelle-Calédonie La 1ère, TV7 Colmar,
Moselle TV (`TV8MoselleEst.fr` is another channel), TG+ and TV Monaco. B Smart, Nouvelle-Calédonie La 1ère and TV
Monaco are only in xmltvfr's 782-channel guide, twice the download.

## Left out

| Channel | Why |
| --- | --- |
| Culturebox | France TV has no live for it any more |
| CNews Prime | A part-time live, off air when probed ("Live déconnecté" on both ids) |
| 01net TV | Page gone, no live on its Dailymotion account |
| Guadeloupe, Guyane, Martinique, Mayotte, Polynésie, Réunion, Saint-Pierre-et-Miquelon, Wallis et Futuna La 1ère | k7 refuses them from mainland France (code 2009); Réunion since 2026-12-09 |
| Tahiti Nui Télévision | Its Brightcove "on now" endpoint answers 404 |
| RTL, TV7 Bordeaux, LMTV Sarthe, TLC Cholet, TV Vendée | YouTube lives |
| TL7 | Twitch only |
| TVPI, TVT Val de Loire, TV78, viàOccitanie | No live found |
| TéléPaese | Its fixed address answers 404 and its sites are parked (2026-12-09) |

## Sources

- [smoke/src/main.rs](../../smoke/src/main.rs)

- [src/catalog.rs](../../src/catalog.rs)
- [src/provider.rs](../../src/provider.rs)
- [src/m6plus.rs](../../src/m6plus.rs)
- [src/rmc.rs](../../src/rmc.rs)
- [src/canalplus.rs](../../src/canalplus.rs)
- [src/tf1plus.rs](../../src/tf1plus.rs)
