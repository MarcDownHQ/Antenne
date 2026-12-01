# TODO

Small, concrete work: fixes, chores, decisions to make before a roadmap item starts. Features go in
[ROADMAP.md](ROADMAP.md). Delete an entry when it is done.

## Open decisions

- [ ] **Refused Dailymotion masters.** A signed master answers 403 (`E005`) on about one fetch in twenty; the
      Nightglass relay asks a 403, 502 or 503 once more since PR #44. Measure the failure rate left once a Nightglass
      release ships it, and require that release in the README.
- [ ] **Overseas viewers.** France TV's country goes to k7, so a viewer in Guadeloupe would get Guadeloupe La 1ère,
      but the catalog leaves it out. Decide between listing the seven stations for everyone (an error from mainland)
      or a setting.

- [ ] **Nightglass decryption bugs that stop the M6+ channels.** Found on 2026-11-26 against PR #48 (`8f941fd`),
      reported to Nightglass, worked around outside Antenne for the live check. Require the Nightglass release that
      fixes them in the README.
      1. Widevine 4.10 answers `kNoKey` to any video sample of two or more subsample entries: on desktop it
         releases video only through its own decoder. Nightglass PR #48 plays it through that decoder (CPU
         only): the four M6+ channels played that way on 2026-11-30, M6 alone at 1080p and all four in a 4-tile
         multi-view (see `brain/features/m6plus.md`).
      2. The helper sends a session's `keys` after the `done` of its `updateSession`; the client reads the keys
         when `done` arrives, so a license can fail with "The licence holds no key Nightglass may use (none)".
- [x] **Play-time prompts.** Nightglass now shows an `action-required` from `stream-url` in a window with the code
      and asks again on its own: on 2026-11-30 M6 started within 7.5 s of the pairing's approval, without playing
      the channel again.

- [ ] **CStar in Nightglass's full player.** canalplus.com's license gives Google's desktop CDM the audio key and the
      540p key only; the 720p and 1080p keys are not in it. Nightglass's decoded stream picks the tallest picture
      under its cap (1080p in the full player, 720p in a large tile) and every picture is then refused ("No key for
      ..."): on 2026-12-01 nothing played for over two minutes and no error came back. With the 540p cap of a small
      multi-view tile CStar played 94 s without a gap. Reported to Nightglass: pick only representations whose key
      the license gave, or drop to one when pictures are refused. Require the Nightglass release that does it in the
      README.
- [ ] **RMC BFM Play splices.** The Broadpeak streams of RMC BFM Play put `EXT-X-DISCONTINUITY` at programme and
      ad splices. Nightglass #48's decoded HLS path does not handle it: crossing one on RMC Découverte on 2026-11-30
      stepped the video's timestamps back 0.6 s and drifted sound and picture 1.2 s apart for about 10 s (see
      `brain/features/rmc.md`). Reported to Nightglass; require the release that handles it in the README.
- [ ] **RMC BFM Play refresh token lifetime.** Not measured; the connect site's own refresh cookie lasts about 180
      days. When it ends, renewal is refused and the viewer is asked for a code again.

- [ ] **TF1+ plays longer than 4 hours.** The address mediainfo gives carries a delivery token valid 4 h; what the
      stream does once it expires mid-play was not observed. TF1's own player asks mediainfo again every minute. If
      it stops, Nightglass would have to ask `stream-url` again, or Antenne relay and refresh the master.
- [ ] **TF1+ refresh token lifetime.** The TV's refresh token is replaced at each renewal; how long an unused one
      lasts was not measured (the web one's cookie lasts about 182 days). When it ends, the viewer is asked for a code
      again.

## Small work

- [ ] EasyBroadcast with `token_authentication` on appends the token to the master only; the service also wants it
      on variant addresses that lack it. Untested (TVR has no token): needs a filtered relay if a channel turns it
      on.
- [ ] The TG+ logo is a Kick upload URL that changes when the channel changes its picture; read
      `user.profile_pic` at catalog time if it breaks.
- [ ] France 3 editions all show the France 3 logo; France TV has no per-edition logo.
- [ ] `epg-id` is empty everywhere until M2 decides where guide data comes from.
