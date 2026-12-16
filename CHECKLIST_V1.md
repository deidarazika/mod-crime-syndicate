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

- [~] **Prison Break** (open-road SUV, full stop before exit, rifles in hand, masked pilot, forward takeoff, faster touchdown, en-route dialogue, yard combat, visible cover chopper, Wild Hog Airstrip LZ) — claimed fixed in `v0.9.1`–`v0.9.4` (untested since `v0.9.2`).
- [~] **Operation Skyfall Part 1** (zero fake/stationary spawned jets, track & blip existing native Mile Zero jets with `BlipType::OBJECTIVE` + `RED`, natural 4★ scramble, X/N HUD counter) — claimed fixed in `v0.9.4`.
- [~] **Operation Skyfall Part 2** (Private Jet always spawns at Wild Hog Airstrip with engines off, one-shot parachute, VCIA boarding, midair confrontation, sticky-bomb bailout & detonation) — claimed fixed in `v0.9.5` (never playtested end-to-end).
- [~] **Operation Debt Ceiling** (High-Altitude Lazer upgrade, Option A starry stratosphere, orbital satellite strike, Part 3 descent + tank battalion, live `X/N` HUD counter, News wire, friendlier city, shop rebates, billionaire hit squads, Armstrong reassure) — shipped in `v0.9.0`, X/N counter & `WASTED` guard added in `v1.0.0-beta.1` (untested in playtest).
- [ ] **Yacht Heist, Military Jet Heist & Reserve Bank Heist**: Full end-to-end playtest verification (Reserve Bank never reported played).
- [~] **No Payout After WASTED (Uniform Across ALL Ops)** — claimed fixed in `v1.0.0-beta.1`: Guarded Prison Break (`v0.9.2`), Skyfall Part 1+2, Debt Ceiling, Lead Raid, Lead Jewelry, Lead Convoy, and Lead Ransom uniformly.
- [~] **Clean Fail / Abort / Retry (Zero Orphan Blips, Vehicles, or NPCs)** — claimed fixed in `v1.0.0-beta.1` across Skyfall, Debt Ceiling, Prison Break, and all Lead Ops (Yacht/Bank/Jet still need live playtest verification).
- [ ] **Save / Load Integrity**: Verify roster cap (7 managers `[~] v0.9.2`), Yacht, Lazer, prep flags, cash/dirty cash/vault/debt across save & reload, plus old-save upgrade to `v1.0.0` and brand-new save.

---

## 3. Returning & "Absent From Changelog" Audit Items

- [ ] **Race-car driver driving in reverse**: Audit & fix in `src/empire.rs`.
- [ ] **Motorcycle "ghost rider" & idle delivery rider**: Audit & fix in `src/empire.rs`.
- [ ] **Semi-truck blockade (trailers, Switch Car, swerve)**: Audit & fix in `src/diversion.rs`.
- [ ] **Jet diversion AI (instant 180° turns, no missiles, instant heat drop)**: Audit & fix in `src/diversion.rs`.
- [~] **Debug skip for Operation Skyfall Part 1** — claimed fixed in `v1.0.0-beta.1` (`Debug: Skip Skyfall Part 1` in Debug menu).
- [~] **Sgt. Kovacs lockout during Skyfall raids** — claimed fixed in `v1.0.0-beta.1` (`blocks_kovacs_for_op` covers Skyfall Part 1/2 & Debt Ceiling).
- [~] **"All base jets" as default Skyfall Part 1 target count** — claimed fixed in `v1.0.0-beta.1` (`part1_target_count: 0` default).
- [~] **Sea heli spawning half-sunk at Yacht** — claimed fixed in `v1.0.0-beta.1` (`YACHT_SEA_HELI_Z_OFFSET = +1.95 m`).
- [ ] **Helicopter camera reverting to interior angle**: Audit & verify camera enforcement stability.
- [ ] **Phone navigation bouncing (Down->Up, L1/R1)** & **contextual heist tabs / searchlight dimming / D-pad Up yacht teleport lock during missions**: Audit & fix.
- [~] **Diversion chopper wiping wanted stars & side-door gunners**: Re-fixed in `v0.9.4` (also verify spawn clearance doesn't reintroduce collisions).
- [~] **Heli teleporting to ground**: Claimed fixed in `v0.9.1` (needs playtest confirmation).
- [~] **Wanted-star cap consistency (`5★` GTA VI max)** — claimed fixed in `v1.0.0-beta.1`: Cleaned up stale `6-star` / `six stars` UI & dialogue strings across Kovacs, Armstrong, and Diversions.
- [~] **Wild Hog Airstrip multi-asset spawn separation** — claimed fixed in `v1.0.0-beta.1`: 4 disjoint tarmac pads (`>= 30 m` apart) for Garage Plane, Owned Lazer, Prison Break LZ, and Skyfall Part 2 Private Jet.
- [ ] **PC hard-reboot at 4★**: Monitor during long-session soak test with crash-log review.

---

## 4. Speech Bubbles Polish

- [~] **Wrap, anti-orphan & single-bubble dedupe**: Claimed fixed in `v0.8.2` / `v0.9.1` / `v0.9.2` (not retested since `v0.8.2`).
- [ ] **Zero jitter over moving speaker/vehicle/camera**: Keep bubbles steady over the speaker's head including inside moving vehicles.
- [ ] **Smooth fade in & fade out**: Replace stepped fade with smooth alpha ramp.
- [ ] **No overlap with HUD/subtitles/phone + hide in photo mode & cutscenes**.
- [ ] **Multi-speaker & long-line stress test** (Manager SUV briefing).

---

## 5. Phone UI Overhaul (SYNDICATE OS)

- [~] **Heists tab JS fix**: Claimed fixed in `v0.9.3` (untested).
- [ ] **Vanilla-style home screen with big icons**: Crew, Heists, Garage, Money, Messages, News, Settings.
- [ ] **Readable layout**: 6–8 items per screen max, large fonts readable from couch distance, common actions (call vehicle, bail, launder) 2–3 presses away.
- [ ] **Chase mode**: With a wanted level, phone opens straight to Diversion, Clear Wanted, Pull Over, Call Vehicle.
- [ ] **Contextual heist mode**: During an active heist, show only that heist's controls.
- [ ] **Debug & rarely used Settings** grouped into one app, hidden/gated in release.
- [ ] **Consistent back button + always-visible selection highlight + text-size & high-contrast options**.

---

## 6. Core Gameplay Gaps, Consistency & Player-Worthiness

- [ ] **Driver, pilot & passenger behavior**: Stop on approach, waypoint following, two-seaters.
- [ ] **Crew loyalty & friendly fire**: Verify across all combat & follow scenarios.
- [ ] **Diversions (all modes)**: Aircraft, Car, Boat, Jet, Semi Blockade playtest pass.
- [ ] **Dirty-money, payroll & laundering flows**: Full early-to-endgame money balance pass.
- [ ] **Safehouse, front & HQ locations**: Scouted real locations (proper HQ instead of placeholder house).
- [ ] **Unified blip color language** (friendly green, objective yellow, enemy red) + guaranteed cleanup after every op.
- [ ] **Tiered notifications**: One at a time, urgent first (`[~] v0.9.4` heist ambient silence).
- [ ] **Full string proofread**: No duplicates, placeholders, wrong prices, or wrong star counts.
- [ ] **Device-matched button prompts everywhere** (DualSense / Xbox / KB+M).
- [ ] **Guided first steps only**: Clear first recruit, first job, first vehicle, then open sandbox.
- [ ] **Input conflict check**: Vanilla controls (D-pad Up phone, Triangle in photo mode) & other VIper mods (Safehouses, tracker remover, flight ceiling).
- [ ] **Dialogue repetition cap & quiet during chases/cutscenes**.
- [ ] **Long-session crash-free soak test** + pre-release smoke test + final store description & canonical filename check.
