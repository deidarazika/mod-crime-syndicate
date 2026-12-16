# Crime Syndicate — v1.0.0 Master Checklist (`dev-v1.0`)

Status legend (only `[x]` counts as done):
- `[ ]` Open
- `[~]` Claimed fixed in `vX` (awaiting live playtest verification)
- `[x]` Verified in playtest (`vX`)

---

## 1. High-Priority Gameplay Foundations (Unaddressed Requests)

- [~] **Real In-Game Gang Base Raids (Zero Artificial Defender Spawns)** — claimed fixed in `v1.0.0-beta.1`: Selectable list of 27 real Leonida gang bases (`KNOWN_GANG_BASES`); leading a raid NEVER spawns fake defender waves — crew follows inside & fights native GTA VI gang defenders with verified red `BlipType::OBJECTIVE` blips.
- [~] **Real In-Game Jewelry Store Heists (Zero Artificial NPC Spawns)** — claimed fixed in `v1.0.0-beta.1`: Added selectable **Known Jewelry Stores** (`KNOWN_JEWELRY_STORES`, 8 Leonida stores); leading a Jewelry Heist spawns ZERO fake guards — crew covers doors while you loot display cases (`0% -> 100%`) and escape.
- [~] **Properly Scripted Lead Convoy Hits** — claimed fixed in `v1.0.0-beta.1`: Real moving armored cash van + armed escorts on nearest road, stop/disable van, grab marked bills, full entity/blip cleanup.
- [~] **Properly Scripted Lead Ransom Ops** — claimed fixed in `v1.0.0-beta.1`: Real VIP target + 2 bodyguards + luxury sedan, neutralize guards & capture VIP peacefully, escort VIP alive to green road drop-off, full entity/blip cleanup.

---

## 2. Major Operations (All 6 Ops + Core Reliability)

- [~] **Prison Break** (rock-solid 0 m/s SUV pickup -> drive to exact Wild Hog Helipad `-7320.2, 3224.5, 6.3` hdg `-2°` -> clear ambient helis -> tactical vests instead of parachute -> tight 8 m interior prison following -> dead soldier KIA blips & return mourning dialogue -> exact Wild Hog return landing -> 120s waiting SUV `"You coming, boss?"` with seamless chauffeur handoff) — claimed fixed in `v0.9.1`–`v1.0.0-beta.9`.
- [~] **Operation Skyfall Part 1** (immediate Mile Zero base map blip with verified `BlipType::LOCATION` + `RED`, full-pool live Vehicle entity tracking + red blips + apron fallback guarantee, natural 4★ scramble, X/N HUD counter, and permanent post-Skyfall base jet clearance persistence) — claimed fixed in `v0.9.4` & `v1.0.0-beta.10`.
- [~] **Operation Skyfall Part 2** (Private Jet always spawns at Wild Hog Airstrip with engines off, one-shot parachute, VCIA boarding, midair confrontation, sticky-bomb bailout & detonation) — claimed fixed in `v0.9.5` (never playtested end-to-end).
- [~] **Operation Debt Ceiling** (High-Altitude Lazer upgrade, Option A starry stratosphere, orbital satellite strike, Part 3 Coordinated Ace Squadron + Player Flight Telemetry adaptation + tank battalion, live `X/N` HUD counter, News wire, friendlier city, shop rebates, billionaire hit squads, Armstrong reassure) — shipped in `v0.9.0`, upgraded in `v1.0.0-beta.1` & `v1.0.0-beta.8`.
- [ ] **Yacht Heist, Military Jet Heist & Reserve Bank Heist**: Full end-to-end playtest verification (Reserve Bank never reported played).
- [~] **No Payout After WASTED (Uniform Across ALL Ops)** — claimed fixed in `v1.0.0-beta.1`: Guarded Prison Break (`v0.9.2`), Skyfall Part 1+2, Debt Ceiling, Lead Raid, Lead Jewelry, Lead Convoy, and Lead Ransom uniformly.
- [~] **Clean Fail / Abort / Retry (Zero Orphan Blips, Vehicles, or NPCs)** — claimed fixed in `v1.0.0-beta.1` across Skyfall, Debt Ceiling, Prison Break, and all Lead Ops (Yacht/Bank/Jet still need live playtest verification).
- [~] **Save / Load Integrity** — claimed fixed & unit-tested in `v1.0.0-beta.5`: Verified roster cap (7 managers), Yacht, Lazer, Skyfall, Debt Ceiling, prep flags, cash/vault/debt round-trip & empty/legacy old-save upgrade safety.

---

## 3. Returning & "Absent From Changelog" Audit Items

- [~] **Race-car driver driving in reverse** — claimed fixed in `v1.0.0-beta.2` (stripped `0x400` reverse flag from `ROAD_DRIVING_RACE`).
- [~] **Motorcycle "ghost rider" & idle delivery rider** — claimed fixed in `v1.0.0-beta.3` (all 3 bikes matched via `GarageCategory::Motorcycles`, upright `on_ground_properly` + verified `Seat::Driver` retry + immediate `order_drive`).
- [ ] **Semi-truck blockade (trailers, Switch Car, swerve)**: Needs live playtest verification in `beta.3`.
- [~] **Jet diversion AI (instant 180° turns, no missiles, instant heat drop)** — claimed fixed in `v1.0.0-beta.2` (smooth banked `smooth_jet_heading_step` turning + zero wanted wipe).
- [~] **Debug skip for Operation Skyfall Part 1** — claimed fixed in `v1.0.0-beta.1` (`Debug: Skip Skyfall Part 1` in Debug menu).
- [~] **Sgt. Kovacs lockout during Skyfall raids** — claimed fixed in `v1.0.0-beta.1` (`blocks_kovacs_for_op` covers Skyfall Part 1/2 & Debt Ceiling).
- [~] **"All base jets" as default Skyfall Part 1 target count** — claimed fixed in `v1.0.0-beta.1` (`part1_target_count: 0` default).
- [~] **Sea heli spawning half-sunk at Yacht** — claimed fixed in `v1.0.0-beta.1` (`YACHT_SEA_HELI_Z_OFFSET = +1.95 m`).
- [~] **Helicopter camera reverting to interior angle** — claimed fixed in `v1.0.0-beta.2` (always re-writes `PROP_USE_OUTSIDE_VEH_CAM = 1` so seat-shuffle cannot silently clear it).
- [~] **Phone navigation bouncing (Down->Up, L1/R1)** & **contextual heist tabs / D-pad Up yacht teleport lock during missions** — claimed fixed in `v1.0.0-beta.2` (`110 ms` nav debounce + Chase/Contextual Heist modes + Yacht teleport locked during active heists).
- [~] **Diversion chopper wiping wanted stars & side-door gunners**: Re-fixed in `v0.9.4` (also verify spawn clearance doesn't reintroduce collisions).
- [~] **Heli teleporting to ground**: Claimed fixed in `v0.9.1` (needs playtest confirmation).
- [~] **Wanted-star cap consistency (`5★` GTA VI max)** — claimed fixed in `v1.0.0-beta.1`: Cleaned up stale `6-star` / `six stars` UI & dialogue strings across Kovacs, Armstrong, and Diversions.
- [~] **Wild Hog Airstrip multi-asset spawn separation** — claimed fixed in `v1.0.0-beta.1` & `v1.0.0-beta.10`: Owned Lazer cleanly offset onto the **right side** of the runway pavement (`-7173.6, 3472.2, 6.3`), disjoint from Garage Plane, Prison Break Helipad (`-7320.2, 3224.5, 6.3`), and Skyfall Part 2 Private Jet.
- [ ] **PC hard-reboot at 4★**: Monitor during long-session soak test with crash-log review.

---

## 4. Speech Bubbles Polish

- [~] **Wrap, anti-orphan & single-bubble dedupe**: Claimed fixed in `v0.8.2` / `v0.9.1` / `v0.9.2` (not retested since `v0.8.2`).
- [~] **Zero jitter over moving speaker/vehicle/camera**, **Smooth fade in & fade out**, **Rounded 12 px corners**, & **Zero phrase truncation** — claimed fixed in `v1.0.0-beta.6` (dedicated D3D12-safe 9-slice `cs_speech.gfx` driven every render frame `g.every(0)` with sub-pixel EMA smoothing, continuous cubic fade-in/out, and dynamic multi-line non-truncating layout).
- [~] **No overlap with HUD/subtitles/phone + hide in Photo Mode, Pause Menu & cutscenes** — claimed fixed in `v1.0.0-beta.5` (`should_suppress_speech_full` checks `owns_gameplay_pad`, `phone_open`, `cutscene_active`, and ambient chases).
- [~] **Multi-speaker & long-line sequencing** (Manager SUV briefing) — claimed fixed in `v0.9.2` / `v1.0.0-beta.5` (single-speaker sequencer + wrap check; needs playtest verification).

---

## 5. Phone UI Overhaul (SYNDICATE OS)

- [~] **Heists tab JS fix**: Claimed fixed in `v0.9.3` (untested).
- [~] **Vanilla-style home screen with big icons** — claimed fixed in `v1.0.0-beta.2`: Crew, Heists, Garage, Money & HQ, Ops & Raids, News & Settings themed in active Gang Color.
- [~] **Readable layout & Gang Color theming** — claimed fixed in `v1.0.0-beta.2`: Gang Color dynamically themes Phone UI, live vehicles, crew markers & speech tags.
- [~] **Chase mode** — claimed fixed in `v1.0.0-beta.2`: With a wanted level, phone opens straight to Diversion, Clear Wanted, Pull Over, Call Escape Vehicle.
- [~] **Contextual heist mode** — claimed fixed in `v1.0.0-beta.2`: Active heist opens directly to Heist controls & locks Yacht teleport.
- [~] **Debug & rarely used Settings** grouped into one collapsible **Advanced / Debug Tools (Playtest)** drawer (collapsed by default) + Home tile gamepad focus fixed — claimed fixed in `v1.0.0-beta.3`.
- [~] **Consistent native Back / Double-Back nav (`B`/`○`/`Esc` -> Home -> Close, `2×` -> Instant Close, no `◀ Home` button) + True 2D Spatial Up/Down/Left/Right navigation + always-visible selection highlight + text-size & high-contrast options** — claimed fixed in `v1.0.0-beta.6`–`beta.8`.

---

## 6. Core Gameplay Gaps, Consistency & Player-Worthiness

- [ ] **Driver, pilot & passenger behavior**: Stop on approach, waypoint following, two-seaters.
- [~] **Crew loyalty & friendly fire (blocked crosshair)** — claimed fixed in `v1.0.0-beta.6` (fixed radians double-conversion bug in `poll_friendly_aim_block` using `basis_of(cam.rotation)[1]` + torso/head cylinder check + `SET_CAN_ATTACK_FRIENDLY(false)` + melee/fire disable).
- [~] **Real GTA VI Criminal Profile & Per-Manager Standing Orders (`Clean. In and out.` / `No witnesses`)** — claimed fixed in `v1.0.0-beta.6`–`beta.7` (clamped safely at `Psycho` so Crime Syndicate NEVER triggers `Irredeemable`, real-time alignment-reactive driver & soldier speech bubbles, zero cap-spam).
- [ ] **Diversions (all modes)**: Aircraft, Car, Boat, Jet, Semi Blockade playtest pass.
- [ ] **Dirty-money, payroll & laundering flows**: Full early-to-endgame money balance pass.
- [~] **Safehouse, HQ & front business locations scouted & verified in-world** — claimed fixed in `v1.0.0-beta.7` (all 16 catalog properties now use verified enterable GTA VI 1.0.2.1 interiors from `viper-mods/mod-safehouses`, skipping Jason's House; plus 1-tap Scout Waypoint + Pin Here helper).
- [~] **Gang Color across Phone UI, Garage Vehicles & Crew** — claimed fixed in `v1.0.0-beta.2` (awaiting playtest verification).
- [~] **Unified blip color language** (friendly green, objective yellow, enemy red) + guaranteed cleanup after every op — claimed fixed in `v1.0.0-beta.5` (standardized drop-off objective blips to Yellow + Playtest Runner live audit readout).
- [~] **Tiered notifications**: One at a time, urgent first (`v0.9.4` heist ambient silence).
- [~] **Full string proofread** — claimed fixed in `v1.0.0-beta.5` (eliminated final stale `6-star` strings in Armstrong surrender & Dirty Cop ambush).
- [~] **Device-matched button prompts everywhere** (DualSense / Xbox / KB+M) — claimed fixed in `v1.0.0-beta.5` (SYNDICATE OS `#hintBar` dynamically switches DualSense/Xbox/KB+M prompts).
- [~] **Guided first steps only** — claimed fixed in `v1.0.0-beta.5` (`onboarding_step_hint`: first recruit -> first job -> first vehicle -> silent sandbox).
- [~] **Input conflict check** — claimed fixed in `v1.0.0-beta.5` (`owns_gameplay_pad` blocks Photo Mode/Pause Menu/Map/Cutscenes; Yacht teleport locked during active heists).
- [~] **Dialogue repetition cap & quiet during chases/cutscenes** — claimed fixed in `v1.0.0-beta.2` (`25 s` repeat cooldown + chase/phone/cutscene suppression).
- [ ] **Long-session crash-free soak test** + pre-release smoke test + final store description & canonical filename check.
