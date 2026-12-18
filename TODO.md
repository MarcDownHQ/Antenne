# TODO

Small, concrete work: fixes, chores, decisions to make before a roadmap item starts. Features go in
[ROADMAP.md](ROADMAP.md). Delete an entry when it is done.

## Open decisions

- [ ] **Refused Dailymotion masters.** A signed master answers 403 (`E005`) on about one fetch in twenty; the
      Nightglass relay asks a 403, 502 or 503 once more since PR #44, shipped in Nightglass 0.6.0. Measure the
      failure rate left on a 0.6.0 build.
- [ ] **Overseas viewers.** France TV's country goes to k7, so a viewer in Guadeloupe would get Guadeloupe La 1ère,
      but the catalog leaves it out. Decide between listing the seven stations for everyone (an error from mainland)
      or a setting.

- [ ] **Nouvelle-Calédonie La 1ère.** It played from mainland France on the morning of 2026-12-09 and k7 refused it
      that evening (code 2009, as for the La 1ère stations left out). Check again; if it stays refused, it leaves the
      catalog with them.
- [ ] **CNews in a standalone player.** Through the Nightglass relay, mpv stops on corrupt packets ("Errors when
      loading file"); 0.1.0 does the same. Find whether the relay or the Dailymotion stream is at fault.
- [ ] **Play an RMC BFM Play replay signed in.** Without an account the player page gives no `video`, so a replay's
      format was never seen: Antenne assumes Widevine HLS with a play token, as the lives. Play one with the owner's
      sign-in and record its shape in `brain/architecture/services.md`. The canary counts the sign-in prompt as a
      pass for `rmc-replay`, so it cannot catch a playback regression until it has an account.
- [ ] **Check the Nightglass 0.6.0 fixes live.** Each was found against a PR build, reported, and fixed on
      Nightglass master before 0.6.0; none has been played again on a 0.6.0 build.
      1. M6+: Widevine 4.10 answers `kNoKey` to video samples of two or more subsample entries, so desktop plays
         that video through the CDM's own decoder (PR #48; the four channels played that way on 2026-11-30, see
         `brain/features/m6plus.md`). The license's keys arriving after the `done` of `updateSession` are now
         counted (`187dcab`); M6+ should play with no workaround outside Antenne.
      2. CStar: canalplus.com's license gives Google's desktop CDM the audio and 540p keys only. Since PR #49
         Nightglass picks only qualities whose key the license gave, so the full player should play CStar at
         540p rather than nothing.
      3. RMC BFM Play: the Broadpeak streams put `EXT-X-DISCONTINUITY` at programme and ad splices, which stepped
         the video back 0.6 s and drifted sound and picture 1.2 s apart for about 10 s on 2026-11-30 (see
         `brain/features/rmc.md`). The decoder path now realigns each discontinuity sequence (`8fb7dbe`).
- [x] **Play-time prompts.** Nightglass now shows an `action-required` from `stream-url` in a window with the code
      and asks again on its own: on 2026-11-30 M6 started within 7.5 s of the pairing's approval, without playing
      the channel again.

- [ ] **RMC BFM Play refresh token lifetime.** Not measured; the connect site's own refresh cookie lasts about 180
      days. When it ends, renewal is refused and the viewer is asked for a code again.

- [ ] **TF1+ plays longer than 4 hours.** The address mediainfo gives carries a delivery token valid 4 h; what the
      stream does once it expires mid-play was not observed. TF1's own player asks mediainfo again every minute. If
      it stops, Nightglass would have to ask `stream-url` again, or Antenne relay and refresh the master.
- [ ] **TF1+ refresh token lifetime.** The TV's refresh token is replaced at each renewal; how long an unused one
      lasts was not measured (the web one's cookie lasts about 182 days). When it ends, the viewer is asked for a code
      again.

- [ ] **CStar catch-up in Nightglass.** Checked with the smoke tool only (a static manifest of the half hour asked
      for, its first segments fetched). Play a past programme in the app; and decide whether "Watch from the start"
      on a programme still on, which stops at the moment it was opened, needs Nightglass to start a dynamic manifest
      at its earliest segment.

## Small work

- [ ] EasyBroadcast with `token_authentication` on appends the token to the master only; the service also wants it
      on variant addresses that lack it. Untested (TVR has no token): needs a filtered relay if a channel turns it
      on.
- [ ] The TG+ logo is a Kick upload URL that changes when the channel changes its picture; read
      `user.profile_pic` at catalog time if it breaks.
- [ ] France 3 editions all show the France 3 logo; France TV has no per-edition logo.
