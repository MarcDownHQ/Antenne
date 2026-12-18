# Antenne brain

How Antenne works, written so a developer or an agent can answer questions without reading the source. Navigate
through the indexes; every leaf doc ends with the source paths it describes. The code is the source of truth: if a
doc disagrees with it, fix the doc. The services are the source of truth for the code: what they do was observed,
with a date, in [architecture/services.md](architecture/services.md).

Antenne is a Nightglass provider plugin. Nightglass loads `antenne.wasm`, asks it for its channel list, and calls it
again each time a channel is played; Antenne then asks the channel's service for a fresh live address. It also lists
France TV's, arte.tv's, RMC BFM Play's, M6+'s, Novo19's, TV5Monde Plus's and TF1+'s replays, and those LCP, Public
Sénat, L'Équipe, CNews and T18 put on Dailymotion, as series and movies, resolved the same way when one is played. For
the four M6+ channels, the three RMC BFM Play ones, CStar, Novo19's protected replays, TV5Monde Plus's videos and the
TF1+ replays, which are Widevine, Nightglass also calls it for each license.

## Topics

| Doc | What it covers |
| --- | --- |
| [architecture/index.md](architecture/index.md) | How it is built: modules, the host contract, the services, tests, releases |
| [features/index.md](features/index.md) | What it does: the catalog and each way of finding a live |
| [glossary.md](glossary.md) | The terms the code and the docs use |
| [decisions.md](decisions.md) | Non-obvious choices and why they were made |

## Find by question

| Question | Go to |
| --- | --- |
| Which module does what, and what compiles to wasm? | [architecture/overview.md](architecture/overview.md) |
| What can a plugin do, and what are the host's limits? | [architecture/host-contract.md](architecture/host-contract.md) |
| What does a service answer, and when was that observed? | [architecture/services.md](architecture/services.md) |
| Which channels are in, which are out, and why? | [features/catalog.md](features/catalog.md) |
| Where do the TNT numbers and logos come from? | [features/catalog.md](features/catalog.md) |
| Where does the programme guide come from, and which channels have none? | [features/catalog.md](features/catalog.md), [decisions.md](decisions.md) |
| Why does a Dailymotion live go through the relay with a browser handshake? | [features/dailymotion.md](features/dailymotion.md) |
| Why would a Dailymotion live play without sound, or out of sync? | [features/dailymotion.md](features/dailymotion.md) |
| What does `filter` change, and what does it leave alone? | [features/dailymotion.md](features/dailymotion.md) |
| How is a France TV live signed, and for how long does it play? | [features/france-tv.md](features/france-tv.md) |
| Which France TV replays are listed, and how are they played? | [features/replays.md](features/replays.md) |
| Why are france.tv's Arte programmes missing, and which group does a replay land in? | [features/replays.md](features/replays.md) |
| Which arte.tv replays are listed, and how are seasons numbered? | [features/arte.md](features/arte.md) |
| Which RMC BFM Play replays are listed, and what does playing one need? | [features/rmc-replays.md](features/rmc-replays.md) |
| Which M6+ replays are listed, and what does playing one need? | [features/m6replay.md](features/m6replay.md) |
| Which Novo19 replays are listed, and which are Widevine? | [features/novo19.md](features/novo19.md) |
| Where do the LCP, Public Sénat, L'Équipe, CNews and T18 replays come from? | [features/dmsites.md](features/dmsites.md) |
| Which TV5Monde Plus replays are listed, how do they play, and why is France 24 not a source? | [features/tv5monde.md](features/tv5monde.md) |
| Which TF1+ replays are listed, which need an account, and how is their license asked for? | [features/tf1-replay.md](features/tf1-replay.md) |
| Which channels have catch-up, and how is a programme cut out of the live? | [features/france-tv.md](features/france-tv.md), [features/canalplus.md](features/canalplus.md) |
| What happens with DRM? | [features/m6plus.md](features/m6plus.md), [features/rmc.md](features/rmc.md), [features/canalplus.md](features/canalplus.md), [features/novo19.md](features/novo19.md), [decisions.md](decisions.md), [features/france-tv.md](features/france-tv.md), [features/dailymotion.md](features/dailymotion.md) |
| How does M6+ sign in, and what happens when the viewer removes the device? | [features/m6plus.md](features/m6plus.md) |
| How does RMC BFM Play sign in, and what happens when the viewer signs the TV out? | [features/rmc.md](features/rmc.md) |
| How does CStar play without an account, and why does CNews stay on Dailymotion? | [features/canalplus.md](features/canalplus.md) |
| What does the `license` export send, and where? | [features/m6plus.md](features/m6plus.md), [features/rmc.md](features/rmc.md), [features/canalplus.md](features/canalplus.md), [architecture/services.md](architecture/services.md) |
| How does TF1+ sign in, why does LCI need no account, and why a browser User-Agent? | [features/tf1plus.md](features/tf1plus.md) |
| How are BFM, Kick, Equidia and the local players resolved? | [features/players.md](features/players.md) |
| What does Antenne keep in storage, and for how long? | [architecture/overview.md](architecture/overview.md) |
| How is it tested without the network, and how is it checked live? | [architecture/testing.md](architecture/testing.md) |
| How is a release made? | [architecture/distribution.md](architecture/distribution.md) |
| Where did the protocol knowledge come from? | [decisions.md](decisions.md) |
