# Changelog

## v1.0.1

- Snitch map rebuilt from scratch with a persistent canvas shell, 512 m x 512 m spatial road-breadcrumb tiles (LRU cap 128), single unified rAF loop with follow lerp, heading unwrap and damped zoom (75 m to 6000 m), guaranteed LB / RB zoom, local-only snitch_map.png hook, and 81 POIs with GTAVIMap / jeanropke credit.
- Papergram fixes and Drivers group chat: fixed repeated replies being dropped by the 3-message dedupe, preserved group tab scroll positions, disabled sent reply pills until the contact replies again, and added a pinned Drivers chat (Carmen, Marco, Rico, Morales, Vega) with ownership gating and safe favorite-or-owned vehicle summoning.
- Turbo and Driver Spotlight: transparent hero with 127 2x RGBA vehicle WebPs, 12 paint swatches, 5 Memoji busts, 5 upright driver cutouts, P-996 LAZER (tv-17), horizontal 44 px Driver pills, couch-readable Driver Spotlight, named delivery subtitles, and removed Rico Pen Drive UI from Turbo.
- Home and UI fixes: isolated Pinheist / Live Activity Details and Wanted Call Ride focus keys, linear 10,000 = 360 deg WashApp dial, removed Rearrange Apps button, plus ongoing Skyfall / Debt Ceiling / Favours / Speech UI updates.

## v1.0.0

Crime Syndicate 1.0: SYNDICATE OS 2, the phone rebuilt from deidarazika's design (his layouts, wallpaper, pictures and faces; thank you!). The code is beta.46's; betas 1 to 30 already shipped in 0.9.3 to 0.9.7.

- **New phone: apps on a Home screen**. A opens an app, B goes back a level and then to Home, B on Home puts the phone away. A boot screen plays the first time you take the phone out in a session, and Home's top card shows your most important notification.
- **Papergram (messages)**: one chat per contact, every chat ends with two reply choices that can act (pay Kovacs or the Senator, clear wanted, break out an arrested Elite), each contact answers from what is actually happening, and each squad keeps its own chat history (Status report replaces Hold position). Soldiers and managers have faces.
- **Pinheist (heists)**: a LIVE card while an operation runs, only the heists you unlocked, and every launch asks first with its odds, crew and time.
- **Gigslist (jobs)**: every job type you can send a squad on, with icons, and Active Operations with crew, Auto Manager, time left and progress.
- **WashApp (money)**: Dirty / Clean / Owed balances, launder the amount you choose with a dial, and this week's payroll split into crew, managers and specialists.
- **Snitch (map)**: Quick Diversion on top, gang bases and up to 20 saved pins kept with your game.
- **The Wire (news)** follows what you do (jewelry store hits, cleared gang hideouts, police cordons), with pictures.
- **Turbo (vehicles)** and **Zillion (properties)** rebuilt with vehicle renders and property pictures.
- **Settings** rebuilt (Look and Feel, Controls, Crew, ...), with a new setting for how often Elites get arrested (now 8% per job, was 16%); arrested Elites queue up (up to 3) and are broken out one at a time.
- **TestFright (playtest missions)**: your total points with a progress bar, plus the developer tools (flight recorder, Lazer scan, Dump current vehicle).

## v1.0.0-beta.46

- Zillion rebuilt after deidarazika's Zillion screens, with his property pictures (thank you!):
  Properties / Fronts / Investments tabs (LB / RB), each property with its picture, district and
  an OWNED or FOR SALE price tag (owned first), fronts with what they launder a day and their perk.
  A property page shows the picture, guards and pin status, its features, Set Waypoint, Fast Travel
  or Buy, Pin My Position and Reset Pin; the HQ shows the Vice Tower helipad. Buy where you stand
  has its own page. The on-site card (perk, Sleep & Save, Clear NPCs, Wardrobe, Guards, HQ
  chopper) shows on top when you are at one of your properties.

## v1.0.0-beta.45

- Turbo rebuilt after deidarazika's Turbo screens, with his vehicle renders (thank you!):
  Cars / Motorcycles / Boats / Aircraft tiles with how many you own, a list per category with each
  vehicle's picture and its real make and model, a vehicle page with its driver (Rico, Vega,
  Marco, Morales or Carmen, with their portraits), Call to Me or Buy, and a Ride Status page while a
  vehicle is on its way (Pull Over and Stop, Skip ride, Take the Wheel). The renders take your gang
  colour. Your yacht and the LAZER show up in Boats and Aircraft once you own them. The driver
  tools (Ride to Waypoint, Take the Wheel, Skip the Trip, Shop, Colour, Paint) stay on Turbo's
  first page.
- The Wire uses deidarazika's news pictures (jewelry store, gang hideout, police cordon, port,
  news helicopter, senator, office tower) for each story.
- Snitch's map and lists use his pins: gang bases, your pins and you.

## v1.0.0-beta.44

More from deidarazika's playtest (thank you!):

- Paying Sgt. Kovacs or Senator Armstrong with a Pay button now shows your message in their chat
  ("Here's your money, Sergeant." / a cold reminder for the Senator of who keeps the receipts) and
  they answer it.
- Confirmed and tested for every squad (Alpha to Foxtrot): each keeps its own chat history, and
  Status report shows your sent "Status report." first, then the squad leader's answer.

## v1.0.0-beta.43

Fixes and ideas from deidarazika's playtest (thank you!):

- Papergram replies follow real conversation rules in every chat: a reply you used disappears
  until that contact writes again, and only replies you use often stay (Get over here, Status
  report, Clear my stars, Get my boys out, the breakout choices).
- Every contact now answers you, from what is actually happening: Kovacs tells you why he can't
  clear your stars (cops have eyes on you, six stars, he just did one, you're clean, no cash) or
  what it cost and how his rate is climbing; Viktor answers Keep the crew sharp with a follow-up;
  managers send real numbers; the Senator is menacing now, not scared.
- Pay buttons (Kovacs, the Senator) show only on the newest demand and go away once paid (or once
  you tell Kovacs to relax) until he asks again. Hire buttons go away once the specialist is hired.
- Each squad keeps its own chat history. Hold position is replaced by Status report: the squad
  leader answers with members, where they are and the current orders.
- Arrested Elites queue up (up to 3): Send the boys to get them breaks them out one at a time
  automatically, and Call my SUV lets you lead a raid at any point. The urgent notification leaves
  once you choose and comes back only when that choice is over. The Operations Desk reports each
  breakout.
- Elite arrests are half as likely (8% per job, was 16%), with a new setting under Settings > Crew
  > Elite Arrests: Off, Rare (4%), Normal (8%), Often (16%).
- Home: the "1 of 2" chip over the urgent Open Chat button is gone (the Notifications button
  already counts them).
- Phone brightness: only the wallpaper behind an open app is dimmed (to 85%); Home and app content
  are no longer darkened.
- Gigslist: each job shows an icon (balaclava, diamond, armoured truck, money bag, globe) instead of
  its name repeated in a yellow box.
- WashApp Launder: Right on the dial raises the amount instead of jumping to the Launder button.
- Snitch: the map draws in with a radar-sweep reveal the first time it opens, and the same screen
  is ready as the building state for the upcoming map bake.

## v1.0.0-beta.42

- TestFright > Developer tools > Dump current vehicle: writes what the game lets mods read about
  the vehicle you are in (model and its name, tint colour, every customisation item per slot and
  which are fitted, part flags, tyres, doors, dirt, body health, engine power) to
  vehicle_dump_<date>_<time>.json in the mod's folder and shows "Saved <file>". Dump a car, paint
  it at a shop, dump it again and compare the two files. Fields GTA VI does not expose to mods yet
  (colour indices, livery, mod kit, extras, tyre smoke, window tint, neon, plate) are listed in
  each file under not_readable.

## v1.0.0-beta.41

- TestFright rebuilt after deidarazika's playtest screens: your total points with a progress bar,
  the tier bar and each mission with its points and result. A mission page shows its steps as a
  checklist you tick off with a timer, and the Report Form has Pass / Issue / Skip buttons for
  every question and Send Report. The developer tools moved to their own page.

## v1.0.0-beta.40

- Settings rebuilt after deidarazika's settings screens: a list of Look and Feel, Controls, Crew,
  Alerts and About, each a page of real settings. Gang colour is picked from colour swatches,
  choices like button prompts, hint notifications, text size, lethality and notifications are
  pick-one bars (Left / Right, A), and on/off settings are switches.

## v1.0.0-beta.39

- The Wire rebuilt after deidarazika's news screens: a big top story and a list of smaller ones,
  each opening a full article page ("Leonida Daily").
- New: the news now follows what you do. Squad jobs (a jewelry store hit, a gang hideout cleared, an
  armored truck robbed, a kidnapping payout, or police stopping the job with arrests), every
  high-risk heist, and an elite sent to the state pen make the paper, with how long ago it
  happened. The last 30 stories are kept with your game. Pictures are placeholders until the news
  art is ready.
- Fixed: tall cards (like the Snitch map) could get squeezed instead of the page scrolling.

## v1.0.0-beta.38

- Snitch rebuilt after deidarazika's map screen: Quick Diversion on top (launch, or choose Aircraft /
  Car / Boat / Jet crew / semi blockade), then Gang Bases | My Pins (LB / RB switch) with a map of
  the gang bases, your pins and you (to scale; the map picture comes later), and the lists with
  Set Waypoint.
- New: saved pins. Pin Current Location saves where you stand (up to 20, kept with your game),
  each pin can set your GPS or be deleted, and Export Coordinates now writes them into
  syndicate_locations.txt with the other scouted spots.

## v1.0.0-beta.37

- WashApp rebuilt after deidarazika's money screens: big Dirty / Clean / Owed balances, the next
  payroll, Launder and Withdraw.
- New: launder the amount you choose. The Launder page has a dial: Left / Right change the amount
  in steps, A or Launder washes exactly that much (same fee and crew-cut settlement as before),
  with the fee and what you keep shown. Emergency Wash (22%) stays below it.
- Payroll page: this week's payroll split into crew, managers and specialists with the total and
  how far through the pay week you are, plus what is owed to families and unpaid crew cuts.

## v1.0.0-beta.36

- Gigslist rebuilt after deidarazika's job screens. The board lists every job type you can send a
  squad on (pay range and Rep), the running jobs and your fences. Picking a job opens Plan Squad
  Operation: Mission Type, Target Location, Squad Size and Lead It Yourself as rows you change with
  A or Left / Right, then odds, duration and your share, and DISPATCH SQUAD NOW.
- Active Operations lists every running job with its crew, Auto Manager, time left and a progress
  bar, with a shortcut to your Real Estate & Fronts in Zillion.

## v1.0.0-beta.35

- Papergram rebuilt after deidarazika's chat screens. The chat list shows every contact you have
  (Managers and Squads pinned, each specialist once unlocked, the Operations Desk while an arrest is
  open) with avatar, last message, time and unread count. Every contact keeps its own chat history
  (the last 30 messages, saved with your game).
- Every chat ends with two reply choices instead of a text box; some also act (pay Kovacs, clear
  your stars, pay the Senator, bail everyone out, call backup, send the strike crew or lead the
  prison break yourself). The lines are drafts for deidarazika to rewrite.
- Managers chat: a strip of your managers (LB / RB switch), the selected manager's card with
  Squad / Role / Order, the idle reserve, Meet up (Call SUV) and Scan Nearby with recruits.
- Squads chat: a strip of squads (LB / RB switch) with available / members, the squad card (Call
  Backup, Send Home, Stand Down, family fund, party, bail all), and one card per soldier with their
  stats, status and Call to Me / Send Home / Bail / Break Out. A soldier opens their profile
  (stats bars, actions, Cut).
- Faces: soldiers and managers get a face from deidarazika's 16-soldier and 16-manager sheets
  (soldiers by gender), the same face every time; "Change face" picks another and remembers it.
  The six specialists and the squad leader use their own portraits.
- Specialist chats show their real terms pinned at the top (Kovacs' weekly bribe and Clear Wanted
  price, Elena's laundering, Leek's and Viktor's perks, Mercer's bail terms, the Senator's payroll
  and perks) with their buttons.
- The arrest message now shows the Prison Break card and the two choices ("Send the boys to go get
  him." / "Call my SUV. I'll do it myself."). After your first Reserve Bank win an unknown number
  texts you.
- Home: the top card now shows your most important notification (arrest, live heist, unread chat,
  overdue payroll) with Open Chat; with two or more, a Notifications button lists them all.
- Fixed: the "Open Heists" button in messages did nothing since beta.32.

## v1.0.0-beta.34

- SYNDICATE OS: the selected button now always shows a white outline, including the big Launch
  buttons in Pinheist, the Strike Crew / Part 1 / Part 2 buttons and the prep tiles, which showed
  no selection before (reported by deidarazika).
- Pinheist lists only the heists you have unlocked (or own, or already finished); locked ones no
  longer appear. With none unlocked it says what opens the first one.

## v1.0.0-beta.33

- Home screen matched to deidarazika's reference: round app icons at his size and spacing (4 per
  row, the last row centered), lighter labels, the "All quiet" widget and the app name pill at his
  size and position, and a red dot (no number) on apps that need you.
- Pinheist rebuilt after his heist screens. The board shows a LIVE card while an operation runs,
  the Emergency Op (Prison Break) card with its two preps and Strike Crew / Lead Break, then one
  card per operation (Op 1 to Op 5) with its status. Each operation opens its own page: the
  description, the Meet Managers card with Call SUV, one card per prep with its price and boost,
  and a big Launch button. Skyfall shows the owned jet, Part 1 / Part 2 cards and the prep tiles;
  Debt Ceiling shows its three preps as tiles and the Armstrong payment. A live panel shows the
  running operation with its controls.
- Every heist launch now asks first ("Launch Reserve Bank? 48% odds • 8 crew • ~6h. Real risk of
  KIA and losses." Not yet / Launch); B is Not yet.
- The flight recorder and Lazer scan tools left the Skyfall page; they are in TestFright.

## v1.0.0-beta.32

- SYNDICATE OS 2, phase 1 of the phone overhaul designed by deidarazika (his layout, wallpaper and
  app icons): the phone is now a home screen of apps instead of one app with six tabs. Home has
  his wallpaper, a status bar (clock, signal, 5G, battery) and the ten apps in his order:
  Papergram, Turbo, Gigslist, Pinheist, WashApp, Zillion, Snitch, The Wire, Settings and
  TestFright. A widget on top shows what matters now: the heat panel when you are wanted
  (Diversion, Clear Wanted, Pull Over, Call Ride), a live heist, your ride, overdue payroll, or
  "All quiet" with the next payroll. Papergram shows unread messages as a badge.
- The old screens live in their apps, restyled after his heist screens: Papergram (messages,
  specialists, managers, squads, ops log), Turbo (garage), Gigslist (squad jobs and fences),
  Pinheist (heists), WashApp (money and laundering), Zillion (properties and investments), Snitch
  (Quick Diversion, gang bases, coordinate export), The Wire (news), Settings, and TestFright
  (Playtest Missions and the developer tools, in every version).
- Navigation: A opens an app, B goes back a level, then to Home; B on Home puts the phone away.
  There is no double-tap close. The phone always comes out on Home. LB / RB (Q / E) switch the
  vehicle categories in Turbo and the tiers in TestFright, and do nothing elsewhere.
- A SYNDICATE OS boot screen plays the first time you take the phone out in a game session.
- Coming next: Papergram chats per contact with reply choices, notifications, and the new layouts
  for each app. Missing pictures (vehicles, properties, map, news) use placeholders until then.

## v1.0.0-beta.31

- Beta channel catch-up with v0.9.7: B / Circle (Backspace / Esc on keyboard) on any SYNDICATE OS
  tab goes back to the Home Screen instead of putting the phone away; B on the Home Screen closes
  the phone. beta.30 still had the 0.9.6 page, which reported its screen in a form the mod could
  not read, so the phone never knew it was on a tab. Thanks to deidarazika for the report.

## v0.9.7

- SYNDICATE OS phone: B / Circle (and Backspace / Esc on keyboard) on any tab now goes back to the
  phone's Home Screen instead of putting the phone away; B on the Home Screen closes the phone.
  The page reported which screen it was on in a form the mod could not read, so the phone never
  knew it was on a tab; it now does, and uses the framework's back capture (also after closing and
  reopening the phone on a tab). Thanks to deidarazika for the report.

## v0.9.6 (Mainline Release — SYNDICATE OS Playtest Missions QA Runner & Major Polish Rollup)

- **Gamified In-Game `Playtest Missions` QA Runner (`src/playtest_missions.rs`, `src/phone.rs`, `src/phone_ui.html`)**:
  - Embedded all **95 guided playtest missions** across Tiers 1–5 + Bonus (`T1-01`..`T5-04`, `X-01`..`X-07`) directly inside SYNDICATE OS (`Playtest Missions` launcher right on the Home Screen).
  - **`Random Next Mission`** (bottom-up pyramid picker from the lowest incomplete tier), **`Browse by Tier`** (`T1`–`T5` + `Bonus`), persistent **QA Points** & completion tracking across sessions, **1-tap D-Pad/Enter `CHECK` answers** (`PASS` / `ISSUE` / `SKIP` — zero typing!), and **`Finish & Export Report`** writing structured `=== PLAYTEST_MISSION_REPORT ===` blocks to `viper_crime_syndicate.log` and `mods\viper-crime-syndicate\crime_syndicate_qa_<ID>.txt`.
- **Operation Skyfall & Private Jet Overhaul**:
  - Baked all 24 verified Mile Zero Base Lazers with clean red blips, frozen tarmac state, and homing lock-on; eliminated feed notification spam & 3-second loops.
  - Smooth straight-runway takeoff + mathematically non-reversing forward-only closed-loop flight across all 3 legs + slow safe VCIA taxiing (`5–7 m/s`, `2.8–3.5 m/s` on turns) to the exact recorded parking spot.
  - Real live **Senator Armstrong NPC** arriving in a **gloss-black executive escort SUV** with chauffeur, stepping out, walking to the Nimbus left cabin door, and boarding the rear passenger cabin!
  - Fixed Nimbus rear passenger cabin seat selection (`rideable_seats` no longer clamps multi-seat aircraft down to co-pilot seat `0`).
- **Universal Called-Car, Prison Break & SYNDICATE OS Polish**:
  - Universal upstream road-node spawner (all called cars spawn upstream driving forward toward Jason, never requiring a U-turn/reverse), zero ground clipping (`SET_VEHICLE_ON_GROUND_PROPERLY`), rear-right backseat boarding on 4-door SUVs, real native door-opening animation, 1-tap `Skip Trip -> Arrive` banner at the top of the phone during any SUV ride, and safe Wild Hog runway drop-off offset clear of the extraction chopper.
  - Sequential Heists tab (`Op 1`–`Op 5`) + 1-tap `Playtest Bypass`, 2D spatial phone navigation, live GTA VI Criminal Profile alignment (clamped safely at Psycho, never triggering Irredeemable) with alignment-reactive speech bubbles, Gang Color theming across Phone/Vehicles/Crew, and 4-mode Diversion Combat Sandbox.

## v1.0.0-beta.30 (`dev-v1.0` Milestone 30 — Gamified In-Game SYNDICATE OS Playtest Missions QA Runner)

- **Embedded 95-Mission QA Pyramid (`src/playtest_missions.rs`)**:
  - Embedded and parsed all **95 guided playtest missions** (`T1-01`..`T5-04` + Bonus `X-01`..`X-07`) from `crime_syndicate_playtest_missions.txt` in `no_std` with full ID, title, tier (`1..5` + Bonus), difficulty, QA points, `SETUP`, `STEPS`, `NOTE`, and per-question `CHECK` lists.
- **SYNDICATE OS `Playtest Missions` App (`src/phone.rs`, `src/phone_ui.html`)**:
  - Accessible in 1 tap right from the SYNDICATE OS Home Screen (showing earned **QA Points**, completion count `done/95`, and active mission badge).
  - **`Random Next Mission`**: Picks a random unfinished mission from the **lowest incomplete tier** (`Tier 1 -> Tier 5 -> Bonus`), honoring the bottom-up testing pyramid.
  - **`Browse by Tier`**: Filter across `T1`..`T5` + `Bonus`, displaying `[OPEN]` / `[PASS]` / `[ISSUE]` / `[SKIP]` badges and points.
  - **Active Mission View + 1-Tap `CHECK` Answers**: Displays `SETUP`, `STEPS`, live elapsed timer (`mm:ss`), and 1-tap D-Pad/Enter `PASS` / `ISSUE` / `SKIP` toggles for every check question (zero typing required!).
  - **`Finish & Export Report`**: Persists completed missions & QA Points to `mods\viper-crime-syndicate\crime_syndicate_playtest_progress.txt`, appends a structured `=== PLAYTEST_MISSION_REPORT ===` block (version, duration, coords, wanted level, active op, debug shortcuts used, every `CHECK` answer) directly to `viper_crime_syndicate.log`, AND writes standalone `mods\viper-crime-syndicate\crime_syndicate_qa_<ID>.txt` (zero extra PE imports, zero network).

## v1.0.0-beta.29 (`dev-v1.0` Milestone 29 — Safe VCIA Taxiway & Recorded Parking + Live Senator Escort SUV Arrival)

- **Precision VCIA Landing Rollout, Slow Safe Taxiway & Exact Recorded Parking Spot (`src/flight_path.rs`, `src/skyfall.rs`)**:
  - Tightened VCIA ground waypoint spacing (`14 m` instead of `35 m`) and taxiway capture radius (`11 m` mid-taxi, `3.5 m` at final recorded parking spot `(-1941.67, -1021.19, 5.58)`) so Pilot Vega follows `deidarazika`'s exact recorded VCIA taxiway turns instead of cutting corners!
  - Added realistic ground taxi speed controller (`flight_path::compute_ground_taxi_speed`): decelerates cleanly after touchdown down to **5.0–7.0 m/s** on straight taxiways, **2.8–4.5 m/s** on turns, and smoothly brakes to **0.0 m/s** right on the recorded VCIA parking spot (ZERO high-speed taxiing or hitting buildings/fences!).
- **Live Senator Armstrong NPC & Black Executive Escort SUV Arrival Scene (`src/skyfall.rs`)**:
  - Once parked at the exact recorded VCIA spot, the Nimbus holds parked with handbrake engaged while tower clears Senator Armstrong's escort.
  - Spawns a **real black executive SUV** (`Baller ST-D` / `Rebla GTS` / `Granger` / `Baller`) ~90 m away on the VCIA apron with a real **chauffeur driver** AND a **real live suited Senator Armstrong NPC** in the rear backseat (blipped yellow on radar).
  - The escort SUV drives smoothly at ~9.5 m/s up to a clean full stop ~11 m beside the Nimbus's left boarding door (zero collision with the jet!), Senator Armstrong physically steps out of the SUV, delivers his VIP dialogue, walks up to the Nimbus cabin door, and boards a free rear passenger cabin seat beside Jason before Vega seals the doors and departs!

## v1.0.0-beta.28 (`dev-v1.0` Milestone 28 — Skyfall Part 2 Midair Stall/Reverse Root-Cause Fix & Nimbus Rear Cabin Seat Fix)

- **Skyfall Part 2 Midair Stop & Reverse After Takeoff — Root-Cause Fix (`src/flight_path.rs`, `src/skyfall.rs`, `src/natives.rs`)**:
  - **Root cause**: Three interacting bugs immediately after smooth liftoff: (1) `TASK_PLANE_MISSION` passed `.i32(120).i32(40)` instead of `.f32(120.0).f32(40.0)` for `maxAltitude`/`minAltitude` (read as `0.0f` by RAGE, forcing an immediate stall/dive to sea level!) while our velocity controller cut off at the `jp.z < 28.0 m` handoff cliff 2 seconds after liftoff; (2) when the jet lifted off past `leg1_wps[0]`, `wp_idx` stayed locked on a passed waypoint **behind** the plane so `dir = wp.pos - jp` literally commanded reverse velocity in midair!
  - **Fix**: Preserved `beta.26`'s smooth straight-runway takeoff roll, eliminated the `jp.z < 28.0 m` handoff cliff and conflicting `TASK_PLANE_MISSION` overrides, and added a mathematically non-reversing forward-only flight controller (`flight_path::advance_forward_waypoint` + `flight_path::compute_forward_cruise_velocity`) across **all 3 legs** (Wild Hog -> VCIA, VCIA -> Climb, Wide Circle -> Wild Hog Overflight) that automatically skips passed behind-the-plane waypoints, caps commanded turn lead to `+/- 31 deg`, and enforces a hard `>= 52 m/s` forward airspeed floor so the jet can NEVER stall, stop, or reverse in midair.
- **Skyfall Private Jet (`Nimbus`) Rear Passenger Cabin Seat — Root-Cause Fix (`src/empire.rs`, `src/skyfall.rs`)**:
  - **Root cause**: `empire::rideable_seats()` had a car-only heuristic (`wheel_count >= 4 && door_count < 6 => clamp to 1 seat`) which clamped the 7-passenger Nimbus (4+ landing gear wheels, 1 cabin door) down to **`1` seat**, forcing `boss_cabin_seat(1)` to return `Seat::Passenger(0)` (co-pilot cockpit!) instead of `Seat::Passenger(1)` (luxury rear passenger cabin)!
  - **Fix**: Exempted planes & helicopters (`v.is_plane() || v.is_heli()`) from the car-door seat clamp, explicitly prioritized rear cabin seats `1..pass_seats` (never co-pilot `0`) in both `board_as_passenger` and Skip-to-VCIA, and logged exact `pass_seats`/`chosen_seat` diagnostics.

## v1.0.0-beta.27 (`dev-v1.0` Milestone 27 — Universal Upstream Called-Car Spawning, Zero Ground Clipping, Backseat Boarding & Real Native Door-Opening Animation)

- **Universal Upstream Road-Node Spawner (`src/empire.rs`, `src/heist.rs`, `src/skyfall.rs`)**:
  - Unified ALL called cars (Empire Chauffeur, Manager SUV, Prison Break SUV, Skyfall SUV) onto `empire::find_upstream_road_spawn` + `is_upstream_towards_player` requiring **`dot(lane_dir, normalize(player_pos - node_pos)) > 0.5`** — called vehicles ALWAYS spawn upstream driving FORWARD toward Jason (never ahead pointing away requiring a reverse/U-turn, and never in water!).
- **Zero Ground Clipping (`src/empire.rs`, `src/heist.rs`, `src/skyfall.rs`)**:
  - Computed `z = max(ground_z(node.z + 20.0), node.z) + 0.6` and immediately invoked `natives::on_ground_properly(g, &veh)` on every spawned SUV/called car so vehicles sit squarely on asphalt!
- **Backseat Boarding on 4-Door SUVs (`src/empire.rs`, `src/heist.rs`)**:
  - Updated `pick_boss_passenger_seat` to prefer **rear-right curbside `Seat::Passenger(2)`** then **rear-left `Seat::Passenger(1)`** (only falling back to front-right `0` on 2-door coupes!), and moved Prison Break strike soldiers to `Seat::Passenger(0)` (shotgun) & `Seat::Passenger(1)` (rear-left) so **`Seat::Passenger(2)` (backseat!)** is ALWAYS wide open for Jason!
- **Real Native Door-Opening Animation — Stopped Premature Teleporting (`src/empire.rs`, `src/skyfall.rs`, `src/natives.rs`)**:
  - **Root cause**: `hold_vehicle_full_stop` re-engaged `FREEZE_ENTITY_POSITION(veh, true)` every tick WHILE Jason was walking to the door, aborting `TASK_ENTER_VEHICLE`, and the `350 ms` fallback immediately teleported him inside!
  - **Fix**: Never re-freeze a vehicle while `st.pending_board` targets it; explicitly unlock `SET_VEHICLE_DOORS_LOCKED(1)` + `SET_VEHICLE_DOORS_LOCKED_FOR_PLAYER(false)`; pause driver cleanly in-seat; and raised `should_fallback_pending_board` to `5.5 s` (inactive) / `7.0 s` (cap) so GTA VI's real walk-to-door + grab-handle + open-door + climb-in animation plays out naturally!

- **Instant 1-Tap `Skip Trip` Banner on Phone Home & Safe Wild Hog Runway Offset (`src/phone_ui.html`, `src/phone.rs`, `src/empire.rs`, `src/heist.rs`)**:
  - Added a prominent 1-tap **`Skip Trip -> Arrive Immediately`** + `Pull Over` banner right at the top of the phone Home Screen whenever Jason rides in ANY called SUV (Prison Break SUV, Skyfall SUV, or Empire Chauffeur)!
  - Moved BOTH the Prison Break SUV driving destination and skip-trip arrival point to **`WILD_HOG_HELIPAD_SUV_DROP` (`(-7306.0, 3239.0, 6.3)`, ~20.3 m clear on the Wild Hog runway)** so it NEVER touches or collides with the extraction helicopter (and Skyfall SUV skips cleanly to `WILD_HOG_SUV_APRON`, ~26 m off the runway centerline beside the Nimbus jet!).

## v1.0.0-beta.26 (`dev-v1.0` Milestone 26 — Clean Sequential Heists Tab, Prison Break & Debt Ceiling Playtest Bypass & Non-Conflicting Native Plane AI)

- **Fixed Scrambled Heists Tab & Duplicate `Op 1:` Labels (`src/phone_ui.html`, `src/phone.rs`)**:
  - **Root cause**: Both Reserve Bank Heist and The Yacht Job were labeled `Op 1:`, there was no `Op 2:`, and `renderHeists()` concatenated cards in scrambled order (`Prison -> Op 5 -> Op 4 -> Op 1 -> Op 1 -> Op 3`), while hiding Prison Break completely unless an Elite happened to be captured!
  - **Fix**: Reordered strictly sequentially: **Emergency Op: Prison Break** -> **Op 1: Reserve Bank Heist** -> **Op 2: The Yacht Job** -> **Op 3: Military Jet Heist** -> **Op 4: Operation Skyfall** -> **Op 5: Operation Debt Ceiling** (ZERO duplicate `Op 1:` labels!).
- **Added 1-Tap `Playtest Bypass: Unlock & Launch Any Heist` Toggle (`src/phone_ui.html`, `src/phone.rs`, `src/heist.rs`, `src/debt_ceiling.rs`)**:
  - Placed right at the top of the **Heists** tab: turning it **ON** unlocks ALL 5 Ops + **Prison Break** (auto-staging a captive Elite so you can launch immediately!) and **Op 5: Operation Debt Ceiling** (bypassing Skyfall Part 2 completion & preps so you can test Debt Ceiling immediately!).
- **Eliminated Native `TASK_PLANE_MISSION` vs `set_velocity` Conflict (`src/skyfall.rs`)**:
  - Tracked `sc.native_plane_ai_ok`: when GTA VI accepts `natives::plane_mission_goto` along `deidarazika`'s invisible waypoints, we **stop overwriting `jet.set_velocity(...)` every frame** so GTA VI's real plane pilot AI flies, banks, climbs, and descends naturally (falling back to physics guidance only if `plane_mission_goto` is unavailable or as an emergency low-altitude ocean guard!).

## v1.0.0-beta.25 (`dev-v1.0` Milestone 25 — Skyfall Blip Root-Cause Fix, Notification Queue Overhaul, Closed-Loop Waypoint Plane AI, VCIA Wanted Lift, Road-Only SUV & Seated Aggressive Chopper Gunners)

- **Root-Cause Fix: Skyfall Part 1 Red Blips & Parked Jets Crashing Into Hangars (`src/skyfall.rs`)**:
  - **Root cause (Blips)**: Layering `BlipType::ENEMY` (`BLIP_STYLE_ENEMY`) on top of `BlipType::OBJECTIVE` + `BlipType::RED` conflicted with/hid the red blip icon in GTA VI `1.0.2.1` (working colored blips in `collectibles-highlighter` & `heist.rs` ONLY layer `BlipType::RED`!).
  - **Root cause (Wandering jets)**: Seating `ARMY` pilots inside parked Mile Zero jets without `FREEZE_ENTITY_POSITION` let RAGE's pilot AI wake up on 4-star wanted and taxi parked jets straight into hangars.
  - **Fix**: Removed conflicting `BlipType::ENEMY` layer (using verified `BlipType::OBJECTIVE` + `BlipType::RED`), froze parked target jets in place (`FREEZE_ENTITY_POSITION(true)`) so they stay cleanly parked while remaining 100% missile-lockable & destructible, and unfroze cleanly on destruction/cleanup!
- **Notification System Overhaul — Eliminated 10-Minute Skyfall Feed Spam (`src/lib.rs`, `src/skyfall.rs`, `src/natives.rs`)**:
  - **Root cause**: `tick_airbase_strike_scene` called `g.help_text(&hud, 3_400)` every `3.0 s` (`g.help_text` queues into GTA VI's feed!), piling up 60+ queued notifications that kept draining every 3–4 s for 10+ minutes even after dying!
  - **Fix**: Deleted the 3-second `g.help_text` loop (only instant subtitles on actual kills!), added a centralized `should_allow_feed_notify` deduplication (25 s per-message cooldown + 1.2 s spacing) across `cs_notify`/`cs_notify_ambient`/`cs_notify_or_defer`, and added `flush_op_notifications` (`deferred_notifies.clear()` + `THEFEED_FLUSH_QUEUE`) on op death/abort!
- **Closed-Loop Invisible-Waypoint Plane AI, Natural Straight Takeoff & VCIA Wanted Lift (`src/flight_path.rs`, `src/skyfall.rs`, `src/natives.rs`)**:
  - **Root cause (Crash into water & takeoff stops)**: Unbalanced single-wingtip `apply_force_to_vehicle` created net vertical roll-spin into the ocean while open-loop `playback_t_ms` drifted away from the jet!
  - **Fix**: Extracted sequential invisible 3D waypoints (`extract_flight_waypoints`) from `deidarazika`'s exact recorded `skyfall_flight_path.txt` (closed-loop `wp_idx` progression!), added native `TASK_PLANE_MISSION` + `TASK_PLANE_LAND`, clean monotonic straight-runway takeoff (`roll_speed += 8.5 * dt_s`), hard airborne altitude floor (`>= 35 m`), and removed unbalanced wingtip force!
  - **VCIA Wanted Lift**: Added every-frame `SET_POLICE_IGNORE_PLAYER(true)` + `SET_MAX_WANTED_LEVEL(0)` + `clear_wanted_level()` within `1,200 m` of VCIA during approach, boarding & departure (restored cleanly once clear or on cleanup!).
- **Skyfall Part 2 Safe Road-Only Pickup SUV (`src/skyfall.rs`)**:
  - Added `find_safe_road_spawn_toward_player` (8 compass probes × 2 radii, rejects water `z <= water_z + 0.8`, prefers lanes pointing toward Jason so it never spawns in water or drives against traffic!).
- **Faster Called-Vehicle Boarding (`src/empire.rs`)**:
  - Releases `FREEZE_ENTITY_POSITION`, pauses driver's drive task in-seat, sets `instant_passenger = true` for Skyfall SUV & Jet, and tightens `should_fallback_pending_board` cap to `2.2 s` (`350 ms` if enter anim doesn't start!).
- **Chopper Gunners Seated-Before-Launch & Aggressive Firing (`src/diversion_trainer.rs`, `src/natives.rs`)**:
  - Fixed gunners spawning outside the moving chopper by verifying BOTH gunners and enemy pilots are seated BEFORE launching `pv`, equipping real GTA VI catalog driveby rifles/SMGs, setting `BF_UseVehicleAttack (52)` + `BF_UseVehicleAttackIfVehicleHasMountedGuns (53)` + `SET_PED_SEEING_RANGE(350.0)`, and firing bursts every `350 ms` out to `350 m`!

## v1.0.0-beta.24 (`dev-v1.0` Milestone 24 — Skyfall Part 1 Long-Range Blips & Homing Lock-On, Zero-Stall Vehicle Boarding, Safe SUV Driving + Guaranteed Wild Hog Jet & Diversion Sandbox Combat/Spawn Fixes)

- **Skyfall Part 1 Long-Range Blips & Homing Missile Lock-On (`src/skyfall.rs`, `src/natives.rs`)**:
  - **Root cause**: `SKYFALL_TARGET_BLIP_KIND` used short-range `BlipType::LOCATION` (invisible from Wild Hog Airstrip!) and empty ambient parked Lazers cannot be locked onto by homing missiles in RAGE.
  - **Fix**: Switched to long-range `BlipType::OBJECTIVE` (+ `ENEMY`/`RED`) so all 24 Mile Zero targets appear immediately across Leonida as soon as you board your jet, enabled `SET_VEHICLE_ALLOW_HOMING_MISSLE_LOCKON` + `SET_ENTITY_AS_MISSION_ENTITY`, and seated stationary hostile `ARMY` pilots inside parked Mile Zero target jets (cleaned up on op end) so Lazer homing missiles acquire a crisp red lock-on box on every target!
- **Zero-Stall Called Vehicle Boarding (`src/empire.rs`)**:
  - **Root cause**: `board_as_passenger` left `FREEZE_ENTITY_POSITION` active from `hold_vehicle_full_stop` and waited a full `7.5 s` before falling back when `TASK_ENTER_VEHICLE` didn't start!
  - **Fix**: Releases `FREEZE_ENTITY_POSITION` BEFORE calling `enter_vehicle` so native door-opening animations aren't blocked, AND added a `350 ms` `TaskKind::ENTER_VEHICLE` active watchdog (`should_fallback_pending_board`): if GTA's native door-open anim doesn't start within `350 ms`, Jason seats immediately with ZERO multi-second stall (while active door-open anims play out cleanly up to `4.0 s`)!
- **Skyfall Part 2 Safe SUV Driving & Guaranteed Wild Hog Private Jet (`src/natives.rs`, `src/skyfall.rs`)**:
  - **Root cause**: `ROAD_DRIVING_PICKUP` set `0x200` (AllowGoingWrongWay) + `0x40000` (ShortestPath), causing the SUV to drive against oncoming traffic and ram trucks; and `sc.jet` wasn't pre-streamed or respawned if the handle streamed out during the SUV drive.
  - **Fix**: Switched `ROAD_DRIVING_PICKUP` to GTA V's standard safe lane-obeying `ROAD_DRIVING_SAFE = 786_603`, added gentle `12 m/s` approach + `36 m` apron full-stop at Wild Hog, pre-streamed the Nimbus within `900 m`, cleared stray vehicles within `25 m`, and respawned/protected the jet with `SET_ENTITY_AS_MISSION_ENTITY` so it is ALWAYS waiting on the Wild Hog tarmac!
- **Diversion Combat Sandbox Active Enemy AI, Aggressive Gunners & Verified Road/Ocean Spawns (`src/diversion_trainer.rs`, `src/natives.rs`)**:
  - **Enemy AI**: Removed `keep_calm` (`SET_BLOCKING_OF_NON_TEMPORARY_EVENTS(true)`) from enemy police pilots/drivers; configured `stop_calm` + `configure_vehicle_gunner` (`CanUseVehicles`, `CanDoDrivebys`, `AlwaysFight`, `CanLeaveVehicle=false`, far range) + active pursuit (`fight` + `heli_fly_intercept` / `drive_on_roads_flags` / `boat_to` refreshed every `3 s`) so enemies immediately bank, chase, and engage!
  - **Player Gunners**: Configured `stop_calm` + `configure_vehicle_gunner(..., 85)` and tightened aggressive firing cadence to `450 ms` out to `320 m`!
  - **Car Spawn**: Re-queries `road_node_near` AFTER player streams at `base_pos` + `on_ground_properly` (eliminating midair `+15 m` spawns!).
  - **Boat Spawn**: Moved from city street `(-1050, -2100)` to verified deep open ocean off Ocean Beach `(2100.0, -900.0, 0.5)` with `g.water_height` Z!

## v1.0.0-beta.23 (`dev-v1.0` Milestone 23 — Skyfall Pickup SUV Boarding Fix, Real GTA VI 1.0.2.1 Landing Gear Retract, Co-Pilot Cockpit Lockout, Straight Runway Roll & Anti-Inversion Upright Flight)

- **Fixed Jason Not Getting Inside Skyfall Part 2 Pickup SUV (`src/empire.rs`)**:
  - **Root cause**: `sc.pickup_driver` had `NO_JACK` (`protect_driver_from_jack`) enabled, but `sc.pickup_suv` was missing from `poll_passenger_enter` in `src/empire.rs`, so pressing `△` / `F` bounced off `NO_JACK`!
  - **Fix**: Registered `sc.pickup_suv` directly in `poll_passenger_enter` (just like Prison Break's SUV!) so pressing `△` / `F` cleanly boards Jason into the rear seat!
- **Real GTA VI `1.0.2.1` Landing Gear Retract & Deploy (`src/natives.rs`)**:
  - **Root cause**: GTA V native hash `CONTROL_LANDING_GEAR (0xCFC8BE9A5E1FE575)` is a no-op on GTA VI `1.0.2.1`!
  - **Fix**: Wired `natives::set_landing_gear_retracted` using the exact prologue-verified GTA VI `1.0.2.1` component functions from VIper Multiplayer (`GetVehicleLandingGearComponent` `0x0057_5280` + `LandingGear_GetState` `0x0184_1490` + `LandingGear_SetState` `0x0184_1340` passing `3` to retract and `2` to deploy!), so Pilot Vega visibly retracts gear on climb-out and deploys gear on VCIA approach!
- **Fixed First-Person Cockpit Regression & Physically Locked Cockpit Seat (`src/skyfall.rs`, `src/lib.rs`)**:
  - **Root cause**: Clearing `PROP_USE_OUTSIDE_VEH_CAM (0x57A93D1E)` in `beta.22` made GTA VI's plane passenger FP camera jump into the cockpit, AND `Seat::Passenger(0)` (co-pilot cockpit) was left unoccupied.
  - **Fix**: Seated a **Syndicate Co-Pilot in `Seat::Passenger(0)`** so Jason can NEVER sit in the cockpit (always seated in Rear Passenger Cabin `Seat::Passenger(1)`!), and restored `PROP_USE_OUTSIDE_VEH_CAM` on the Skyfall jet so FP stays inside the passenger cabin!
- **Fixed Jet Inversion/Crash Regression & Straight-Runway Takeoff Jitter (`src/flight_path.rs`)**:
  - **Root cause**: `beta.22`'s exponential velocity low-pass filter introduced phase lag against un-damped `APPLY_FORCE_TO_ENTITY` wingtip torque, causing roll overshoot that flipped the Nimbus upside down, while lateral nose force on straight runway rolls fought wheel friction!
  - **Fix**: Restored zero-lag responsive airborne tracking (`kp = 1.15`), added a hard **upright envelope & anti-inversion guard** (`|target_roll| <= 0.45 rad`, `|target_pitch| <= 0.30 rad`, and strong counter-rolling righting torque whenever `|cur_roll| > 0.65`!), and eliminated lateral nose twitch on straight runway takeoff rolls (`yaw_err < 0.04 rad -> 0` torque + `SET_VEHICLE_HANDBRAKE(false)` + `SET_VEHICLE_FORWARD_SPEED`)!

## v1.0.0-beta.22 (`dev-v1.0` Milestone 22 — Skyfall Part 2 Pickup SUV, Cabin First-Person Free-Look Unlock & Fluid Takeoff/Landing Rollout)

- **Added Real Skyfall Part 2 Pickup SUV to Wild Hog Airstrip (`src/skyfall.rs`)**:
  - **Root cause**: Launching Operation Skyfall Part 2 away from Wild Hog Airstrip previously jumped straight to `BoardAndFlyToVcia` without dispatching a Syndicate SUV to pick up Jason.
  - **Fix**: Launching Part 2 more than `220 m` from Wild Hog on solid ground now immediately dispatches your Gang-Color **Syndicate Pickup SUV** + Chauffeur on the nearest open road node (`Syndicate SUV (To Wild Hog)` green blip), pulls up to a rock-solid full stop (`hold_vehicle_full_stop`), drives Jason smoothly to Wild Hog Airstrip apron right beside the Private Jet (never blocking the runway!), and cleans up cleanly if you choose to drive yourself.
- **Unlocked First-Person Camera Free-Look Inside Aircraft Passenger Cabins (`src/helicam.rs`, `src/lib.rs`, `src/natives.rs`)**:
  - **Root cause**: `helicam::set_outside_cam(&me, true)` held GTA VI's seat-shuffle property (`PROP_USE_OUTSIDE_VEH_CAM = 0x57A93D1E`) active even when toggling into First-Person camera, causing RAGE's seat-shuffle state to lock first-person head look (`INPUT_LOOK_LR`/`INPUT_LOOK_UD`) inside the Nimbus/Luxor cabin!
  - **Fix**: Added `natives::follow_vehicle_cam_view_mode` (`GET_FOLLOW_VEHICLE_CAM_VIEW_MODE = 0xA4FF579AC0E3AAAE`) + `helicam::is_first_person_view` & `should_enable_outside_cam_for_view`, synced every frame during Skyfall: toggling into First-Person immediately clears `0x57A93D1E` so you can freely look around inside the cabin, and toggling back to 3rd-person restores outside orbit seamlessly!
- **Eliminated Takeoff Stutter & Abrupt "On-Rails" Landing Rollout (`src/flight_path.rs`, `src/skyfall.rs`, `src/natives.rs`)**:
  - **Root cause**: (1) `apply_spline_pose` clamped `max_spd` from `115 m/s -> 58 m/s` the exact frame `pose.on_ground` flipped `true` during `65.8 m/s` touchdown and `63.3 m/s` takeoff rotation (creating an instant `-8 m/s` wall slam!), (2) `err.z * 1.45` jammed the landing gear suspension into the tarmac during takeoff roll while idle parking brakes weren't released, and (3) arrival at VCIA called `set_position`/`set_heading` teleport snaps.
  - **Fix**: Replaced with `compute_smooth_flight_velocity` (continuous `115 m/s` ceiling, soft bounded position feedback `kp = 0.55/0.72`, exponential velocity low-pass filter, handbrake release `SET_VEHICLE_HANDBRAKE(false)`, natural wheel-suspension Z preservation while rolling on wheels, and zero VCIA arrival teleport snap!).

## v1.0.0-beta.21 (`dev-v1.0` Milestone 21 — Diversion Sandbox Pilot-Seated-Before-Launch Fix Across All 4 Modes, Jet Mixed Heli+Jet 4★ & Zero AI Overrides)

- **Root-Cause Fix: Target Pilots Spawning Outside Vehicles & Falling to Their Death (ALL 4 Diversion Sandbox Modes — `src/diversion_trainer.rs`, `src/natives.rs`)**:
  - **Root cause**: `beta.18` set `DOOR_LOCK_KEEP_INSIDE = 4` AND launched the target vehicle away at 25–68 m/s **BEFORE** seating the police pilot (with zero seat-confirmation retry), causing RAGE to reject `put_in_vehicle` on frame 0 and leave the pilot falling in mid-air while the empty vehicle stalled!
  - **Fix**: Added `SandboxPhase::ConfirmingTargetPilots`: every target vehicle now spawns with **doors UNLOCKED (`1`)** and **zero launch drift**, retries `put_in_vehicle(&tv, Seat::Driver)` until `pilot.vehicle() == Some(tv)` is **confirmed**, and ONLY AFTER the pilot is confirmed inside applies matching heading + initial forward speed **ONCE** (`SET_VEHICLE_FORWARD_SPEED` + `set_velocity`, `CONTROL_LANDING_GEAR` retract on jets, `SET_HELI_BLADES_FULL_SPEED` on choppers) and locks doors (`DOOR_LOCK_KEEP_INSIDE = 4`)!
- **Zero AI Overrides on Targets — Native Wanted Level Drives Police Engagement (`src/diversion_trainer.rs`)**:
  - Removed all continuous/periodic AI task overrides (`heli_fly_intercept`, `drive_on_roads_flags`, `boat_to`) on spawned police targets — they simply spawn with matching heading & initial speed and let GTA VI's native wanted-level police AI naturally pursue & engage!
- **Jet Diversion Mixed Police Helicopters + Jets & 4★ Wanted Level (`src/diversion_trainer.rs`)**:
  - **Jet Diversion** now spawns **2x real Police Helicopters (`Polmav`) + 2x hostile Jets (`Lazer`)** with a **4-star wanted level** (`sandbox_wanted_level(Jet) == 4`, cleared cleanly on **Clean Up Sandbox**!) and tracks combat telemetry against **both helicopters and jets** (up to 600 m scan radius)!
  - **Chopper Diversion** spawns real Police Helicopters (`Polmav`) ONLY (`3★`); **Car** and **Boat** spawn real Police Cruisers & Patrol Boats (`3★`).

## v1.0.0-beta.20 (`dev-v1.0` Milestone 20 — Bigger Skyfall Jet Cabin Crew & Wild Hog Airstrip Overflight Parachute Gate)

- **Bigger Syndicate Crew Inside the Skyfall Private Jet (`src/skyfall.rs`)**:
  - Replaced the hardcoded 1–2 crew cap with dynamic `skyfall_cabin_crew_seats(pass_seats)`: fills ALL remaining rear passenger cabin seats (`Seat::Passenger(2)..(last - 1)` — e.g. **5 armed Syndicate crew** on an 8-passenger Nimbus/Luxor, up to **7 crew** on a 10-seat jet) while ALWAYS preserving Pilot Vega (`Seat::Driver`), Jason's rear cabin seat (`Seat::Passenger(1)`), and Senator Armstrong's rear cabin seat (`Seat::Passenger(last)`).
- **Fixed Early Skyfall Part 2 Parachute Jump — Now Waits Until Right Over Wild Hog Airstrip (`src/skyfall.rs`)**:
  - **Root cause**: `MidairPitch` previously transitioned to `StickyBombAndBailout` just `12 s` after entering `KF#5 wide_circle_path`, pushing everyone out near the start of the 162-second wide circle instead of over Wild Hog Airstrip.
  - **Fix**: Added latched `wide_circle_progress` tracking along `wide_circle_range()` + `is_ready_for_wild_hog_bailout(...)` gating so the sticky bomb and parachute jump **NEVER** trigger early mid-circle — they wait until the jet completes the full wide return circle and sweeps directly over **Wild Hog Airstrip** (`progress >= 0.92` & `<= 450 m` from Wild Hog, or `>= 0.97` final overflight).
  - Updated `DEFAULT_DROP_ZONE` to **Wild Hog Airstrip** (`empire::AIRSTRIP`) and added gentle canopy drift guidance for all bailing crew members alongside Senator Armstrong so Jason, your entire cabin crew, and Senator Armstrong all land cleanly on Wild Hog Airstrip for the final cutscene!

## v1.0.0-beta.19 (`dev-v1.0` Milestone 19 — Zero-Stutter Physics Flight, Landing Gear, Rear Cabin Animated Boarding & Phone OS Circle/Text-Size Fixes)

- **Eliminated Stuttery / Laggy Flight Across Skyfall Jet, Soldier Sortie & Prison Break Chopper (`src/flight_path.rs`, `src/skyfall.rs`, `src/heist.rs`)**:
  - **Root cause**: Calling `set_heading(...)` and `set_position(...)` on moving aircraft every frame wiped RAGE's 60–240 Hz entity interpolation buffer and snapped pitch/roll to 0.
  - **Fix**: Replaced all per-frame `set_heading`/`set_position` calls with `flight_path::drive_aircraft_smooth_physics` (`set_velocity` + nose/wingtip `apply_force(Force::Force, ...)` torque steering) — **ZERO `set_heading` and ZERO `set_position` while moving/flying**, giving buttery-smooth banked flight!
- **Landing Gear Retract & Deploy (`src/natives.rs`, `src/flight_path.rs`, `src/skyfall.rs`)**:
  - Added `natives::control_landing_gear` (`CONTROL_LANDING_GEAR = 0xCFC8BE9A5E1FE575`): retracts gear cleanly once `AGL > 14 m` after Wild Hog takeoff & VCIA departure, and deploys gear on VCIA final approach & ground taxiing!
- **Skyfall Jet Rear Passenger Cabin Animated Boarding (`src/skyfall.rs`, `src/empire.rs`)**:
  - Reserved **`Seat::Passenger(1)` (Rear Passenger Cabin)** for Jason (moving crew to seats `2` & `3`, NEVER co-pilot cockpit `Seat::Passenger(0)`!) and switched Skyfall Private Jet boarding from instant warp to real animated `TASK_ENTER_VEHICLE` (`instant = false`) so Jason opens the airstair door and walks into the passenger cabin!
- **Phone OS Circle (`○`) Back-to-Home Regression Fix (`src/phone.rs`, `src/phone_ui.html`)**:
  - `phone_ui.html` now reports navigation depth (`ui_nav_depth`) to Rust; while inside any tab/subscreen, `SyndicatePhone::on_tick` suppresses `INPUT_CELLPHONE_CANCEL` / `INPUT_FRONTEND_CANCEL` and sends `{"type":"nav","dir":"back"}` so pressing Circle (`○` / `B` / `Backspace`) cleanly returns to the SYNDICATE OS Home Screen, and pressing Circle on the Home Screen closes the phone!
- **Phone OS Text Size Fix (`src/phone_ui.html`)**:
  - Added high-specificity `.fs-lg` & `.fs-xl` rules at the end of `<style>` covering `.btn.sm`, `.btn-sub`, `.sec-title`, `.home-tile`, `.card`, and `.chat-msg` (previously overridden by later `.btn.sm` fixed `px` rules!).

## v1.0.0-beta.18 (`dev-v1.0` Milestone 18 — Diversion Sandbox Police Pilots, 3★ Natural Engagement & Firing Side-Door Gunners)

- **Fixed Enemy Helicopter Pilots Bailing Out Mid-Air (`src/diversion_trainer.rs`)**:
  - **Root cause**: Enemy pilots were spawned with no active flight task, unlocked doors, and continuous per-frame velocity overrides that made RAGE AI panic and eject mid-air.
  - **Fix**: Spawn real Police Helicopters (`Polmav` prioritized) / Cruisers / Boats with Police Officer pilots, set matching heading & forward speed **ONLY ONCE at spawn** (zero continuous velocity overrides!), lock doors inside (`DOOR_LOCK_KEEP_INSIDE = 4`) + `natives::keep_calm` so pilots cannot bail mid-air, assign real RAGE pursuit tasks (`heli_fly_intercept` / `drive_on_roads_flags` / `boat_to`), and grant a **3-star wanted level** on sandbox start (automatically cleared back to `0` on **Clean Up Sandbox**!) so native police naturally pursue and engage!
- **Fixed Silent Side-Door Gunners (`src/diversion_trainer.rs`)**:
  - **Root cause**: Re-issuing `gp.fight()` every 2 s thrashed/restarted the gunner aim animation before shots left the barrel, and side-door gunners lacked `shoot_at_coord(..., FIRING_PATTERN_FULL_AUTO)` + `natives::shoot_projectile` bursts and actual-group `COP`/`ARMY` `Hate` mapping.
  - **Fix**: Armed gunners via `empire::make_friendly` + `natives::fighter` + actual ped group `Hate` vs `COP`/`ARMY`, locked targets with `should_retarget_gunners` (no thrashing!), and wired `shoot_at_coord(..., 0xC6EE_6B4C, true)` + visible Carbine Rifle tracer bursts (`natives::shoot_projectile`) from both left & right side doors at both spawned and native 3-star police targets!

## v1.0.0-beta.17 (`dev-v1.0` Milestone 17 — Baked 24 Mile Zero Lazers, Baked Real Skyfall Flight Path & Bulletproof Diversion Combat Sandbox)

- **Baked All 24 Verified Mile Zero Base Lazer Coordinates (`src/skyfall.rs`)**:
  - Baked `deidarazika`'s 24 scanned Mile Zero Lazer `(x, y, z, heading_rad)` spots directly into `MILE_ZERO_APRON_SPOTS` so all 24 real base jets are immediately blipped on Operation Skyfall launch out-of-the-box (still overridable by any newer scan, and working seamlessly with per-jet `destroyed_jet_spots` + `800 m` leave-radius suppression!).
- **Baked Real Recorded Skyfall Part 2 Flight Path (`src/baked_skyfall_path.rs`, `src/skyfall.rs`)**:
  - Adaptively downsampled `deidarazika`'s 3,614-sample (`451.2 s`) real flight recording into 382 Catmull-Rom control points preserving Wild Hog takeoff, VCIA landing approach, touchdown & full taxi to VIP parking (`-1941.7, -1021.2, 5.6`), VCIA departure roll, climb to `821.8 m`, and wide holding circle over Wild Hog (`KF#5` anchored cleanly), set as the built-in default Skyfall Part 2 autopilot path (still overridden if `skyfall_flight_path.txt` exists on disk!).
- **Root-Cause Fix: Diversion Combat Sandbox Spawning & Seating (`src/diversion_trainer.rs`)**:
  - **Root cause**: `beta.15`/`beta.16` called `spawn_vehicle` on the exact same frame as `request_model` (before models streamed in, and remotely across the map before moving the player!) and started recording immediately without confirming the player was seated in `Seat::Driver`.
  - **Fix**: Rebuilt Diversion Combat Sandbox with a 3-stage streaming state machine (`LoadingModels` -> `SpawningAndSeating` -> `Active`): moves player into streaming range, waits for vehicle/ped models to load (with fallback cascade), spawns the player's vehicle hot & confirms `me.vehicle() == Some(player_veh)` in `Seat::Driver`, seats 2–3 aggressive armed Syndicate side-gunners (`Relationship::Hate` vs `COP`, continuously re-tasked to `fight` targets!), spawns 2–3 moving police targets on the exact same heading, and ONLY arms telemetry recording once confirmed seated (never silently recording on foot!).

## v1.0.0-beta.16 (`dev-v1.0` Milestone 16 — Instant Zero-Queue HUD Banners for Flight Recorder & Diversion Combat Sandbox)

- **Eliminated Per-Second Notification Spam (`src/flight_path.rs`, `src/skyfall.rs`, `src/diversion_trainer.rs`)**:
  - Removed ALL periodic `g.help_text(...)` and `cs_notify(...)` calls during active Flight Telemetry Recording (all 3 profiles: `Skyfall Jet`, `Prison Break Chopper`, `Skyfall Soldier Sortie`) AND Diversion Combat Sandbox recording (all 4 scenarios: `Chopper`, `Car`, `Boat`, `Jet`).
- **100% Instant, Zero-Queue In-Place HUD Banner (`remove_subtitle` + `subtitle`)**:
  - Live recording status renders in-place via `g.remove_subtitle(old)` + `g.subtitle(...)` and ONLY updates on actual state transitions (never every second!), eliminating GTA VI's queued feed notification backlog completely.
  - Pressing **`PageUp` (Mark)**, **`PageDown` (Undo)**, or **`Insert` (Start / Stop & Save)** tears down the prior banner and flashes snappy confirmation on the **EXACT same frame** (even if pressed 5 times in 2 seconds!) before settling cleanly back to the steady status line.

## v1.0.0-beta.15 (`dev-v1.0` Milestone 15 — Diversion Combat Sandbox & Live Combat AI Telemetry Trainer)

- **4 Instant Diversion Combat Sandbox Scenarios (`src/diversion_trainer.rs`, `src/phone.rs`, `src/phone_ui.html`)**:
  - Added an always-visible **Diversion Combat Sandbox** card right under Flight Recorder in SYNDICATE OS **Settings**:
    1. **`Test Chopper Diversion`**: Spawns you mid-air (`+118 m`, `28 m/s`, engines hot) in a 4-seat Syndicate helicopter with **2 armed side-door crew gunners** (`Passenger(1)` & `Passenger(2)`) + **2 moving police target choppers** flying ahead (`120 m` & `165 m` at `25 m/s`).
    2. **`Test Car Diversion`**: Spawns you moving (`22 m/s`) on a wide highway in a Syndicate Armored SUV with **2 armed crew gunners** + **2 moving police cruisers** ahead.
    3. **`Test Boat Diversion`**: Spawns you moving (`18 m/s`) on open Vice Bay water in a Syndicate Patrol Boat with **2 armed crew gunners** + **2 moving police patrol boats** ahead.
    4. **`Test Jet Diversion`**: Spawns you airborne (`+270 m`, `75 m/s`, engines hot) in a Syndicate P-996 LAZER + **2 moving hostile interceptors** ahead (`250 m` & `340 m`).
    5. **`Clean Up Sandbox`**: Instantly deletes all sandbox vehicles/peds/blips cleanly (also auto-cleans on WASTED or switching scenarios).
- **Combat Telemetry Distillation & Live Auto-Load Into Real Diversion AI (`src/diversion_trainer.rs`, `src/diversion.rs`)**:
  - Launching any sandbox auto-arms 10 Hz combat telemetry with a compact live HUD (standoff distance, altitude offset, speed, broadside side, sample count) and routes `Insert` (Stop & Save Profile), `PageUp` (Mark Maneuver), `PageDown` (Undo).
  - Distills recorded runs into per-vehicle parameters (`preferred_standoff_m`, `preferred_alt_offset_m`, `preferred_speed_mps`, `orbit_side_bias`, `orbit_radius_m`, `evade_break_rate`) and merges them into **`diversion_ai_profile.txt`** (recording Boat preserves Chopper/Car/Jet!).
  - Real Chopper, Car, Boat, and Jet Diversion AI in `src/diversion.rs` automatically loads `diversion_ai_profile.txt` on startup & save and applies your tuned combat style live!

## v1.0.0-beta.14 (`dev-v1.0` Milestone 14 — 3-Profile Flight Telemetry Recorder, Prison Break Recorded Chopper Playback & Live Watchable Skyfall Soldier Sortie)

- **Multi-Profile Flight Telemetry & Keyframe Recorder (`src/flight_path.rs`, `src/phone.rs`, `src/phone_ui.html`)**:
  - Generalized the 20 Hz flight recorder into **3 selectable profiles** switchable in 1 click inside SYNDICATE OS **Settings -> Flight Telemetry Recorder** and on the **Heists** tab (same non-conflicting hotkeys: **`Insert`** Start/Stop & Save, **`PageUp`** Mark Next Keyframe, **`PageDown`** Undo Last Keyframe):
    1. **`Skyfall Jet`** (`skyfall_flight_path.txt`, 6 phases)
    2. **`Prison Break Chopper`** (`prison_break_flight_path.txt`, 6 phases: `wild_hog_pad`, `outbound_takeoff`, `prison_lz_approach`, `prison_lz_touchdown`, `escape_liftoff`, `wild_hog_return_landing`)
    3. **`Skyfall Soldier Sortie`** (`skyfall_soldier_path.txt`, 5 phases: `sortie_spawn`, `sortie_takeoff`, `strike_ingress`, `attack_run`, `egress_rtb` — works simultaneously while playtesting Skyfall Part 1!)
- **Prison Break Recorded Chopper Auto-Load & Every-Frame Playback (`src/heist.rs`, `src/lib.rs`)**:
  - Automatically loads `prison_break_flight_path.txt` when present and flies Vega's extraction chopper smoothly every frame (`g.every(0)`) for BOTH the outbound leg (`outbound_takeoff -> prison_lz_touchdown`) and hot escape leg (`escape_liftoff -> wild_hog_return_landing`), while keeping the full default autopilot fallback when unrecorded.
- **Live Watchable & Followable Dispatched Soldier Sortie in Operation Skyfall (`src/skyfall.rs`, `src/lib.rs`)**:
  - Dispatching your Jet Crew on Skyfall Part 1 now spawns your named soldier in a Syndicate **P-996 LAZER** with a friendly blue map blip (`"Skyfall Sortie: <Name>"`), flying `skyfall_soldier_path.txt` (or a smooth default Wild Hog -> Mile Zero -> Attack Orbit -> RTB timeline) every frame so you can take off beside them, escort them to Mile Zero, watch them blow up base jets during `attack_run` (recording `destroyed_jet_spots` cleanly!), and follow them back to Wild Hog — while ALSO completing reliably via simulated timeline if you stay across the map!

## v1.0.0-beta.13 (`dev-v1.0` Milestone 13 — Skyfall Part 2 Flight Telemetry Recorder, Dead-Center Runway Spawn & Zero-Jitter Hybrid Flight AI)

- **In-Game Skyfall Flight Telemetry & 6-Phase Sequential Keyframe Recorder (`src/flight_path.rs`, `src/skyfall.rs`, `src/phone.rs`, `src/phone_ui.html`)**:
  - Added a 20 Hz (`50 ms`, up to 12,000 samples / 10 min) aircraft telemetry recorder controlled via clean non-conflicting hotkeys (**`Insert`** Start/Stop & Save, **`PageUp`** Mark Next Keyframe, **`PageDown`** Undo Last Keyframe — never touching `F7`/`F10`!) AND clickable buttons in SYNDICATE OS **Settings -> Tools -> Skyfall Flight Recorder**.
  - Auto-advances through the exact 6 sequential phases (`initial_position` -> `takeoff_start` -> `landing_sequence` -> `taxiing` -> `takeoff_start_vcia` -> `wide_circle_path`), with instant **Undo** rewind and a compact live HUD showing elapsed time, samples, marked keyframes, and next phase!
  - Exports **`skyfall_flight_path.txt`** into the mod folder and **immediately auto-loads** it on the very next Operation Skyfall Part 2 launch!
- **Fixed Skyfall Part 2 Private Jet Spawn, Takeoff & Jitter (`src/empire.rs`, `src/skyfall.rs`)**:
  - **Dead-Center Wild Hog Runway Spawn**: Moved `AIRSTRIP_PAD_SKYFALL_JET` out of the grass (`(-7102.0, 3435.0, 6.3)`) onto dead-center Wild Hog concrete runway (`(-7190.9, 3438.3, 6.3)`, `>= 34 m` clear of Lazer/Garage Plane/Prison Exfil, ~500 m straight runway ahead) — or uses your exact recorded `initial_position` when `skyfall_flight_path.txt` is present!
  - **Every-Frame (`g.every(0)`) Zero-Jitter Hybrid Flight Autopilot**: Moved `tick_kidnap_jet_fast` from `100 ms` (`10 Hz`) to every single frame (`g.every(0)`) with Catmull-Rom spline + PD velocity + smooth heading tracking (and seamless endless `wide_circle_path` looping!), plus realistic default runway acceleration roll (`0 -> 56 m/s`, rotate at `42 m/s`, zero instant teleport-into-air!).
- **Real Pilot AI Obstacle & Traffic Handling (`src/flight_path.rs`, `src/skyfall.rs`)**:
  - **Proactive Off-Screen ATC Clearance**: Clears unseen runway blockers when still `450–900 m` out.
  - **Live ATC Go-Around AI**: If the active VCIA runway is blocked within `< 350 m` in view, Vega calls out *"Traffic on the active runway — executing go-around!"*, climbs `+80 m` and re-enters approach instead of pop-despawning objects in front of you!
  - **Taxiing Obstacle Yield**: Smoothly brakes to `0` (`"Holding short for ramp traffic..."`) when a vehicle is within `< 22 m` ahead on the ramp until clear.
- **Root-Cause Fix: Phone UI Jumping to Crew Tab After Unlocking Skyfall (`src/phone.rs`, `src/phone_ui.html`)**:
  - `tick_skyfall` set `st.auto_open_inbox = true` while the phone was already open, and `push_state()` never consumed the flag (`on_open()` was the only place clearing it!) — causing every subsequent state push to force `activeTab = "crew"`. Now `push_state()` immediately consumes `auto_open_inbox = false`, and JS only honors `autoInbox` on `firstOpen`!
- **Always-Visible `Scan Base Lazers`, `Export Locations` & `Flight Recorder` (`src/phone_ui.html`)**:
  - Surfaced all three tools ungated right at the top of **SYNDICATE OS -> Heists (Operation Skyfall)** AND **SYNDICATE OS -> Settings** (never hidden behind a collapsed Debug drawer or accordion!).
- **Fixed Called P-996 LAZER Closed-Canopy Entry Lockout (`src/empire.rs`)**:
  - Armed a Lazer-only `1.2 s` fallback on `pending_board(Seat::Driver)`: tries unlocked animated `TASK_ENTER_VEHICLE` first, and if GTA VI's closed Lazer canopy rejects on-foot entry while you're standing beside it (`< 7.5 m`), seats you cleanly into `Seat::Driver` (keeping pure animated boarding for SUVs, choppers, boats, and motorcycles!).

## v1.0.0-beta.12 (`dev-v1.0` Milestone 12 — Operation Skyfall Base Lazer Scanner, Immediate Launch Blips & Per-Jet Leave-Radius Persistence)

- **Manual "Scan Base Lazers" + Coordinate Export & Immediate Launch Blips (`src/skyfall.rs`, `src/phone.rs`, `src/phone_ui.html`)**:
  - Added a **`Scan Base Lazers`** button right next to `Export Coords` (both in SYNDICATE OS Settings -> Debug/Tools and Real Estate -> Locations) so you can fly over Mile Zero Air Station and catalog every spawned Lazer in the vehicle pool (deduplicated within `8 m`, supporting up to 48 spots — all 22+ jets!).
  - Persists all discovered `(x, y, z, heading)` coordinates in `SkyfallState::scanned_base_lazers` and writes a pasteable `skyfall_lazer_coords.txt` file alongside `syndicate_locations.txt`.
  - **Immediate Launch Blips**: As soon as Operation Skyfall Part 1 launches, every saved scanned base Lazer coordinate (falling back to baked apron spots if unscanned) is immediately marked with a red hostile blip from anywhere in Leonida, seamlessly handing off to live vehicle-attached blips as jets stream in!
- **Fixed Immediate Mass Despawning Bug (`src/skyfall.rs`)**:
  - Replaced the base-wide `base_jets_destroyed` sweep with exact per-jet coordinate tracking (`destroyed_jet_spots: Vec<[f32; 3]>`) + a **leave-radius arming gate (`> 800 m`)**:
    - While you remain within `800 m` of Mile Zero after Skyfall completes, **ZERO** jets despawn in front of you.
    - Once you leave `> 800 m` away, suppression arms and on future revisits suppresses **ONLY** ambient unoccupied Lazers spawning within `12 m` of the exact jets you destroyed (e.g., the 6 you blew up), leaving all other ~16 untouched jets parked at the base!
  - Backward-compatible save migration for `beta.10`/`beta.11` saves so old saves load cleanly without wiping untouched jets.

## v1.0.0-beta.11 (`dev-v1.0` Milestone 11 — SUV Hard Full Stop, Triangle Animated Boarding, Full-Face Follower Masks & Lazer Concrete Pad)

- **Root-Cause Fix: SUV Full Stop + Triangle (`△`/`Y`/`F`) Enter Regression (`src/empire.rs`, `src/heist.rs`)**:
  - **SUV Full Stop**: Once braked below `0.35 m/s`, `hold_vehicle_full_stop` now engages `FREEZE_ENTITY_POSITION(veh, true)` + `velocity = ZERO` so waiting SUVs hold `speed == 0.000, accel == 0.000` on any slope with zero creeping, while `release_vehicle_full_stop` automatically unfreezes the instant the SUV starts driving or hands over the wheel!
  - **Triangle (`△`) Enter Regression**: Added `st.prison_break_scene.suv` to `find_near_occupied_ride` (previously missing, so `PedConfigFlag(3)` NO_JACK on the driver blocked native Triangle entry!) and moved the 2 Prison Break strike soldiers to rear seats `Passenger(1)` & `Passenger(2)` so `Passenger(0)` (front-right) is always wide open for the Boss.
- **Real In-Game Enter Animations Replacing Player Vehicle Teleports (`src/empire.rs`)**:
  - Replaced instant `me.put_in_vehicle` player teleports across `board_as_passenger`, `action_ride`, and owned P-996 LAZER boarding with native **`me.enter_vehicle(&v, seat, Gait::Run, ...)`** (`TASK_ENTER_VEHICLE` — real door-opening, chopper-climbing, and boat/motorcycle sitting animations!). Extended `pending_board` wait window to `7.5 s` so the animation completes smoothly without premature snap-in.
- **Follower NPC Full-Face Masks Fix (`src/masks.rs`)**:
  - Fixed `pick_mask_candidates` randomly selecting low-positioned `KIND_BANDANAS` (`score 60–70`) out of the mixed candidate pool: now strictly filters to full-face balaclavas & facemasks (`priority >= 80`, excluding `KIND_BANDANAS`) whenever any full-face mask exists.
- **Called Lazer Spawn Shifted `+5 m` Further Right Onto Concrete (`src/empire.rs`)**:
  - Shifted `AIRSTRIP_PAD_LAZER` from `(-7177.5, 3467.7, 6.3)` (`+14 m` right) to **`(-7181.3, 3471.0, 6.3)`** (`+19 m` right, `+24 m` forward, `30.6 m` from `AIRSTRIP`) so all wheels sit 100% on concrete.

## v1.0.0-beta.10 (`dev-v1.0` Milestone 10 — Phone 2D Nav Isolation, Lazer Right-Runway Spawn, Skyfall Base Blip & Permanent World Persistence, Deferred Prison Vest)

- **Phone UI 2D Nav Bug Fix (`src/phone_ui.html`)**:
  - Fixed holding/tapping `Up` or `Down` repeatedly jumping into the Crew tab: added `e.stopImmediatePropagation()` + `e.stopPropagation()` on every handled `viper-nav` event (including inside the debounce guard), added a capture-phase `keydown` guard blocking browser Arrow focus traversal out of `#view`, and switched `buildSpatialRows` to scroll-invariant coordinates (`r.top + view.scrollTop`) strictly filtered to `view.contains(el)`.
- **Called Lazer Runway Spawn Fixed to Right Side (`src/empire.rs`)**:
  - Moved `AIRSTRIP_PAD_LAZER` from the far-left grass (`(-7126.0, 3456.0, 6.3)`) onto the **right side of the runway pavement** (`(-7173.6, 3472.2, 6.3)`, `+14 m` right / `+18 m` forward along `AIRSTRIP_HEADING = 2.433`) so your called P-996 LAZER spawns cleanly on tarmac without colliding with your Garage Plane.
- **Operation Skyfall — Base Blip, Live Vehicle Entity Tracking & Permanent Post-Skyfall World Persistence (`src/skyfall.rs`)**:
  - Switched Skyfall base & target jet blips from `BlipType::OBJECTIVE` to verified `BlipType::LOCATION` + `BlipType::ENEMY` + `BlipType::RED` (with automatic keep-alive on the Mile Zero base blip so the military base is ALWAYS marked on the map from across Leonida!).
  - Upgraded target scanning to scan the full active vehicle pool (`g.vehicles()`), track live `Vehicle` entity handles with individual red blips removed the exact moment each jet is destroyed, and spawn missing apron Lazers as a fallback if `< target_count` streamed in once inside `450 m`.
  - Added persisted **`base_jets_destroyed`** world consequence: after completing Operation Skyfall, flying over Mile Zero later automatically clears unoccupied ambient base Lazers (strictly protecting the player's own vehicle and owned Lazer!) so the base visibly stays wiped out.
- **Prison Break — Player Tactical Vest Deferred Until Boarding SUV (`src/heist.rs`)**:
  - Moved player `give_armour(2)` out of `launch_live_prison_break` so your tactical vest is granted seamlessly inside the Strike Team SUV once you board (never visibly popping onto the player on the street).

## v1.0.0-beta.9 (`dev-v1.0` Milestone 9 — SUV Rock-Solid Full Stop & Prison Break Wild Hog Helipad Overhaul)

- **Global Rock-Solid SUV Full Stop (`src/empire.rs`)**:
  - Fixed root cause of pickup SUVs creeping and stopping in a loop: GTA VI's ambient driver AI resumed creeping whenever `TASK_VEHICLE_TEMP_ACTION(27)` expired after 1.5 s.
  - Added `hold_vehicle_full_stop` (10 Hz continuous handbrake/brake refresh + `set_forward_speed(0.0)` + zeroed horizontal velocity) applied uniformly across Garage deliveries, Manager SUV meetings, and Prison Break SUVs so every waiting vehicle holds `speed == 0, accel == 0` with zero creeping until you climb in!
- **New Prison Break Launch Flow (`src/heist.rs`)**:
  - Launching Prison Break now dispatches your crew SUV to your location (rock-solid full stop until you board), plays alignment-reactive briefing dialogue, drives you + your squad to **Wild Hog Airstrip Helipad (`-7320.2, 3224.5, 6.3, hdg -2°`)**, clears any ambient helicopters on the pad, and stages Vega's extraction chopper waiting hot dead-center on the helipad!
- **Tactical Vests / Body Armor Instead of Parachute (`src/heist.rs`)**:
  - Removed the parachute grant on Prison Break launch and issued tactical body armor (`give_armour(2)`) to both the player and all strike squad soldiers.
- **Interior Prison Following (`src/heist.rs`)**:
  - Tightened strike crew follow tether to `8.0 m` (`PRISON_INTERIOR_FOLLOW_M`) so squad soldiers actively follow you inside prison buildings to the captive and back out to the extraction chopper while fighting guards along the way.
- **Dead Soldier Blips & Return Mourning Dialogue (`src/heist.rs`)**:
  - Falling soldiers immediately have their living green blip replaced by a red `KIA: <name>` marker.
  - If any soldier dies during the assault, the return flight plays dedicated mourning dialogue where the rescued prisoner and surviving crew mourn the fallen by name.
- **Exact Wild Hog Helipad Return Landing + 120s Waiting SUV Chauffeur Handoff (`src/heist.rs`, `src/empire.rs`)**:
  - Return chopper clears ambient helis within `45 m` of `(-7320.2, 3224.5, 6.3)` and lands dead-center with heading `-2°` (`358°`) and damped lateral drift.
  - Payout triggers immediately on landing debrief; the pickup SUV loads the crew, holds a rock-solid full stop for **120 seconds**, asks `"You coming, boss?"`, and if you hop in seamlessly hands off into Chauffeur/Ride mode to drive you straight to your map waypoint!

## v1.0.0-beta.8 (`dev-v1.0` Milestone 8 — 2D Spatial Phone Navigation & Debt Ceiling Adaptive Ace Squadron)

- **True 2D Spatial Row/Column Navigation in SYNDICATE OS (`src/phone_ui.html`)**:
  - Replaced flat 1D focus stepping with `buildSpatialRows` (`getBoundingClientRect()` visual row grouping + `preferredNavX` column memory):
    - **Up / Down**: ALWAYS moves strictly vertically one visual row at a time (picking the element closest to `preferredNavX`), never stepping sideways through horizontal buttons or toggles.
    - **Left / Right**: ALWAYS moves strictly horizontally within the current visual row (wrapping cleanly within multi-button rows; no unintended vertical jumps).
- **Op Debt Ceiling Dogfight 2 — Coordinated Ace Squadron + Player Flight Telemetry (`src/debt_ceiling.rs`)**:
  - Added a rolling **Player Flight Telemetry Recorder** (`FlightTelemetry`) capturing the player's turn bias (left vs right breaks), average airspeed, preferred altitude band, and climb/dive bias during Dogfight 1 (and live during Dogfight 2).
  - Upgraded Dogfight 2 (`Part3DescentAndDefense`) into a **3-role Coordinated Ace Squadron** (Lead tail-presser, Flanker pincer wingman cutting inside `player_pos + vel*2.5s` toward your recorded favorite turn side, and High-Cover boom-and-zoom ace holding `+150 m` above your altitude band and diving when you slow or pitch up).
  - Added a dynamic Enemy Ace radio callout at Dogfight 2 start reflecting your actual recorded Dogfight 1 flying habits.

## v1.0.0-beta.7 (`dev-v1.0` Milestone 7 — Irredeemable Safety Clamp, Alignment-Reactive Speech, Verified Enterable Safehouses & Headlights Audit)

- **CRITICAL Safety Clamp — NEVER Push Player Into `Irredeemable` (`src/natives.rs`)**:
  - Crime Syndicate now stops all negative temperament nudges strictly at `PSYCHO_SAFE_FLOOR` (`-95.0`, inside `Psycho`) and NEVER writes `SET_STORY_CHARACTER_TEMPERAMENT_CONDITION` (breaking points).
  - If the player is already `Irredeemable` (`breaks >= 3`) from their own gameplay, their profile is left completely untouched.
- **Real-Time Alignment-Reactive Contextual Speech Bubbles (`src/talk.rs`, `src/favours.rs`, `src/natives.rs`)**:
  - Drivers and soldiers now read the player's live GTA VI Criminal Profile (`Professional` / `Hardened-Violent` / `Psycho+`) in real time:
    - **Professional**: Respected, composed, tactical driver greetings, calm requests, disciplined combat callouts.
    - **Hardened / Violent**: Gritty street-crew tone.
    - **Psycho / Irredeemable**: Drivers sound visibly nervous & hesitant when greeting you or asking for favours (`"Uh, boss—don't get mad, please..."`); soldiers reflect your unhinged aura in combat while still terrified of crossing you!
- **Verified Enterable Safehouses from `viper-mods/mod-safehouses` (`src/properties.rs`)**:
  - Replaced both remaining unverified placeholder catalog coordinates with verified enterable GTA VI `1.0.2.1` locations (`Sunlite Auto & Fuel Front`, `Big Day Fight Club & Gym`) and added 6 more verified enterable safehouses (`Raul's Houseboat`, `Kingfishers Stilt House`, `Lake View Cabin`, `Hillside Winery House`, `Watson Bay Safehouse (West)`, `Grayson Motel Hideout` — 16 verified enterable properties total, skipping Jason's House to avoid story conflicts).
- **Headlights Audit & Owned Vehicle Driving Hygiene (`src/empire.rs`)**:
  - Audited all vehicle controls & natives: confirmed Crime Syndicate NEVER disables `INPUT_VEH_HEADLIGHT` and NEVER calls `SET_VEHICLE_LIGHTS`.
  - Stopped `tick_owned_vehicle_theft_guard` from calling `SET_VEHICLE_ALARM(false)` / `STOP_BRINGING_VEHICLE_TO_HALT` every 1 second during normal 0-star driving (only runs on boarding or at 5 s intervals while actively wanted), ensuring zero interference with vehicle subsystems.
- **Post-v1.0.0 Roadmap (`POST_V1_ROADMAP.md`)**:
  - Added `deidarazika`'s **Racketeering Ops** and **Two-Way Personal Garage <-> Gang Garage Vehicle Transfer** concepts for `v1.1.0+`.

## v1.0.0-beta.6 (`dev-v1.0` Milestone 6 — Live Playtest Fixes: Prison Break, Speech UI, Friendly Fire, Phone Nav & Real GTA VI Criminal Profile)

- **Dedicated Smooth Rounded Speech-Bubble Renderer (`src/speech_ui/SpeechCs.hx`, `src/speech_ui/mod.rs`, `src/talk.rs`)**:
  - Built & embedded our own D3D12-safe 9-slice Scaleform speech movie (`cs_speech.gfx`, 12 px rounded corners, zero `graphics.clear()` per frame) driven every render frame (`g.every(0)`).
  - **Zero jitter**: sub-pixel float coordinates with frame-rate-independent exponential smoothing (snaps cleanly on camera cuts).
  - **Buttery-smooth continuous fade**: continuous cubic ease-in (220 ms) and ease-out (450 ms) float alpha (`0.0..=100.0`) — zero stepped jumps!
  - **Zero phrase truncation**: wraps cleanly across up to 8 lines and expands card height dynamically so phrases are never cut short with `…`.
  - Automatically hides during cutscenes, Photo Mode, Pause Menu, and active SYNDICATE OS phone.
- **Friendly-Fire Blocked Crosshair Fix (`src/lib.rs`, `src/natives.rs`)**:
  - Fixed root-cause bug in `poll_friendly_aim_block`: `cam.rotation` is already in **radians**, so calling `.to_radians()` a second time pinned the aim ray near due North! Now uses exact `viper_rt::math::basis_of(cam.rotation)[1]`, checks both torso (`0.72 m`) and head (`0.45 m`) cylinders, sets `SET_CAN_ATTACK_FRIENDLY(false)` + native `set_ped_firing_blocked(true)`, and disables gunfire & melee attack controls while aimed at any friendly crew member.
- **Prison Break Overhaul (`src/heist.rs`)**:
  - Bound SUV arrival/drop-off dialogue strictly to `sc.suv_driver` (`Seat::Driver`), never a passenger soldier.
  - Upgraded strike crew & freed captive weapons from hardcoded GTA V hashes to real GTA VI 1.0.2.1 live-catalog big arms (`AssaultRifle` + `Shotgun`, forced visibly into hand).
  - Added `panic_bystanders_near_lz` (`p.flee_from_point(lz)`) so any ambient bystanders standing near the chopper landing coords immediately panic and run clear as the bird descends.
  - Fixed yard shootout AI: `stop_calm`, mutual `Hate` against `COP`/`SECURITY_GUARD`/`PRIVATE_SECURITY`/`ARMY`, aggressive combat attributes, and direct `sp.fight(&hostile)` targeting against live enemies in the yard.
- **SYNDICATE OS Native Back / Double-Back Navigation (`src/phone_ui.html`)**:
  - Removed the `"◀ Home"` button from all tabs.
  - Single-pressing `B` / `○` / `Esc` on any subtab/Chase Mode/Inbox returns to Home; pressing on Home puts the phone away; double-pressing `B` / `○` / `Esc` anywhere within `380 ms` closes the phone immediately. Dynamic `#hintBar` updated to show `Back · 2× Close` vs `Close`.
- **Real GTA VI 1.0.2.1 Criminal Profile + Per-Manager Standing Orders (`src/natives.rs`, `src/lib.rs`, `src/favours.rs`, `src/phone.rs`, `src/phone_ui.html`)**:
  - Wired directly into GTA VI's real story character temperament natives (`_GET/_SET_STORY_CHARACTER_TEMPERAMENT_VALUE` / `CONDITION`, `-100..=4` + breaking points `0..=3`: `Professional <-> Hardened <-> Violent <-> Psycho <-> Irredeemable`).
  - Added per-manager/per-squad **Standing Order** toggle in SYNDICATE OS (`Clean. In and out.` -> nudges positively toward Professional; `No witnesses` -> nudges toward Psycho / Irredeemable), persisted cleanly in save data.
  - Balanced action matrix: paying driver/crew favour requests positively nudges toward Professional (`-4`), while refusing/stiffing nudges gently toward ruthless (`+2`).
  - Eliminated `"already Psycho"` / `"max psycho level at 100"` notification spam — notifications now fire ONLY on genuine Criminal Profile tier transitions.

## v1.0.0-beta.5 (`dev-v1.0` Milestone 5 — Polish, Prompts, Blips & Save/Load Audit)

- **Device-Matched Phone UI Prompts (`src/phone.rs`, `src/phone_ui.html`)**:
  - Passed `resolvedPromptStyle` into SYNDICATE OS and dynamically rendered the phone footer (`#hintBar`) to match the active input device: DualSense (`L1/R1`, `✕`, `△`, `○`), Xbox (`LB/RB`, `A`, `Y`, `B`), or KB+M (`Q/E`, `Enter`, `Tab`, `Esc`).
- **Speech Bubble Photo-Mode & Multi-Speaker Polish (`src/talk.rs`)**:
  - Added `should_suppress_speech_full` checking `g.owns_gameplay_pad()` so speech bubbles automatically hide in **Photo Mode** and **Pause Menu** as well as cutscenes, active Phone UI, and ambient chases.
- **Unified Blip Color Language & String Proofread (`src/skyfall.rs`, `src/empire.rs`, `src/specialists.rs`)**:
  - Standardized objective drop-off blips (`Senator Drop Zone`, `Ransom Exchange Drop-Off`) to **Yellow** (`BlipType::OBJECTIVE` + `YELLOW`), matching the unified language (Friendly = Green, Objective = Yellow, Enemy = Red).
  - Cleaned up the last 2 stale `6-star` player-facing strings (Senator Armstrong surrender line & Dirty Cop Ambush log -> `5-star`).
- **Guided First Steps & Save/Load Integrity Tests (`src/lib.rs`)**:
  - Added `onboarding_step_hint` (first recruit -> first job -> first vehicle -> silent sandbox) and unit tests covering Yacht/Lazer/Skyfall/Debt Ceiling save round-trips and empty/legacy old-save upgrade safety.

## v1.0.0-beta.4 (`dev-v1.0` Milestone 4 — Dedicated Playtest Runner)

- **Dedicated Playtest Runner & Live Audit Readout (`src/lib.rs`, `src/phone.rs`, `src/phone_ui.html`)**:
  - Added a dedicated **Playtest Runner** inside the collapsed `Advanced / Debug Tools (Playtest)` drawer on SYNDICATE OS with a **Live Entity / Blip / State Audit Readout** (`Active Op`, `Tracked Vehs`, `Tracked NPCs`, `Tracked Blips`, `Followers`, `Last Cleanup`) so testers can visually verify `0` leaked entities/blips after any fail, abort, or `WASTED`.
  - Added 16 1-tap Playtest actions: `1-Tap Sandbox Prep`, `Test: Gang Base Raid`, `Test: Jewelry Heist`, `Test: Convoy Hit`, `Test: Ransom Op`, `Test: Wild Hog 4-Pad`, `Test: Yacht Sea Heli`, `Test: Sports Bike`, `Test: Race Car`, `Test: Heli Cam`, `Test: Air Diversion 3★`, `Test: Jet Diversion 3★`, `Test: Skyfall P1`, `Skip P1 -> Skyfall P2`, `Test: Debt Ceiling`, and `Test: Chase Mode 2★`.
- **Post-v1.0.0 Roadmap (`POST_V1_ROADMAP.md`)**:
  - Documented `deidarazika`'s **K9 & Exotic Pets Specialist** concept for `v1.1.0+` (keeping `v1.0.0` strictly feature-frozen), including verified native GTA VI `1.0.2.1` animal model hashes (German Shepherd, Rottweiler, Doberman, Pit Bull, Florida/Black/Legendary Panther, Bengal Tiger, American/Legendary/Two-Headed Alligator, Burmese Python, Black Bear).

## v1.0.0-beta.3 (`dev-v1.0` Milestone 3)

- **Motorcycle Delivery Ghost-Rider & Idle Rider Fix (`src/empire.rs`)**:
  - Fixed `driver_profile_for` missing Sports Bike (`idx 12`) in `is_bike` (now dynamically checks `GarageCategory::Motorcycles` for all 3 bikes: Dirt, Sports, Highway).
  - `seat_driver` now places motorcycles upright on their wheels (`on_ground_properly`) before seating, verifies & retries `Seat::Driver` occupancy so the rider never spawns off-bike ("ghost rider"), and immediately issues `order_drive` so the delivery rider never sits idle!
- **SYNDICATE OS Home Screen Gamepad Focus & Gated Debug Drawer (`src/phone_ui.html`)**:
  - Fixed `viewButtons()` to include `.home-tile` buttons so gamepad D-pad & keyboard focus navigate every Vanilla Home Screen tile seamlessly.
  - Grouped Debug & Reset Progression tools inside a collapsible **Advanced / Debug Tools (Playtest)** drawer (`debugDrawerOpen`, collapsed by default) + added 1-tap `Skip Skyfall P1` button inside the drawer.
- **Safe Keybind Seeding & Legacy Migration Guard (`src/hotkeys.rs`, `src/lib.rs`)**:
  - `seed_keybindings_in_dir` & `hotkeys::load_and_migrate` now verify `mods\viper_crime_syndicate.dll` exists in the target directory before writing `mods\viper_crime_syndicate.toml`.
  - Added `hotkeys::moved_binding_for` checking `is_old_default(action, was)` so one-time legacy key migration NEVER overwrites user-rebound keys.

## v1.0.0-beta.2 (`dev-v1.0` Milestone 2)

- **Gang Color Wired Everywhere (`src/empire.rs`, `src/phone.rs`, `src/phone_ui.html`, `src/lib.rs`, `src/talk.rs`)**:
  - **SYNDICATE OS Phone UI**: Dynamically themes `--accent`, `--crimson`, `--accent-rgb`, header glow, emblem, home tiles, and highlights directly from your active Gang Color (`colourHex` / `colourRgb`).
  - **Live Vehicle Repainting**: Changing Gang Color immediately repaints all live Syndicate vehicles (deliveries, Manager SUV, owned Lazer, Yacht Sea Sparrow, and your current owned ride) + refreshes follower crew blips and follower speech-bubble name tags!
- **SYNDICATE OS Phone UI Vanilla-Style Overhaul (`src/phone.rs`, `src/phone_ui.html`)**:
  - Added a **Vanilla-Style Big-Icon Home Screen** (Crew, Heists, Garage, Money & HQ, Ops & Raids, News & Settings) themed in your Gang Color, with a single consistent **`◀ Home`** back button.
  - **Chase Mode**: Opening the phone with a wanted level (`wanted > 0`) opens straight to **Launch Crew Diversion, Clear Wanted (Kovacs), Pull Over, and Call Escape Vehicle**.
  - **Contextual Heist Mode**: When a high-profile heist is live, opens straight to Heist controls (and locks **Yacht Teleport** during active heists so it can never sequence-break a mission!).
  - Added **Text Size (`Normal / Large / XL`)** and **High-Contrast Mode** toggles, plus a `110 ms` navigation debounce on `viper-nav` eliminating D-pad Up/Down & L1/R1 double-bounce.
- **Safehouse, HQ & Front Business Scouting Helper (`src/lib.rs`)**:
  - Added 1-tap **Scout Waypoint** rows for every Safehouse, HQ, and Front Business inside **Pin Locations** right alongside **Pin Here** & **Export Locations**, making it effortless to inspect and replace any placeholder house in-world.
- **Speech Bubbles & Dialogue Polish (`src/talk.rs`, `src/phone.rs`)**:
  - Automatically suppresses speech bubbles while the Phone UI is open, during cutscenes, and suppresses ambient banter during active police chases (`wanted > 0`).
  - Added a **25-second dialogue repeat cooldown** so identical ambient lines never repeat back-to-back.
- **Vehicle, Diversion & Camera Audit Fixes (`src/helicam.rs`, `src/diversion.rs`, `src/natives.rs`)**:
  - **Helicopter Exterior Camera**: Unconditionally refreshes `PROP_USE_OUTSIDE_VEH_CAM = 1` when enabled so GTA VI's seat-shuffle task can never silently flip it back to the interior cabin angle.
  - **Jet Diversion AI**: Replaced instant 180° heading snaps with smooth banked turning (`smooth_jet_heading_step`, max ~20° per tick) aligned along the nose vector.
  - **Race-Car Driver Reverse Fix**: Stripped emergency-reverse flag (`0x400`) from `ROAD_DRIVING_RACE` so Rico's sports/race cars never back up in reverse.

## v1.0.0-beta.1 (`dev-v1.0` Milestone 1)

- **Real In-Game Gang Base Raids — Zero Artificial Defender Spawns (`src/empire.rs`, `src/context.rs`)**:
  - Leading a Gang Base Raid NEVER artificially spawns fake defender waves: your crew follows you into the selected Leonida gang base (`KNOWN_GANG_BASES`) and fights the native GTA VI gang NPCs defending it, with guaranteed long-range red `BlipType::OBJECTIVE` + `RED` blips (fixing the old `BlipType::ENEMY` base-icon bug) and a live `Native Defenders Remaining` HUD counter.
- **Real In-Game Jewelry Store Heists — Zero Artificial Guard Spawns (`src/context.rs`, `src/empire.rs`, `src/lib.rs`)**:
  - Added selectable **Known Jewelry Stores (Leonida)** (`KNOWN_JEWELRY_STORES`, 8 curated Vice City / Vice Beach / Starfish Island / Port Gellhorn / Keys stores) right alongside Known Gang Bases.
  - Leading a Jewelry Heist spawns ZERO fake guards: your crew follows you inside and covers the doors while you smash & grab the display cases (`0% -> 100%` live HUD progress + natural police response) and escape > 180 m!
- **Properly Scripted Lead Convoy Hits & Lead Ransom Ops (`src/empire.rs`)**:
  - **Lead Armored Convoy Hit**: Spawns a real moving armored cash van (`Stockade` / `Securicar` / `Insurgent` / `Granger 3600LX`) + armed driver & escorts on the nearest drivable road (`BlipType::OBJECTIVE` + `RED`), stop/disable the van, grab the marked bills, and clean up all entities/blips on win/fail/abort/`WASTED`.
  - **Lead VIP Ransom Op**: Spawns a real VIP target + 2 armed bodyguards + luxury sedan (`BlipType::OBJECTIVE` yellow VIP blip), neutralize guards & capture the VIP (surrenders peacefully into your vehicle/follow), then escort them alive to the green road drop-off (immediate fail + zero payout if VIP or Boss dies!).
- **Core Consistency & Audit Fixes (`src/heist.rs`, `src/skyfall.rs`, `src/debt_ceiling.rs`, `src/specialists.rs`, `src/diversion.rs`, `src/lib.rs`)**:
  - **Uniform `WASTED` Fail Guard & Cleanup**: Dying (`!me.is_alive()`) immediately fails & cleans up with ZERO payout across Skyfall Part 1, Skyfall Part 2, Debt Ceiling, Prison Break, and all Lead Ops.
  - **Debt Ceiling Live X/N Counter**: Updated Part 3 HUD to display `Jets Destroyed: X/N | Tanks: M | Time: MM:SS` matching Skyfall.
  - **Wild Hog Airstrip 4-Pad Separation**: Disjoint tarmac pads (`>= 30 m` apart) for Garage Plane, Owned P-996 LAZER, Prison Break Extraction LZ, and Skyfall Part 2 Private Jet so assets never overlap.
  - **Yacht Sea Sparrow Water-Surface Z Fix**: Raised Yacht moored Sea Sparrow spawn/moor Z clearance (`+1.95 m`) so pontoons float cleanly above swells instead of half-sunk.
  - **Sgt. Kovacs Skyfall Lockout**: `blocks_kovacs_for_op` now locks out Kovacs during Skyfall Part 1/2 raids as well as Debt Ceiling.
  - **Skyfall Defaults & Debug Skip**: Default Skyfall Part 1 target count is now `"All Base Jets"` (`0`), and added `Debug: Skip Skyfall Part 1` in the Debug menu.
  - **5★ Wanted Cap String Consistency**: Cleaned up stale `6-star` / `six stars` UI & dialogue strings across Kovacs, Armstrong, and Diversions to match GTA VI's `5★` max cap.

## v0.9.5

- **Operation Skyfall Part 2 — Wild Hog Airstrip Spawn & Engines Off (`src/skyfall.rs`)**:
  - The Part 2 Private Jet now **ALWAYS** spawns at **Wild Hog Airstrip** (`AIRSTRIP`, with GPS waypoint + yellow objective blip set immediately on launch and clean tarmac streaming within `450 m`) — NEVER in front of the player!
  - Spawns 100% stationary with **engines OFF** (`set_engine_on(false, true, true)` + `Vec3::ZERO` velocity held until you board) so it never rolls forward or runs over the player.
- **Operation Skyfall Part 2 — Fix Endless Parachute Spawning (`src/skyfall.rs`)**:
  - Removed the unconditional per-tick `chute::give(&me)` call in `tick_kidnap_jet_scene` and gated parachute equipping behind a one-shot `player_chute_given` + `!chute::has_pack(&me)` check so your parachute is equipped at most once.

## v0.9.4

- **Prison Break Extraction Landing Spot -> Wild Hog Airstrip (`src/heist.rs`)**:
  - Replaced the swamp exfil LZ with **Wild Hog Airstrip** (`AIRSTRIP`) so the extraction helicopter always flies to and touches down cleanly on flat, obstacle-free runway tarmac (with smooth runway descent assist and zero swamp/tree crashes).
- **Diversion Chopper Proximity, No Artificial Wanted Clear & Side-Door Gunners (`src/diversion.rs`)**:
  - **Closer Visible Spawn**: Diversion gunship now spawns `~72 m` laterally beside & `38 m` ahead of your flight path (`~81 m` total, `>= 65 m` safe separation) so it flies right into view instead of spawning far behind.
  - **Real 4-Seat Gunship + Side-Door Gunners**: Prioritizes 4-seat tactical helicopters (`Buzzard`, `Maverick`, `SuperVolito`) and seats 2 armed gunners in the left & right rear side-door seats (`Seat::Passenger(1)` & `Seat::Passenger(2)`) with GTA V/RAGE driveby combat attributes (`BF_CanUseVehicles`, `BF_CanDoDrivebys`, `BF_AlwaysFight`, `BF_CanLeaveVehicle = false`), rifles/RPGs forced in hand, and active `fight` + `shoot_at_coord` bursts + side-door MG/rocket volleys against pursuing police choppers.
  - **Natural Wanted Escape**: Removed blanket `set_wanted_ignore_crimes(true)` and gated search-zone pinning behind `!has_police_los && dist >= 140 m` so the diversion genuinely draws police choppers off you without artificially wiping your wanted stars.
- **Silence Trivial Background Notifications During Active High-Profile Heists (`src/lib.rs`, `src/empire.rs`, `src/heist.rs`, `src/properties.rs`)**:
  - Added `ModState::is_high_profile_heist_active()` (active during Prison Break, Operation Skyfall, Operation Debt Ceiling, Reserve Bank, Yacht, and Military Jet ops) and silenced all trivial ambient toasts (passive job completions/payouts, vehicle deliveries, ambient Manager SUV pull-ups, scouts, digests, hints, and front revenue toasts) so ONLY active-mission notifications appear during high-profile heists.
- **Operation Skyfall Native Base Jets, Natural 4-Star Scramble & Guaranteed Red Blips (`src/skyfall.rs`, `src/debt_ceiling.rs`)**:
  - **Zero Fake/Stationary Spawned Jets**: Completely removed spawned target jets and spawned defending jets in Operation Skyfall! Instead, attacking Mile Zero maintains a **4-star wanted level** so GTA VI's native base defense jets scramble naturally.
  - **Track & Blip Existing Native Mile Zero Jets**: Continuously scans all native military jets already parked or scrambling at Mile Zero (expanded military aircraft matching, excluding player's own vehicle), attaches guaranteed long-range red blips (`BlipType::OBJECTIVE` + `BlipType::RED` — fixing the broken `BlipType::ENEMY` base-icon bug that hid both base and target blips!), counts every destroyed native jet cleanly without double-counting, and includes a 6-second empty-base anti-softlock guard once `>= 3` native jets are destroyed.

## v0.9.3

- **SYNDICATE OS Phone `Heists` Tab Switching Fix (`src/phone_ui.html`, `src/phone.rs`)**:
  - Fixed a `ReferenceError: s is not defined` inside `renderHeists()` (`s.debtCeiling` -> `state.debtCeiling`) that blocked switching into the **Heists** tab in `v0.9.0`–`v0.9.2`. Verified all 6 SYNDICATE OS tabs render cleanly with zero JS errors.
- **Prison Break Complete Immersion & Combat Polish (`src/heist.rs`, `src/natives.rs`)**:
  - **Open-Road SUV Spawn**: Multi-compass drivable road-node probe (`find_open_road_spawn`) snaps the Prison Break SUV onto a clean open road (`18–120 m`) instead of spawning in trees.
  - **Full Stop Before Crew Exit + Rifles Visibly In Hand**: SUV driver brakes to a true full stop (`< 0.8 m/s` via handbrake `TASK_VEHICLE_TEMP_ACTION(27)`) before strike crew exit, and every strike soldier has their Carbine Rifle forced visibly into hand (`SET_CURRENT_PED_WEAPON` with `bForceInHand = true`) on spawn, SUV exit, and prison yard dismount.
  - **Masked Extraction Pilot**: Extraction chopper pilot now uses a mask-compatible crew model when `Heist Crew Masks` is ON so the pilot always wears a visible robbery mask/balaclava.
  - **Direct Forward Takeoff + Faster Touchdown**: Replaced stationary straight-up climb with forward-bearing climb toward the prison (eliminating the backwards flight loop), transitioned into landing earlier (`<= 220 m` at `22 m/s`), and added smooth physics-guided descent assist (`prison_heli_descent_nudge`, zero teleports/snaps) for a crisp ~6–10 s yard touchdown.
  - **En-Route Crew Dialogue**: Added 4 atmospheric crew & pilot dialogue beats during the flight to Leonida State Penitentiary referencing your captive's actual callsign.
  - **Active Yard Combat + Visible Cover Chopper + Reinforced Extraction Heli**: Strike crew actively follows you around the prison yard when > 12 m behind and engages guards within 65 m; a visible friendly **Syndicate Cover Chopper** (green blip + pilot + 2 armed cabin gunners) deploys overhead on yard touchdown (`~85 m` lateral / `+52 m` AGL) to draw tower & police fire; and the extraction helicopter is reinforced (`engine_health = 5000.0` + bullet protection while parked in the yard) so small-arms fire can't cripple it before extraction!

## v0.9.2

- **Prison Break Death / Chopper-Destroyed Fail Guard & Polish (`src/heist.rs`)**:
  - **No False Victory After `WASTED` / Explosion**: Added per-tick `prison_break_fail_reason` checking player death (`!me.is_alive()`), extraction helicopter destruction (`!hv.is_alive()`), and captive death (`!cp.is_alive()`) — dying during escape immediately fails & cleans up the op instead of letting post-death `wanted == 0` trigger `"Clean extraction, boss."` + `+$495,000`!
  - **Airborne Launch Guard & Yard Polish**: Blocks launching SUV + Chopper Prison Break while airborne (`AGL > 15 m`), adds brief 2.5 s ragdoll protection on yard touchdown so rotor-wash never slams the player near death, and seats any straggling strike crew before `"Everyone's aboard!"` liftoff.
- **Operation Skyfall Kill Tracking & Tarmac Cleanup (`src/skyfall.rs`, `src/lib.rs`)**:
  - **Zero Phantom Pre-Launch Kills & Reliable Tarmac Kill Registration**: Target jets now register destruction on `!is_alive() || health <= 0.0` (never on far-away stream-out!), and `cleanup_airbase_scene` deletes our spawned mission jets on reset/abort/re-launch so 15–20+ jets never pile up clipping on the Mile Zero apron.
  - Debug resets (`Reset High-Risk Ops & Skyfall` and `FULL MOD RESET`) now immediately abort and clean up live `skyfall_airbase`, `skyfall_kidnap`, `prison_break_scene`, and `debt_ceiling_scene`.
- **Single Active Speech Bubble Per Speaker & Safe Diversion Spawn (`src/talk.rs`, `src/diversion.rs`, `src/heist.rs`)**:
  - Clears any active `viper::speech` bubble for a speaker before emitting a new chunk (and suppresses bubbles while player is `WASTED`), eliminating duplicate simultaneous speaker bubbles & subtitle desync.
  - Enforced `>= 135 m` safe lateral clearance on both **Sea Sparrow Air Diversion** and **Prison Break Cover Chopper** spawns so friendly aircraft never clip or collide with your extraction helicopter.
- **Showcase QA Polish Sweep (`src/heist.rs`, `src/lib.rs`, `src/phone.rs`, `src/specialists.rs`)**:
  - Enforced Manager roster hard cap (`<= 7`) on save load.
  - Blocked `$10,000` charge when calling/traveling to P-996 LAZER while already flying it (`$0` free notice).
  - Synced Reserve Bank Heist SUV briefing prices & Elite count (`$60K` / `6` Elites / `$75K` / `$50K` / `$2M`) with live SYNDICATE OS launch costs.
  - Suppressed `"stealing a Military Jet"` unlock invite when you already own the P-996 LAZER.
  - Updated Sgt. Kovacs betrayal copy from `"6 stars"` to `"5 stars"` (GTA VI max) and fired the betrayal toast immediately alongside the subtitle.
  - Suppressed `"Sent 0 soldier(s) home."` spam when 0 backup soldiers are active.
  - Fixed duplicated `"Elite Elite <name>"` prefix via `format_elite_name(...)`.

## v0.9.1

- **Prison Break Live-Playtest Overhaul (`src/heist.rs`, `src/empire.rs`)**:
  - **Clean SUV Disembark + Friendly Crew Blips**: Strike squad soldiers cleanly exit the SUV (`TASK_LEAVE_VEHICLE`), immediately follow/cover the player, and every crew member now gets a persistent friendly green map blip.
  - **Zero Helicopter Ground-Snap Teleports**: Removed all `hv.set_position(...)` ground-snap teleports on pickup, prison insertion, and exfil, and removed the 10 Hz heading/position snapping loop in `tick_heli_landing_stabilizer` so Pilot Vega uses native GTA VI helicopter landing AI (`TASK_HELI_MISSION` / `heli_to_heading`), steers clear of obstacles, and touches down naturally near the LZ without micro-teleporting.
  - **Early Captive Inmate Spawn + Persistent Blip**: Pre-spawns the captive Elite inmate as soon as you approach within `320 m` of Leonida State Penitentiary (with guaranteed fallback model, ground Z resolution, and fixed `BlipType::LOCATION` + `FRIENDLY` + `GREEN` map blip) so they are ALWAYS waiting at the yard waypoint.
  - **Automatic Extraction Takeoff Diversion Chopper + Armor Boost**: The moment you board the extraction helicopter to lift off, your extraction chopper's engine/hull is reinforced and a friendly **Syndicate Cover Chopper** (pilot + armed cabin gunner) automatically deploys overhead to draw police & tower fire while you escape!
- **Operation Skyfall Target Blips & Persistent Objective HUD (`src/skyfall.rs`, `src/debt_ceiling.rs`)**:
  - **Fixed Missing Target Jet Map Blips**: Fixed `add_blip_on_vehicle(BlipType::ENEMY, ...)` (which passed a style-only enum as the base blip icon!) to use `BlipType::LOCATION` layered with `BlipType::RED` + `BlipType::ENEMY`, with per-tick blip persistence checks so EVERY Skyfall & Debt Ceiling enemy jet always shows an unmistakable long-range red radar/map blip.
  - **Non-Buried `X / N` Target Counter**: Added a crisp, persistent on-screen objective HUD (`SKYFALL — Targets Destroyed: X / N`) refreshed immediately on every kill and every 3 s so kill progress is never buried by overlapping feed notifications.
- **Speech Bubble Zero-Truncation Fix (`src/talk.rs`)**:
  - Replaced pure char-count thresholding (`112` chars, which could still wrap to 5 lines and trigger `…` on wide words) with `BUBBLE_MAX_CHARS = 88` **plus** a conservative DejaVu Sans pixel-width 4-line wrap check (`308 px × 4` inside `viper::speech`'s `340 px × 4` box) so **ZERO** lines ever truncate with `…` while keeping balanced, zero-orphan multi-bubble splits!

## v0.9.0

- **Operation Debt Ceiling — High-Altitude P-996 LAZER Orbital Strike (`src/debt_ceiling.rs`, `src/heist.rs`, `src/natives.rs`, `src/specialists.rs`, `src/lib.rs`, `src/phone.rs`, `src/phone_ui.html`)**:
  - **5-Prerequisite Endgame Gate**: Unlocks after **Operation Skyfall** once you own the **P-996 LAZER** and have **Viktor**, **C. Leek**, and **Elena (The Accountant)** hired, complete with a full **Manager SUV Cruising Briefing**.
  - **3 Multi-Day Preps**:
    1. **High-Altitude P-996 LAZER Upgrade (Viktor, `$280K`)**: Permanently lifts your owned Lazer's flight ceiling to `~2,350 m` and equips faster, extended-range (`1,650 m`) custom lock-on & intercept missiles active **ONLY** in your upgraded Lazer (enemy Lazers remain strictly stock!).
    2. **Shell Company Loans (Elena, `$120K`)**: Closes massive shell-company credit lines that unlock on victory with zero penalty on failure.
    3. **Orbital Telemetry Lock (C. Leek, `$140K`)**: Locks the billionaire's orbital debt-record satellite pass directly over Vice City.
  - **3-Part Live Aerial Execution (Fly It Yourself)**:
    - **Part 1 — Low Dogfight Over Vice City (Hydra Rule)**: Clear 4 enemy Lazers over downtown while staying below `320 m`; climbing too early scrambles reinforcements.
    - **Part 2 — The Climb (Option A Starry Stratosphere)**: Stock enemy Lazers stall out around `~850 m` while you climb into the stratosphere. **Option A** smoothly blends a custom GTA VI `TimecycleModifier` (`cs_debt_stratosphere`) + temporary night sky-clock shift above `900–2,100 m` so GTA VI's real stars come out at peak altitude, restoring your exact original time of day smoothly on descent! Viktor shares cosmonaut stories over radio (subtitles + bubbles) while Leek guides your lock onto the frozen orbital target — detonate it on cue with a multi-stage fireball!
    - **Part 3 — The Descent (Wild Hog Defense & Anti-Softlock Rule)**: Fight 5 elite enemy jets + a military tank battalion rushing Wild Hog Airstrip on a 6-minute timer. Sgt. Kovacs is locked out ("too hot"). You cannot land at Wild Hog until every jet is down, backed by long-range red blips, an urgent yellow last-jet marker, and an automatic stuck/out-of-bounds watchdog so it can never soft-lock! High-Stakes Lazer loss rule applies during the op.
  - **Rewards, Leonida News Wire & Aftermath**:
    - Modest one-time clean-money loan payoff (`$3.5M` clean to Safe + `+1,800 Rep`) + permanent High-Altitude Lazer in Garage.
    - **Friendlier City**: `CIVMALE`/`CIVFEMALE` set to `Respect` toward you plus occasional friendly local speech-bubble greetings celebrating the debt wipe.
    - **Leonida Shop Discounts**: Automatic **18% instant cashback** rebate on regular shop purchases (while owned Front Businesses still offer deeper discounts).
    - **Leonida News Wire (Text-Only)**: New dynamic news feed in SYNDICATE OS (`Comms -> Leonida News Wire`) reacting to all of your major heists, the orbital debt wipe, the billionaire's reaction, and Senator Armstrong.
    - **Aftermath**: Occasional billionaire armored-SUV hit-squad ambushes (separate from wanted heat) with ~45 s early warning from C. Leek, a **$150K Clean Pay & Reassure Senator Armstrong** moment, and clean persisted hook state for a future billionaire op!
  - **Debug Controls**: Added `Unlock Debt Ceiling`, `Finish Debt Preps`, and `Trigger Hit Squad` to both Classic Debug Menu and SYNDICATE OS, and wired `debt_ceiling` into `Reset High-Risk Ops & Skyfall` and `FULL MOD RESET`.

## v0.8.2

- **Manager SUV Speech Bubble Wrapping & Anti-Orphan Fix (`src/talk.rs`)**:
  - Raised single-bubble capacity (`BUBBLE_MAX_CHARS`) from `58` to `112` characters to match `viper::speech`'s actual `340 px × 4-line` DejaVu Sans box (verified against exact font glyph widths so normal 60–112 char Manager SUV briefing sentences stay in a **single bubble** without triggering `…` truncation).
  - Replaced greedy tail-chopping in `split_speech_chunks` with a **balanced, anti-orphan splitter** that targets even chunk lengths around natural sentence (`. ! ?`), clause (`; : , — -`), or word boundaries — eliminating 1-word orphan second bubbles while preserving every word and punctuation mark.
  - Raised max single-bubble reading time (`chunk_read_ms`) to `6.8 s` so full 4-line bubbles stay comfortably readable.
- **Playtest & Showcase Debug Progression Resets (`src/lib.rs`, `src/phone_ui.html`)**:
  - Added granular one-click Debug reset options in both the Classic Debug Menu and SYNDICATE OS Phone (`Reset Progression`):
    - **Reset Rep (0)**
    - **Reset Garage Vehicles**
    - **Reset Soldier Roster** (clears soldiers, active jobs, street backup blips, fallen list & unpaid cuts)
    - **Reset Managers & Specialists** (clears managers, specialists & Messages inbox)
    - **Reset Vault Cash** (Clean Safe, Dirty Cash, lifetime earnings & daily launder counters)
    - **Reset Gang Investments** (Armory, Intel, Fronts)
    - **Reset Properties & Fronts** (clears owned Safehouses, Tower HQ & Fronts while preserving custom pinned coordinates)
    - **Reset High-Risk Ops & Skyfall** (resets Yacht, Bank, Prison Break, Military Jet, Skyfall, Yacht/Lazer ownership, ops counters & daily cooldowns)
    - **FULL MOD RESET (Fresh Start)** — resets all Crime Syndicate progression at once while keeping your Settings, Hotkeys, Gang Colour, and custom pinned property coordinates intact!

## v0.8.1

- **Heavy Semi Truck Garage Vehicle + Twin Semi-Truck Highway Blockade & Switch-Car Diversion (`src/empire.rs`, `src/diversion.rs`, `src/phone.rs`, `src/phone_ui.html`, `src/lib.rs`)**:
  - Added the **Semi Truck** (`JoBuilt '81 Phantom Custom` / `Cartright Hauler` / `MTL Packer`, driven by Carmen) to the Syndicate Garage (`Cars`).
  - Buying the Semi Truck unlocks the **Twin Semi-Truck Blockade** as your **Ultimate Land Diversion** (selectable in the Quick Diversion override dropdown and automatically used by **Quick Diversion (Auto-Match)** when fleeing in a land vehicle!):
    - Spawns **two heavy semi trucks** `~180 m` ahead along your road/highway driving your direction at highway speed with a clean `8 m` center pass gap so you never see pop-in.
    - The instant you pass through the gap, both rigs **slam sideways (`±82°`) across the lanes with handbrakes locked** (`TASK_VEHICLE_TEMP_ACTION(27)`), sealing the highway behind you against pursuing police cruisers!
    - Simultaneously, **Soldier #3** waits `~150 m` further ahead in a **fresh, clean, tracker-stripped, player-owned getaway Switch Car** (green-blipped on your radar with `Seat::Driver` open!).
    - If you're riding with a Syndicate driver when the Switch Car is ready, your driver automatically **overrides your GPS waypoint**, pulls right beside the Switch Car, comes to a clean full stop for you to hop across, and drives off to draw heat!
- **Robbery Masks & Balaclavas on Heist Crew NPCs (`src/masks.rs`, `src/heist.rs`, `src/lib.rs`, `src/phone.rs`, `src/phone_ui.html`)**:
  - Dynamically discovers authentic GTA VI 1.0.2.1 `masks` & `bandanas` pieces (prioritizing balaclavas and facemasks) from the live clothing catalog with full memory safety checks, equipping them onto **Prison Break strike squad soldiers**, **Pilot Vega during the Prison Break**, and the **freed captive prisoner** when armed in the yard!
  - Gracefully skips any NPC model that declines outfit pieces (zero crashes, zero missing heads), and adds a persisted **`Heist Crew Masks: On/Off`** toggle in both Settings and SYNDICATE OS (ON by default).
- **Native GTA VI Friendly-Fire Aim-Block ("Blocked" Crosshair) on ALL Syndicate NPCs (`src/natives.rs`, `src/lib.rs`, `src/specialists.rs`)**:
  - Uses IDA-verified GTA VI 1.0.2.1 natives **`SET_PED_CAN_BE_TARGETTED` (`0x16F5_45DA_2066_C11A`, `PedConfigFlag 194`)** and **`SET_PED_FIRING_BLOCKED` (`0xD7E6_EB2F_7F2A_BEB3` -> `PedComponent71 + 1232` bit 4)** plus per-frame camera-ray & vehicle-occupant checks so aiming at **ANY** Syndicate NPC — drivers, pilots, boat captains, escorts (including after sending them home until they despawn!), heist crew, diversion crew, rescued prisoner, managers, and loyal specialists — shows GTA VI's native **"blocked" crosshair** and prevents firing!
  - Preserves normal aiming & combat against enemies, cops, and unhired or hostile/betrayed Sgt. Kovacs!
- **True Clean Full Stop (`Square` / `X`) on ALL Syndicate Vehicles (`src/empire.rs`, `src/natives.rs`)**:
  - Directly polls **`Square` / `X`** while riding as a passenger in any Syndicate ride (`Taxi` / Manager SUV `Cruising`).
  - **Cars / SUVs / Trucks**: Immediately clears the drive task, locks the handbrake via verified `TASK_VEHICLE_TEMP_ACTION(27)`, and damps velocity smoothly at 10 Hz to `0.0 m/s` until you set a new waypoint.
  - **Speedboats**: Immediately cuts propulsion and damps water velocity cleanly to a stationary `0.0 m/s` hold.
  - **Helicopters**: Immediately lands at the nearest clear spot below, OR if over unlandable terrain/water, immediately launches the **parachute bail-out climb**!
- **Restored Hold `Triangle` / `Y` to Take Over Driving (`src/empire.rs`)**:
  - **Short-tap `Triangle` / `Y`** outside ANY Garage vehicle (including 2-seaters & Sea Sparrow): peaceful passenger boarding with zero carjacking (`PED_CFG_NO_JACK = 3`).
  - **Hold `Triangle` / `Y` (`~0.5 s`)** outside OR inside ANY Syndicate Garage vehicle: clears `PED_CFG_NO_JACK`, permanently dismisses the driver/pilot out of the seat, and hands you `Seat::Driver` cleanly!

## v0.8.0

- **Blockbuster Two-Part Late-Game Heist — Operation Skyfall (`src/skyfall.rs`, `src/heist.rs`, `src/diversion.rs`, `src/phone.rs`, `src/phone_ui.html`)**:
  - **4-Prerequisite Endgame Gate**: Unlocks once you own the **P-996 LAZER**, have **The Soviet Connection (Viktor)** and **The Hacker (C. Leek)** hired, and own the **Private Jet** in the Garage (plus a Debug force-unlock toggle for immediate testing).
  - **Manager SUV Briefing**: Summon your managers for a cruising SUV briefing laying out both parts of Operation Skyfall and your Part 1 route choice.
  - **Part 1 — Destroy Mile Zero Air Station's Jets**:
    - **Route A — Train Standing Jet Crew (Viktor — Former MiG Pilot)**: Invest cash and in-game days to train your own soldiers in fighter jet flight (`ELITE_OP_JET_PILOT`). Rookie pilots carry real early failure risk, but graduates become a **permanent Standing Jet Crew** you can keep expanding AND scramble anytime as a **Jet Diversion (P-996 LAZER)**!
    - **Route B — Fly the P-996 LAZER Yourself**: Cheaper with a larger personal cut, flying directly against Mile Zero's live scrambled fighters & red-blipped base targets (tunable target count: `3 / 5 / 8 / All Base Jets`).
    - **High-Stakes Lazer Rule**: Losing your P-996 LAZER *during* Part 1 revokes ownership and requires redoing the Military Jet Heist (outside Part 1, your Lazer respawns normally in the Garage).
  - **Part 2 — "Senator Armstrong" Midair Private-Jet Kidnapping (Live Non-Delegatable Finale)**:
    - Multi-day preps (**VCIA Apron Clearance**, **Cabin Sticky Bomb & Chutes**, **Schedule & Terabyte Dirt Dossier**) plus optional **Pin Here (Scout)** for the VCIA Apron and Drop Zone.
    - **Full Live Midair Sequence**: Board your Garage Private Jet with Pilot Vega and two cabin crew (with optional *Skip Flight* & *Cabin / Outside Camera* toggle) -> pick up **Senator Armstrong** on the VCIA apron -> climb smoothly to `420 m` over the Drop Zone -> midair confrontation referencing the live flight recording & C. Leek's terabyte hard drive -> arm the audible/visual cabin sticky bomb as Armstrong panics -> crew pushes him out with a forced chute & bails -> press **DETONATE STICKY BOMB!** (or 16 s backup timer) to blow the empty jet midair -> parachute down to the Drop Zone as a terrified Armstrong surrenders and joins your **Skilled Associates**!
- **New Skilled Associate — Politician ("Senator Armstrong") on Clean-Money Payroll (`src/specialists.rs`, `src/properties.rs`, `src/heist.rs`, `src/lib.rs`)**:
  - `$50,000` clean weekly payroll keeping 4 endgame perks active:
    1. **6-Star Immunity**: Actively caps wanted heat at 5 stars so military-grade 6-star response is blocked!
    2. **International Syndicate Operations**: Unlocks high-stakes overseas jobs (`$95K–$150K` base) plus `+25%` payout and `+12%` odds across Syndicate ops.
    3. **Treasury & Customs Shield**: Slashes money-laundering fees by `-3%` (stacking with Front Businesses and The Accountant!).
    4. **No-Fly Interference**: Grants `+10%` High-Risk Op odds and `-35%` heist casualties!
  - **Betrayal & Pay-and-Re-Threaten Loop**: Missing payroll past grace causes Armstrong to flip, revoking perks and dropping instant 6-star heat. Restore all perks WITHOUT redoing Operation Skyfall via **Pay & Re-Threaten ($50K clean)** with a cold confrontation referencing the flight recording & C. Leek's terabyte hard drive!
- **Prison Break & Helicopter Playtest Fixes (`src/heist.rs`, `src/empire.rs`, `src/natives.rs`, `src/lib.rs`)**:
  - **Phase 1 SUV + Crew Always Arrives**: Fixed `SuvDropoff` silently skipping straight to `ChopperPickup` when ped models hadn't streamed yet; now waits for driver & strike-team models, guarantees `>= 2` armed strike soldiers, repositions a stuck SUV to a 22 m road spot after 14 s, and never advances crewless.
  - **Restored Smooth 3rd-Person Exterior Heli & Jet Orbit Camera**: Extended `update_heli_passenger_cam` beyond Garage deliveries to cover ALL NPC-piloted Syndicate aircraft (Prison Break extraction chopper, Yacht Sea Sparrow, and Operation Skyfall Private Jet).
  - **No-Fly Airspace Detours (VCIA & Mile Zero)**: Wired `heli_plan_no_fly_detours` into Prison Break flights so Pilot Vega automatically detours around VCIA and Mile Zero Air Station.
  - **Fast, Decisive Prison Yard Touchdown at Exact Scouted LZ + Grouped Parachute Fallback**: Updated `PRISON_YARD_LZ` to the scouted rotor-clear yard spot `(-5200.1, 1649.4, 22.7)` facing **South (`180°`)**, wired the Prison Break chopper into the 10 Hz critically-damped landing stabilizer (eliminating endless circling!), and added a 15 s tightly-grouped parachute drop fallback if obstructed.
  - **Captive Prisoner Map Blip**: Added a dedicated green map blip (`Captive Soldier (<name>)`) directly onto the captive Elite inside Leonida State Penitentiary.
- **Balanced Police Pursuit, Driver Pathing & Diversion Overhaul (`src/diversion.rs`, `src/specialists.rs`, `src/properties.rs`, `src/natives.rs`, `src/empire.rs`)**:
  - **Context-Smart Quick Diversion, Same-Lane Car & Open-Water Boat Spawns**: Removed synthetic `clear_wanted_level()` and `set_police_ignore_player(true)` from Crew Diversion so your diversion crew acts strictly as a real tactical distraction! Added **Quick Diversion (Auto-Match)** that automatically sends Aircraft/Jet, Open-Water Boat, or Same-Lane Car matching your current vehicle (with a manual override dropdown right underneath). Fixed Car Diversion to spawn ~30 m behind you on the **same lane & travel direction at pursuit speed**, and upgraded Boat Diversion with 12-point open-water clearance probing away from docks/shorelines plus heading-aligned forward launch!
  - **Police Helicopter LOS, Kovacs `3–4*` Threshold, `2/Day` Cap & Passive Toggle**: Expanded `has_police_los` to `240 m`, excluded vehicle hulls (`Hits::VEHICLES`) so police helicopters never self-occlude their own sightline down to you, and gated passive Safehouse Sanctuary wipes with `!has_police_los`. Sgt. Kovacs's passive misinformation now only shaves 1 star on `3–4*` strictly out of police/chopper LOS (never on `1–2*`, never on `5–6*`, max `1/pursuit`, max `2/day`, and toggleable **ON/OFF** in `Crew -> Specialists` & SYNDICATE OS!).
  - **Racecar / Escape Wheelman Overtaking & Speedboat Waypoint Following**: Removed `0x40000` (`TakeShortestPath`) and lowered excessive `aggressiveness` on `ROAD_DRIVING_RACE` / `ROAD_DRIVING_ESCAPE` so Rico and escape drivers cleanly overtake through open lanes instead of blindly ramming straight into slower cars. Upgraded `TASK_BOAT_MISSION` (`BOAT_DRIVING = 0xC0025`, `BOAT_FLAGS_GOTO = 7`), faster 5 s leg refresh, immediate re-ordering on waypoint move, and wider 450 m coastal water lookup so the Speedboat captain reliably tracks your active GPS waypoint!

## v0.7.1

- **Dirty Cop Event & Bribe Economy Overhaul (`src/specialists.rs`, `src/natives.rs`, `src/phone.rs`, `src/phone_ui.html`)**:
  - **Isolated Rural Back-Road Meetings**: Sgt. Kovacs now meets you out on isolated rural/back-road pull-offs across Leonida (*Keys Outskirts Highway Pull-Off*, *West Coast Smuggler Dirt Spur*, *North Leonida Winery Back-Road*, *Lake Leonida Outpost Spur*, *Wild Hog Airfield Back-Road*, *Big Day Rural Highway Pull-Off*) far from busy city & Key Lento streets.
  - **Guarded, Street-Real Dialogue + Second-Deal Lines**: Rewrote Kovacs's first-time greeting so he no longer calls you "boss" before you hire him; if he flips and you later re-hire him on another convoy incident, he delivers brand-new second-deal lines acknowledging the fallout.
  - **4-Man Hidden Ambush Squad Behind Cover + Instant 6-Star Betrayal**: Four tactical officers crouch in cover (`TASK_CROUCH`) 18–26 m behind roadside brush/trees while holding fire. Shooting/damaging Kovacs or his squad — or aiming aggressively at him for 2 seconds — triggers a threat line, an **instant 6-star wanted level**, and all 4 hidden cops popping out of cover opening fire immediately!
  - **Hefty Weekly Bribes (`$35K/wk`), Escalating Warnings & Betrayal Flip**: Keeping Kovacs loyal now requires paying a `$35,000` clean weekly envelope (from `Crew -> Specialists` or `Messages`), with escalating Day 5, Day 6, and Day 7 overdue warnings. Missing the deadline causes him to **flip on you** — revoking Clear Wanted immediately and dropping **instant 6-star heat** (re-hireable later via Convoy Hit with second-deal lines!).
  - **Balanced Passive Dispatch Assist (1x per Pursuit)**: Capped Sgt. Kovacs's passive bogus-sighting dispatch assist to **at most once per wanted pursuit** (only resetting after your wanted level returns to 0) so he shaves 1 star to help you slip away without effortlessly zeroing out an entire chase.
  - **Increasingly Expensive Clear Wanted Calls**: Clearing wanted stars now scales by star count (`$5K/star` base) AND escalates `+50%` per repeat call (up to `5x`, gently decaying by 1 step per quiet in-game day), with the exact live fee shown on the button before confirming.
- **Full Cinematic 5-Phase Prison Break Extraction (`src/heist.rs`, `src/empire.rs`, `src/lib.rs`, `src/phone.rs`, `src/phone_ui.html`)**:
  - **Zero Teleport — Real Multi-Phase Sequence**:
    1. **SUV Strike Team Drop-Off**: A gang-painted Luxury SUV rolls up to your location and drops off your armed strike team (sized strictly to leave an open cabin seat for the freed prisoner!), with the lead soldier carrying **two heavy firearms** (Carbine + Shotgun).
    2. **Automatic Extraction Chopper Arrival**: Pilot Vega automatically flies in and lands nearby; you and your strike squad board peacefully (`PED_CFG_NO_JACK`, zero pilot carjacking!).
    3. **Chopper Insertion to Leonida State Penitentiary**: Vega navigates directly to the prison compound and lands inside the yard (with an optional *Skip Flight* button during cruise).
    4. **Yard Rescue, Spare-Rifle Hand-Off & Fixed Prisoner Following**: Reaching your captive Elite triggers the strike soldier handing over their spare Carbine (equipping the freed prisoner immediately so they fight beside you!) and fixes the prisoner to actively sprint-follow you back to the chopper with fence-climb & gate-stuck recovery.
    5. **Escape, Debrief Dialogue & SUV Crew Pickup**: Board the chopper with the reserved seat, lose the cops, land safely for triumphant debrief dialogue, and watch a Syndicate SUV pull up to load the freed soldier and strike squad and drive them home!
- **Diversion Helicopter Forward-Aligned Pursuit & Anti-U-Turn Fix (`src/diversion.rs`, `src/natives.rs`)**:
  - Fixed the Aircraft Crew Diversion helicopter spawning facing backwards (radians vs. degrees bug) AND fixed the follow-up flight orders that made it U-turn away after spawning: now spawns slightly ahead & abeam along your flight heading with forward cruise velocity (`24 m/s`), refreshes pursuit orders every `1.0 s`, leads moving police choppers by `2.4 s` at `56 m/s` (`24 m` abeam), and flies forward along your pursuit corridor (`54 m/s`) instead of turning back toward stale points or distant ground cops!

## v0.7.0

- **Helicopter Diversion Mid-Air Spawn Fix (`src/diversion.rs` — Sea Sparrow & Tactical Chopper)**:
  - Fixed the critical mid-air helicopter diversion spawn where Sea Sparrows and Tactical Choppers could spawn with the engine off and crew outside (causing them to plummet and explode).
  - Implemented a 2-stage freeze-settle-verify airborne spawn pipeline: freezes the aircraft on spawn tick so GTA VI initializes ECS engine/seat components, then turns the engine ON (`instant = true`), seats and verifies pilot + gunners inside the cabin, issues `TASK_HELI_MISSION` before unfreezing, and guards the first 5 seconds of rotor spool-up so both Sea Sparrow and Tactical Chopper stay airborne and firing rifles/RPGs!
- **Smarter Managers — Idle Soldier Reserve (`src/lib.rs`, `src/phone.rs`, `src/phone_ui.html`)**:
  - Added a persisted **Idle Soldier Reserve** (`0..6`, default **`3`**) so Operations Managers always leave enough soldiers idle for Crew Diversions, backup, and manual ops instead of instantly draining every newly freed soldier onto background jobs. Configurable from `Managers -> Idle Soldier Reserve` and SYNDICATE OS `Crew`.
- **Faster, Aggressive Drivers & Escape Driving Style (`src/natives.rs`, `src/empire.rs`)**:
  - Wired GTA VI 1.0.2.1's verified `SET_DRIVER_RACING_MODIFIER` (`0xF15B_4D68_212A_50A5`) + `SET_DRIVER_AGGRESSIVENESS` + vehicle-class cruise/escape speed profiles (`Race car` / `Sports car` / `Hypercar` / `Sports bike` now rip at `44–56 m/s`, standard cars `28–48 m/s`).
  - Added `ROAD_DRIVING_ESCAPE` during active police chases (stripping StopBeforeVehicles / StopBeforePeds / AvoidPeds flags) so gang drivers plow aggressively through traffic and police lines instead of stopping and reversing!
- **Driver Reads the Room — Contextual Police-Chase Dialogue (`src/talk.rs`, `src/empire.rs`)**:
  - Suppressed casual driver favours, requests, and road banter whenever you have an active wanted level (`wanted > 0`).
  - Added tense, role-aware police-chase callouts across Cars, Helicopters, and Boats (plus a relief line when heat clears!).
- **Garage Motorcycles + Category Split (`src/empire.rs`, `src/lib.rs`, `src/phone.rs`, `src/phone_ui.html`)**:
  - Added 3 new Syndicate Garage motorcycles: **Dirt bike**, **Sports bike**, and **Highway bike**.
  - Organized the Syndicate Garage into clean categories (**Cars**, **Motorcycles**, **Boats**, **Aircraft**) in both the Classic Menu and SYNDICATE OS!
- **3D Phone Stability & Polish (`Cargo.toml`, `src/phone.rs`, `src/phone_ui.html`)**:
  - **Zero Vertical Jitter in Vehicles**: Pinned `viper` + `viper-rt` to `ccc29904` (single-pad arbitration + CEF inline-HTML hash reload), quantized `gangBases` distances to a 500 m grid in `phone.rs`, excluded `gangBases` from off-Ops DOM signatures, and extended ride banner TTL to `4.0 s` so moving cars never cause `#view` scroll bounce.
  - **Selection Stays in Place**: Activating any option in SYNDICATE OS now preserves focus position & scroll offset (by key, item ID, or clamped index) instead of jumping back to the top!
- **Mass Bail-Out ("Bail All Arrested" — 1/day)**:
  - Added a one-tap **Bail All Arrested** button at the top of `Crew Roster` (Classic Menu & SYNDICATE OS `Crew`) usable once per in-game day (draws from Clean Vault + Wallet, pays held Big Heist second-half cuts, and skips max-sec Prison Break captives).
- **Emergency Instant Launder Hard Daily Cap (`$50K/day`)**:
  - Fixed a bug allowing unlimited repeated uses of Emergency Instant Launder; strictly enforces a persisted `$50,000` clean / in-game day hard cap and shows remaining daily allowance in Classic Vault & SYNDICATE OS.
- **Custom Location Pinner, Exporter & Safehouse Scouting (`src/properties.rs`, `src/lib.rs`, `src/phone.rs`, `src/phone_ui.html`)**:
  - Updated Safehouse & HQ titles to display target Leonida region + quality tier (e.g. *Leonida Keys — Modest Stash House*, *Vice Beach — Mid-Tier Condo*, *Downtown Vice — Luxury Tower HQ*) for easy scouting.
  - Added 1-click **Pin to My Current Position** & **Reset Pin** for every Safehouse, HQ, and Front Business (usable even before buying!) plus **Export Coords -> `syndicate_locations.txt`** (`mods\viper-crime-syndicate\syndicate_locations.txt`) ready to copy-paste.
  - **Safehouse Break-In Alarm & Police Suppression**: Entering an owned Safehouse or HQ cleanly suppresses break-in alarm / trespass 1–2 star wanted spikes (while preserving real chases if you already had heat outside).
- **Debug Convenience**: Added **Reset Diversion Cooldown**, **Reset Daily Caps**, and **Export Coords** to Debug & SYNDICATE OS Comms.

## v0.6.9

- **Crew Diversion / Police Distraction Operation (`src/diversion.rs` — Aircraft, Car, Boat)**:
  - **Pin the Wanted Area While You Escape**: When wanted (`1–5` stars) with at least **3 Available soldiers**, call in a visible **Crew Diversion** once per in-game day from **SYNDICATE OS** (urgent quick-banner on `HQ` whenever you have 1–5 stars, plus full controls in `Ops`) or the Classic Menu (`Orders -> Crew Diversion`).
  - **Counts as an Operation & Fair Limits**: Locks 3 of your real named soldiers onto the job, awards `+15` Rep & increments completed operations when finished, tracks a persisted **once-per-in-game-day** cooldown (`syndicate.diversion`), and refuses **6-star federal heat** cleanly without wasting your daily charge!
  - **Three Visible Vehicle Modes (`Aircraft`, `Car`, `Boat`) with Rifle + RPG / Bazooka Fire**:
    - **Aircraft (Opposite Helicopter Pairing)**: Automatically dispatches a **Tactical Helicopter** (*SuperVolito / Volatus / Swift / Maverick*) if you are escaping in a **Sea Sparrow**, or a **Sea Sparrow** if you are in a normal chopper / car / boat / on foot! Pulls right alongside any pursuing police helicopter while gunners visibly fire assault rifles and **RPG / bazooka** rockets!
    - **Car (Roadside Ambush)**: Roars onto the road behind you in a gang-painted SUV/muscle car, cutting off pursuing patrol cruisers in a loud roadside firefight & RPG ambush.
    - **Boat (Harbor Gunboat)**: Verifies navigable water nearby first (so inland calls never burn your daily charge), then deploys an armed **Speeder 700 GT** crew firing rifles & RPGs at police boats, shoreline units, and choppers!
  - **IDA-Verified Wanted Search-Zone Pinning & Police Aggro Redirect**: Uses GTA VI 1.0.2.1's verified LAW natives (`Script_SetWantedFlag10`, `Wanted_SetSearchState(0)`, `PIN_WANTED_SEARCH_COORD`, `Script_SetWantedIgnoreCrimes`) to keep the wanted search area pinned at the diversion scene instead of tracking you, redirects nearby police officers & police choppers onto your distraction crew (with zero friendly fire against Jason/Lucia), lets you cleanly lose 1–5 stars once you pull clear, and always restores normal wanted state when finished!

## v0.6.8

- **Refined Dirty Money Economy, Laundering Scale & Weekly Payroll (`@deidarazika` Tuning)**:
  - **Mid-Size Reserve Bank Heist & Score**: Tuned **Leonida Reserve Bank Heist** to unlock at **12 soldiers & 5 completed ops** (`8` crew, `6` Vault Elites, `$60K / $75K / $50K` preps) with a **`$2,000,000` Dirty Cash** vault score (`+400` Rep) and immediate access to hire **The Accountant** (`$85K`) right after to start laundering the haul!
  - **Balanced Laundering Scale**:
    - **The Accountant (`Elena Vance`)**: **`$96,000–$120,000/day`** boss net (`$12K–$15K` per 3h cycle, `10%` base cut, `+50%` Front Business synergy).
    - **Front Businesses**: **`$20,000–$40,000/day`** base across 3-hour ticks (*Diner `$2.5K/3h = $20K/d`*, *Gas Station `$3K/3h = $24K/d`*, *Gym `$3.5K/3h = $28K/d`*, *Pawn Shop `$4K/3h = $32K/d`*, *Nightclub `$5K/3h = $40K/d`*, all boosted `+50%` with The Accountant!).
    - **The Vice Tower HQ**: Rebalanced to **`$48,000/day`** base (`$6K/3h`; `$72K/day` with The Accountant).
  - **Clean Money ONLY for Lifestyle Purchases**: **Safehouses** and **The Vice Tower HQ** (both catalog & Buy Current Location), as well as personal Wallet / BuckMe withdrawals, now require **CLEAN money only** (`Clean Vault -> BuckMe -> Wallet`). **Dirty Cash** continues to cover the illicit side: Garage, Armory, Heist Preps, Front Businesses, and Recruiting/Bribes.
  - **Two-Half Big Heist Crew Payouts (High-Risk Ops Only)**:
    - Each squad member's total cut is fixed at launch and displayed on their soldier page.
    - **First half** is paid up front in **Dirty Cash** at launch, with all money already spent on heist preps credited toward the advance so the boss never pays twice!
    - **Second half** is paid in **Dirty Cash** on victory in **one single named payout** (zero installments).
    - Any soldier **jailed** on a Big Heist keeps their unpaid second half held and receives it automatically in Dirty Cash once released or bailed out!
  - **Fallen Big Heist Soldier Choice (`Keep It` vs `Send to Family`)**:
    - When a soldier falls on a Big Heist, choose whether to **Keep** their unpaid second half (`-2` morale) or **Send to their Family** in Clean money (`+5` morale).
    - Family payouts sit in **`Owed`** and **auto-pay from Clean Vault** once Clean Vault holds a safe cushion (`>= owed + max($25K, 50% of owed)`), so it never drains you to `$0`!
  - **Weekly Combined Payroll, Skilled Associates Rehiring & Emergency 22% Wash**:
    - Crew (`$150/wk`), Managers (`$1,200/wk`), and hired Specialists (`$2,500/wk`) draw **once per in-game week** as **one combined Clean Vault bill** (single digest entry, zero per-person notification spam!).
    - **Sleep / Time-Skip Safe**: Sleeping absorbs skipped hours cleanly and a clock jump can never stack multiple missed weeks!
    - **Escalating Missed-Pay Consequences**: Week 1 = warning only -> Week 2 = morale drop (`-8`) -> Week 3+ = associate leaves AND is saved in **`Skilled Associates`** so you can **rehire** them later with full stats & experience!
    - **Emergency Instant Launder (`22%` fee)**: Wash up to `$50,000` clean on demand bypassing daily caps whenever you need urgent clean cash for payroll or a safehouse.
  - **Unified Money Panel (SYNDICATE OS + Classic Vault)**: One clean panel showing **Dirty**, **Clean**, **Laundered today vs limit**, **Owed (family payouts)** (+ inline Keep / Send to Family & Skilled Associates rehire controls), and **Next payroll** — with routine launder ticks logged cleanly to the Digest instead of toast spam. Backwards-compatible with `v0.6.7` saves!

## v0.6.7

- **Full Always-On Dirty Money Economy (No Disable Toggle)**:
  - **Every Gang Dollar Is Dirty**: Removed the optional Dirty Cash ON/OFF toggle from SYNDICATE OS, Classic Menu, and Launcher UI. All squad mission scores and heist payouts flow 100% into the **Dirty Vault**, never straight into your personal wallet.
  - **Strict Clean vs. Dirty Spending**: Dirty Cash spends directly on Syndicate operations (Garage vehicles & upgrades, Heist Preps, Front Businesses, Safehouses/Towers, Investments, Bribes). **ONLY Clean Laundered Cash** in your **Clean Vault** can be withdrawn into Jason/Lucia's actual GTA VI wallet / BuckMe bank account!
  - **Early-Game Gang Vault Laundering (`$10K / in-game day` Boss Net Cap)**:
    - **Manual Vault Laundering**: Launder Dirty Cash in the Syndicate Vault up to **`$10,000` boss net per in-game day** (resets every 24h game time, showing remaining daily allowance).
    - **Assign a Manager to Launder (`ManagerOrder::Laundering`)**: Delegate that same `$10,000/day` auto-laundering to an Operations Manager (`15%` cut, processed every 3 game hours) from the Vault or Manager Orders!
    - **Accountant Supersedes Manager**: The instant **The Accountant** is unlocked, any Manager laundering assignment is automatically cleared back to `Idle` and manager laundering is permanently disabled in favor of Elena Vance's operation.
  - **Early Unlock for The Accountant Heist (`Leonida Reserve Bank Heist`) + `+50%` Front Synergy**:
    - Moved the **Leonida Reserve Bank Heist** to the **first accessible early heist** (**4 soldiers & 2 wins**, 4 Vault Elites, affordable 12h–1d preps, `$350K` Dirty Cash + unlocks **Elena Vance** for `$85K` retainer).
    - **The Accountant (`Elena Vance`)** auto-launders up to **`$75,000/day`** base (up to `$120,000/day` with Fronts upgrades) on 3-hour cycles (`10%` base cut, dropping to `2%` floor with owned fronts) AND grants a **`+50%` Synergy Bonus** to every owned Front Business's 3-hour laundering batch!
  - **Expensive, High-Impact Front Businesses (3-Hour Cycles)**:
    - Rebalanced Front Business investments (*Diner `$450K` / `$24K/3h`*, *Gas Station `$600K` / `$32K/3h`*, *Gym `$750K` / `$40K/3h`*, *Pawn Shop `$950K` / `$52K/3h`*, *Nightclub `$1.8M` / `$110K/3h`*, *Vice Tower HQ `$5M` / `$160K/3h`*) — all boosted `+50%` when The Accountant is hired!
  - **Automatic Net-Cut Crew Settlement & Unpaid Payroll Consequences**:
    - Crew & manager cuts from completed ops accumulate in **`Owed Crew Cuts`** and are **settled FIRST automatically** whenever cash is laundered (manual, Manager, Accountant, or Front Businesses), so your daily/3h allowance is strictly **YOUR net clean cut**!
    - Hoarding dirty cash without laundering for **3+ in-game days** while crew cuts go unpaid triggers morale warnings (`-5`/day), and after **5+ unpaid days** idle soldiers/managers risk walking out until you launder and settle payroll.
  - **Refreshed Syndicate Vault UI**: Dedicated **Syndicate Vault** card on SYNDICATE OS `HQ` (and `Syndicate Vault` submenu on Classic Menu Row 0) showing Dirty Vault, Clean Vault, Owed Crew Cuts, daily allowance, active launderer, and one-tap Wash / Withdraw / Manager-Assign controls. Backwards-compatible with `v0.6.6` saves!

## v0.6.6

- **Empire Properties, Safehouses, The Vice Tower HQ & Front Businesses (`src/properties.rs`)**:
  - **Standalone + Coexistence with `viper-mods/mod-safehouses`**: Works 100% standalone with zero external dependencies, and automatically detects `viper_safehouses.toml` if `mod-safehouses` is installed so map blips never duplicate over overlapping houses.
  - **Purchasable Safehouses ($250K–$1.5M) & The Vice Tower HQ ($5,000,000 prestige sink)**:
    - Curated verified Leonida locations: *Watson Bay Stilt Hideout*, *Calder Beachfront Condo*, *North Vice Compound*, *Ocean View Suite 701* (with Lobby <-> Penthouse elevator travel), and **The Vice Tower HQ**.
    - Every owned Safehouse / Tower HQ grants: permanent map blip, **Zero-Heat Sanctuary** (auto-clears wanted level inside), **Sleep & Autosave (+8h, full heal & save)**, **Syndicate Armory** (Full Health, 2x Body Armor & full weapon ammo refill), **3-Slot Wardrobe** (save/wear outfits via `viper::appearance::Outfit`), **Clear Interior Stray NPCs**, and optional **Safehouse Guards** (up to 2 idle named syndicate soldiers standing watch outside).
    - **The Vice Tower HQ** adds a permanent **HQ Helipad** (*Spawn Vice Tower HQ Chopper* — player-owned, tracker-stripped luxury heli), `+$120K/3h` Dirty Cash laundering (`-3%` cut), `+$35K/12h` clean corporate revenue, and `+10` Morale!
  - **Purchasable Front Businesses + "Buy Current Location" Anywhere in Leonida**:
    - 5 curated Leonida storefronts PLUS **"Buy Current Location"** (claim up to 24 custom spots anywhere on the map as a Safehouse or any Front Business type!):
      - **Gas Station / Auto Shop** (`$350K`): **FREE Vehicle Repair & Wash** (both automatically when pulling in damaged/dirty AND on-demand + 1x Body Armor), `+$25K/3h` launder, `+$6.5K/12h` clean.
      - **Restaurant / Diner** (`$300K`): **FREE Full Health Hot Meal + `+3` Crew Morale**, `+$20K/3h` launder, `+$5.5K/12h` clean.
      - **Gym / Fight Club** (`$400K`): **FREE Workout (Full Heal + 10 min Infinite Stamina)** + **`15%` faster Elite training**, `+$28K/3h` launder, `+$7K/12h` clean.
      - **Pawn Shop / Surplus** (`$500K`): **FREE Full Ammo & 2x Body Armor** + **`15%` Syndicate Discount** on vehicle call-in fees & heist preps, `+$38K/3h` launder, `+$9K/12h` clean.
      - **Nightclub / VIP Lounge** (`$1.2M`): **FREE VIP Heal, `+4` Crew Morale & $25K Dirty Cash VIP Sweep**, `+$85K/3h` launder, `+$18K/12h` clean.
  - **Deep Dirty Cash Laundering & Revenue Loop**:
    - Every 3 game hours, owned Front Businesses & Vice Tower HQ automatically launder Dirty Cash into clean BuckMe/Safe funds (`12%` base cut, `-1%` per owned front, `-3%` for Vice Tower HQ, down to `3%` solo or **`2%` with The Accountant**!).
    - Every 12 game hours, all owned Front Businesses & Vice Tower HQ pay their combined legitimate clean revenue into BuckMe / Syndicate Safe.
  - **SYNDICATE OS 3D Phone UI + Classic Menu + Backwards-Compatible Save**:
    - Instant **On-Site Property Card** on `HQ` when visiting any owned property (`E` / D-Pad Right on-site interact, Photo-Mode safe!), collapsible **Real Estate & Fronts** drawer in `HQ`, and a full **Properties & Fronts** Classic Menu page. Persisted cleanly under `syndicate.properties` (100% backwards-compatible with `v0.6.5` saves).

## v0.6.5

- **Calder CB69 Superyacht Living Overhaul**:
  - **Lower / Aft / Bow Deck Spawning (ZERO Roof Spawning)**: Replaced the high `+12 m` flybridge-hitting raycast with roof-guarded multi-zone deck probes (`YACHT_MAX_LOWER_DECK_DZ` / `YACHT_MAX_HELM_DZ`). Up to **10 idle named soldiers** now lounge across the aft deck, port/starboard walkways, and bow sun deck, **3 nightclub/bikini dancers** celebrate on the lower aft party deck, **Capt. Briggs** stands visibly at the helm/bridge, and Boat Armory stations & player Travel/Spawn drop cleanly onto the open aft deck!
  - **Lively Yacht Party Animations**: Added verified GTA VI `DOES_ANIM_DICT_EXIST` / `REQUEST_ANIM_DICT` / `HAS_ANIM_DICT_LOADED` / `PLAY_ENTITY_SCRIPTED_ANIM` playback so dancers dance and soldiers drink, smoke, cheer, clap, and celebrate across the deck instead of standing idle.
  - **Real Captain-Piloted Yacht Sailing**: Ordering a relocation while the CB69 is spawned unfreezes the superyacht, puts Capt. Briggs at the wheel (`Seat::Driver`), and sails the Calder CB69 across open water via `TASK_BOAT_MISSION` while the Speedboat, Jet Ski, and Sea Sparrow escort alongside and deck crew stay safely aboard! Instant teleporting is now reserved strictly for **Skip Transit** (or remote relocation when far away).
  - **Real Selectable Yacht Deck Radio**: Wired GTA VI's verified vehicle radio natives (`SET_VEH_RADIO_ENABLED`, `SET_VEH_RADIO_LOUD` exterior speakers, `TURN_VEHICLE_RADIO_ON`/`OFF`, `SET_VEH_RADIO_STATION_HASH`) plus a live **Radio Station Picker** in SYNDICATE OS and the classic Yacht menu.
  - **Real Wearable GTA VI Scuba Gear**: Added live GTA VI clothing-catalog scuba discovery (`src/scuba.rs`) via `viper::appearance::Outfit`, equipping real scuba wetsuit/tank/goggles/flippers matched to Jason or Lucia (with full underwater air & drowning protection) and cleanly restoring your exact prior outfit when stowed!
- **Speedboat -> `Speeder 700 GT`**:
  - Prioritized **`Speeder 700 GT`** first for both the Garage Speedboat and the Yacht Speedboat / Beach Shuttle.
- **Owned `P-996 LAZER` Jet Always Enterable + Tracker-Stripped**:
  - Applied GTA VI's IDA-verified tracker strip (`SET_ENTITY_CAN_BE_STOLEN(false)` + `CLEAR_IMMOBILISER_B(false)`) and door unlock at spawn-settle, and wired direct cockpit boarding (`Triangle/Y/F` within `8.5 m`) into `poll_boat_boarding` so even closed-canopy Lazer spawns seat Jason/Lucia cleanly into `Seat::Driver` with `0` wanted stars!
- **Previous Driver/Pilot Auto-Departs When You Board Another Vehicle**:
  - Boarding any different vehicle (e.g., hopping off your Sea Sparrow onto a Speedboat) now immediately lets the previous waiting pilot/driver/captain depart cleanly (choppers spool up and climb away via `heli_fly`, cars drive off, boats pull away) so nobody backs into a parked aircraft.

## v0.6.4

- **High-Profile Op: Leonida Reserve Bank Heist + Specialist #4 (The Accountant)**:
  - Unlocks at 35 soldiers & 18 successful ops (or via Debug *Unlock High-Risk Ops*), featuring its own interactive Manager SUV cruising briefing (tailored for Jason & Lucia), multi-day prep chain (*Vault Blueprints & Thermal Drill*, *12 Vault-Breach Elite Soldiers* with persistent `ELITE_OP_BANK` specialty mentoring, and *Armored Getaway & Traffic Blackout*), 16-soldier execution, and a **$3.2M** vault score!
  - Added optional **Dirty Cash Economy** (toggleable `On / Off` in Settings & SYNDICATE OS): existing Clean Safe money is never locked out, Dirty Cash spends directly on all gang gear/investments/garage calls OR can be laundered clean into BuckMe/Safe (`15%` manual cut).
  - Completing the Bank Heist unlocks **The Accountant (`Elena Vance`)** (100% hidden until unlocked, delivering an urgent intro text in `Crew -> Messages`!). Hiring her automatically launders Dirty Gang Cash on a steady 3h schedule at just a **5% cut** straight into BuckMe/Safe (batch scales with Front Businesses) PLUS generates passive clean Front income every 12h.
- **Scripted Event: Prison Break Heist + Specialist #5 (The Lawyer)**:
  - Veteran Elite soldiers (`>= 3` ops completed) now carry a chance of getting arrested and locked in max-security at **Leonida State Penitentiary** with no cash bail (also triggerable anytime via Debug -> *Trigger Elite Prison Arrest*), firing an urgent SMS in `Crew -> Messages`!
  - Rescue them via the **Prison Break Heist** (Heli Extraction Rig + Guard Shift Intel preps, **+15% inside bonus from Sgt. Kovacs / Dirty Cop** on payroll!): deploy an 8-soldier helicopter strike crew OR **Lead the Live Chopper Drop-In** right at Leonida State Penitentiary (`-5155, 1690`), link up with your captive Elite in the yard, and extract `> 220 m` clear!
  - Completing a Prison Break unlocks **The Lawyer (`Saul "Slick" Mercer`)** (100% hidden until unlocked!). Hiring him **automatically bails out jailed soldiers**, **slashes bail bills by 50%** (stacks with Family Fund), and **cuts player busted cash losses by 60%**!
- **Backwards-Compatible Persistence & Zero Spoilers**:
  - All new save keys (`syndicate.dirty_cash`, `syndicate.dirty_cash_mode`, extended `syndicate.heist` & `syndicate.specialists`) preserve full backwards compatibility with `v0.6.3` saves, and both new Specialists remain 100% hidden in `Crew -> Specialists` and the classic menu until earned.

## v0.6.3

- **Photo Mode & Pause Menu Input Guard**:
  - Added a 5-layer gameplay-input guard (`GameplayPadOfPed` vs `PAD_ONE` for GTA VI Photo Studio / Pause Menu / Map, `cameras_rendering` for VIper Photo Mode / script cameras, `cutscene_active`, `any_menu_blocking`, and `is_phone_rendering`) across passenger boarding (`poll_boat_boarding`), ride prompts (`favours::poll_pad`), and the controller menu chord (`poll_pad_menu_hotkey`), draining latched buttons so pressing **Triangle/Y** to hide UI in Photo Mode never puts Jason/Lucia into a nearby helicopter or car!

## v0.6.2

- **Escort Soldiers Parachute Safely from Helicopters**:
  - Added IDA-verified `TASK_PARACHUTE` (`0x6811_7E54_2D0E_3AC3`), proactive `chute::give` pack equipping while riding airborne (`> 12 m AGL`), airborne `leave_vehicle_with(0x10)`, and a unified airborne parachute deploy step shared by `tick_backup` and `follow_boss_out` (zero interrupted canopies, 600 ms rotor clearance, 2.5 s retries, no 18 s timeout cutting off mid-fall deployments).
- **Soldiers Climb / Vault Fences & Never Get Stranded**:
  - Added IDA-verified `TASK_CLIMB` (`0x677C_E296_6F2D_EA9E`) when a following soldier stalls `< 1.2 m` over `2.0 s`, plus a `6.5 s` tall-wall / locked-gate fallback warp cleanly behind the boss.
- **Helicopter Mid-Flight Waypoint Retargeting**:
  - Moving your pause-map waypoint mid-flight (including during bail-out climb/jump) clears stale landing/mission tasks in seat, announces *"Course updated to your new waypoint."*, skips vertical takeoff climb when already `>= 10 m AGL`, and immediately banks onto the new course.
- **Dismissed Soldiers (`U` / Send Home) Stay Loyal**:
  - Removed `stop_calm` on dismissed street backup and released led-job escorts; soldiers now keep companion loyalty + calm flags, holster their weapon via GTA VI's 7-arg `SET_CURRENT_PED_WEAPON(WEAPON_UNARMED)`, and remain guarded for 180 s in `recent_friendly_peds` so they never shoot the boss.
- **Zero-Spoiler High-Profile Specialists & Crew Inbox**:
  - Folded **Messages** and unlocked **Specialists** cleanly into the **Crew** tab (clean 6-tab bar with unread badge on `Crew`, prominent **Inbox / Messages** button at the top of `Crew`, and automatic jump straight into Messages when an urgent text arrives).
  - Unmet/locked specialists stay completely hidden until actually unlocked or triggered (zero spoilers!). Existing saves that already own the Yacht or Military Jet automatically unlock **Leek (C. Leek — Hacker)** and **Viktor (The Soviet Connection)** on load while keeping the emergent Dirty Cop hidden until the incident fires.

## v0.6.1

- **Plane & Vehicle Anti-Theft Tracker Fix (IDA-Verified)**:
  - Added GTA VI `SET_ENTITY_CAN_BE_STOLEN(veh, false)` (`0x61DEA2C9_752A9062`, setting `Comp30 + 0xE0` bit 2 `0x04` so the GPS anti-theft tracker and theft wanted gatekeeper never arm) and `CLEAR_IMMOBILISER_B(veh, false)` (`0xEF71_85CF_3B34_C7C6`) to every owned syndicate vehicle at spawn-settle, boarding, and 1 Hz steady state.
  - Added a persistent bounded `owned_vehicles` list (cap 24, pruned only when the vehicle entity is deleted) across all Garage cars/boats/helis/planes, Manager SUV, P-996 LAZER, and Calder CB69 convoy fleet so `is_owned_syndicate_vehicle` and the 1 Hz tracker strip never stop working after `tick_deliveries` hands a plane or car over to the boss.
- **3D Phone UI Responsiveness & Zero Stock-Phone Flash**:
  - Updated pinned VIper SDK runtime so 3D phone D-Pad Up/Down navigation polls at 30 Hz pre-gate with zero missed presses, and `OVERRIDE_ACTIVE` / 900 ms hysteresis / bounded spinlock eliminate the ~1 s stock-phone flash.

## v0.6.0

Ideas & playtesting: deidara zika.

- **P0 Fix — Two-Seater Cars & Sea Sparrow Peaceful Passenger Boarding (IDA-Verified Engine Fix)**:
  - Sets GTA VI's native `PedConfigFlag(3)` (`CantBeDraggedOut`) on every syndicate driver and pilot
    (Sea Sparrow, two-seat sports cars, SuperVolito, Manager SUV, boats, planes), killing both
    on-foot carjacking AND the in-vehicle **Circle / B** "shove pilot off" prompt at the engine level
    (cleared only when intentionally taking the wheel).
  - Locks `PedConfigFlag(80)` (`PreventAutoShuffleToDriversSeat`) and `PedConfigFlag(757)`
    (`DisableSeatShuffle`) on the player while riding as a passenger in any occupied syndicate vehicle
    and resets both flags cleanly on exit, takeover, or mod unload.
  - Removed the counterproductive door-lock hack on open-cockpit helicopters, added automatic 120 ms
    retry on `NotReady` passenger seating, and checked `INPUT_ENTER` prior to disabling so Steam Input
    and DualSense bindings never miss a press.
- **P0 Fix — Friendly-Fire & Crew Turning Hostile**:
  - Surviving led-mission crew keep `keep_calm` active after a raid ends and stay tracked by the
    upgraded **100 ms** loyalty guard (`recent_friendly_peds` for 120 s) with bidirectional `Companion`
    relationship, and `run_scene` never falls back to `fight_nearby` once the last defender falls.
  - Added **Defuse / Stand Down Crew** in Backup menu and SYNDICATE OS Crew tab (works immediately
    even while holding grenades or weapons — no empty-handed L2 needed).
- **Distinct Speaker Speech-Bubble Colors**:
  - Registered 5 distinct `viper::speech` styles with unique colors and icons: **Jason** (sky blue ★),
    **Lucia** (rose crimson ♥), **Crew / Soldiers** (gang color / emerald ●), **Managers** (amber
    gold ♦), and **Specialists** (electric violet ♠).
- **Complete Leonida Gang Base Locations Catalog**:
  - Expanded gang recognition to all 36 verified GTA VI gang, guard, boss, and compound ped models
    and added 27 curated Leonida gang base locations across all 9 factions (Kingfishers, Polilla
    Negra, Cash City, Final Chapter MC, Guardia, Kolt & Associates, San4San, M7 Mara, FAP) with a
    generous **280 m** waypoint match radius plus one-tap **Known Gang Bases** browsing in both
    Dispatch menu and SYNDICATE OS (`Ops` tab).
- **Superyacht Overhaul — Calder CB69 Living Yacht, Boat Armory & Fleet Convoy**:
  - Upgraded the owned yacht to prioritize the **Calder CB69** superyacht (with persisted custom
    anchorage and **Spawn on Yacht**).
  - Populated the deck with up to 4 idle named soldiers, 3 nightclub dancers, and the **Yacht Captain**
    plus a moored **Fleet Convoy** (Sea Sparrow + Speedboat + Jet Ski).
  - Added toggleable **Yacht Deck Radio**, **Scuba Gear** (`SET_PED_MAX_TIME_UNDERWATER` + drowning
    protection), customizable **Boat Armory** (**2 Big Arms + 1 Small Arm** by category), **Remote
    Yacht Relocation** (beach waypoints auto-offset offshore + launch **Beach Auto-Pickup**),
    **Soldier Shore Shuttle** for dispatched deck crew, and **Skip Trip** for yacht transit & yacht
    rides.
- **SYNDICATE OS `Msgs` Inbox Tab & First 3 High-Profile Specialists**:
  - Added a real-time encrypted **`Msgs` tab** with live unread badge, color-coded senders, and inline
    action buttons.
  - Added 3 persistent High-Profile Specialists:
    1. **The Hacker (Zero)** — unlocked on Yacht Heist win (`$250K` retainer): **-35% heist prep times**
       and **+10% payouts** on all regular & high-risk ops.
    2. **The Soviet Connection (Viktor)** — unlocked on Jet Heist win (`$350K` retainer): drills Elite
       squads **40% faster & 35% cheaper** and grants **+8% heist odds / +5% regular op odds**.
    3. **The Dirty Cop on Payroll (Sgt. Kovacs)** — 18% chance on Armored Convoy Hits (+ Debug trigger
       `Trigger Dirty Cop Incident`): panicked soldier SMS -> roadside police cruiser encounter ->
       pay `$150K` hush money for **Clear Wanted Call** (`$5K`, up to 6 stars, requires zero police
       direct line-of-sight), passive **Police Misinformation**, and **+15% Prison Break bonus**!

## v0.5.9

Ideas & playtesting: deidara zika.

- **All Gang/Syndicate Vehicles Count as Player-Owned (Tracker-Stripped + Usable Trunk)**:
  - Every spawned/garage syndicate vehicle (including the Race Car, Luxury SUV, Sea Sparrow, and
    P-996 LAZER) now receives full personal-vehicle ownership flags (`SET_VEHICLE_HAS_BEEN_OWNED_BY_PLAYER`,
    `SET_VEHICLE_IS_CONSIDERED_BY_PLAYER`, `SET_VEHICLE_CAN_SAVE_IN_GARAGE`, `SET_VEHICLE_IS_STOLEN(false)`,
    `SET_VEHICLE_INFLUENCES_WANTED_LEVEL(false)`, alarm & immobilizer cleared) and keeps those flags
    enforced continuously while driving or standing beside the parked trunk so police trackers never
    broadcast your position and trunks stay usable.
- **Zero Crime Syndicate Notifications During Cutscenes**:
  - Added `g.cutscene_active()` gating across Crime Syndicate notifications, help texts, subtitles,
    and speech bubbles. Important completions (heist preps, payouts, fund updates) are deferred cleanly
    and delivered once the cutscene finishes.
- **Configurable Hint Notifications (`Always` / `Occasional` / `Never`)**:
  - Added a persisted **Hint Notifications** setting (default **Occasional**: shows control hints twice
    for new players, then at most once every 15 minutes — no more ride-hint spam on every drive!).
  - Configurable in the Classic Mod Menu (`Settings -> Hint notifications`), 3D Phone UI (`SYNDICATE OS -> Comms`),
    and the Launcher HTML UI (`mods/viper_crime_syndicate.toml` -> `mod.hint_notifications`).
- **Fixed Multi-Chunk Speech Bubble vs Subtitle Sync + Zero Lost Words**:
  - Rebuilt speech chunking (`BUBBLE_MAX_CHARS = 58`) so `viper::speech` never truncates long bubbles
    with `"…"` and no punctuation or words are ever dropped.
  - Both `SayOpts::secs(...)` and `g.subtitle(...)` now receive the exact same per-chunk reading duration
    with `Mode::Bubble` when subtitles are active, holding the queue for `dur + 550 ms` so bubbles and
    subtitles advance in strict 1:1 lockstep.
- **Realistic Multi-Day Heist Prep + Persistent Specialty-Trained Elite Soldiers**:
  - Training and intel/bribe prep steps now take realistic multi-day durations (2–4 in-game days, with
    live countdowns in both the menu and SYNDICATE OS; Speedboat/Sea Heli purchase stays instant, and
    `Debug -> Finish Running Jobs Now` finishes active preps for testing).
  - High-Risk Op training now tracks the exact 12 specialty-trained **Elite Soldiers** (`YACHT` / `JET`
    badges in SYNDICATE OS). Surviving Elites never need retraining for the same heist type (though a
    new heist type requires its own training), carry real KIA risk on high-risk ops, and mentor replacement
    recruits **35% faster & 30% cheaper** — with training cost scaling proportionally to the exact number
    of soldiers needing training!
- **Squad-Assigned Managers (`6` Squads of 16 + `7th` Recruitment Manager = 7 Max)**:
  - Operations Managers now cap at **7** (`s+1`: 6 squad managers for *Alpha–Foxtrot* + 1 Recruitment manager).
  - Below max capacity, assign each manager 1:1 to a specific squad via **Managers -> [Manager] -> Assigned Squad**
    or the **Squad** button in SYNDICATE OS; at 7 managers, *Alpha–Foxtrot* auto-assign to managers 1–6 and
    manager 7 auto-assigns to Recruitment.
  - Each squad manager commands their full 16-soldier squad and dispatches **multiple simultaneous operations**
    (e.g. 4 ops x 4 soldiers on tough convoys, or up to 16 solo ops for elite veterans), smartly sizing
    each strike team to minimize losses and maximize gains!

## v0.5.8

Ideas & playtesting: deidara zika.

- **Driver/Pilot Request Payment Chain (`Wallet -> BuckMe Bank -> Gang Vault -> Frustrated Refusal`)**:
  - Accepting a driver or pilot's crew request now deducts strictly in order: **(1) Player Wallet cash**,
    then **(2) BuckMe Bank**, then **(3) Gang Vault (`Safe`)** — showing the exact payment breakdown.
  - If all three accounts together can't cover the request, nothing is deducted and the driver delivers
    a frustrated spoken refusal line about not having enough money!
- **Cancel Driver Dialogue When Removed or > 30 m Away**:
  - Driver/pilot ride banter, stories, and multi-chunk speech bubbles now track the driver's vehicle
    and distance (`<= 30 m`). If a driver is dismissed, shoved out, dies, or falls > 30 m behind,
    all remaining queued dialogue for that driver is cancelled immediately.
- **Holding Triangle / Y to Take Over Vehicle Properly Dismisses Driver**:
  - Holding `Triangle / Y` (or using `Take the Wheel`) now permanently dismisses the driver out of
    active-driver state, clears their vehicle ownership handle, cancels pending dialogue, releases
    calm-lock, and tasks them to step out and walk cleanly away so they NEVER climb back into the
    driver's seat.
- **Dedicated Recurring Named "Pequod"-Style Drivers & Pilots per Vehicle Class**:
  - Every vehicle category now summons the same familiar recurring specialist in a fitting GTA VI
    ped model: **Vega** (aviation pilot — choppers, Sea Sparrow & planes), **Rico** (Liberty City
    street racer — sports, hypercar & race car), **Marco** (private suited chauffeur — Luxury SUV &
    Manager Briefing SUV), **Morales** (mariner/captain — speedboat), and **Carmen** (gearhead
    mechanic — off-road pickup & muscle car).
- **Expanded Driver Banter, Multi-Part Stories & 10 Varied Request Types**:
  - Added signature multi-part stories and banter for every specialist, plus 4 brand-new crew request
    types (`GarageDebt`, `TrackEntry`, `HarborSlip`, and `FamilyBusiness`) with tailored Jason &
    Lucia dialogue replies.
- **SYNDICATE OS Crew Tab — Collapsible Managers & Squad Dropdowns**:
  - Added collapsible `▸ / ▾` dropdowns in the 3D Phone's **Crew** tab for **Managers** AND divided
    all up to 96 soldiers into clean collapsible **Squad** dropdowns (*Alpha Squad* through
    *Foxtrot Squad*, 16 soldiers each) with live availability counts.

## v0.5.7

Ideas & playtesting: deidara zika.

- **Coordinated Multi-Chunk Speech Bubbles (Zero Cutoff / Zero Talking Over Each Other)**:
  - Long speech lines (`> 74` chars) are now automatically split at clean sentence/clause/word
    boundaries into sequential readable bubbles with per-chunk reading time (`3.0-6.2 s`).
  - A coordinated speech queue holds the floor until every chunk of the current NPC's line
    finishes so other NPCs (like the second manager in the Luxury SUV) never talk over or get ahead
    of the current speaker.
- **Manager SUV Briefing Final Phone Call-to-Action**:
  - After laying out the heist steps, crew risk, and payout, one of the managers finishes with a
    clear call-to-action telling you to open `SYNDICATE OS` on your phone (`Heists` tab) to give
    the order whenever you're ready.
- **Bulletproof 2-Seater & Sea Sparrow Peaceful Passenger Boarding**:
  - Removed the button-release / hold-to-steal delay on 2-seat cars and the Sea Sparrow: pressing
    `Triangle / Y / F` now boards `Seat::Passenger(0)` **immediately on the first press edge**
    while `INPUT_ENTER` is disabled every tick (and `Take the Wheel` remains cleanly in the phone /
    Garage menu).
  - Fixed a root-cause bug where stopping a driver/pilot on arrival called immediate task clearing
    (`CLEAR_PED_TASKS_IMMEDIATELY`), which ejected seated drivers/pilots out of their vehicles;
    seated task cancellation now uses non-immediate `CLEAR_PED_TASKS_EX` so pilots and drivers stay
    planted in `Seat::Driver`.
  - Kept the stray `TaskKind::ENTER_VEHICLE` interceptor active on every tick AND added an
    unconditional per-tick pilot/driver rescue safety net: if GTA VI ever slips a native entry into
    `Seat::Driver` on a piloted syndicate 2-seater or Sea Sparrow, it immediately restores the
    pilot to `Seat::Driver` and seats Lucia/Jason cleanly in `Seat::Passenger(0)`.

## v0.5.6

Ideas & playtesting: deidara zika.

- **3D Phone Vehicle-Exit Protection (`viper` `b7c4b7f0`)**:
  - Updated to `viper` `b7c4b7f0`, which keeps `INPUT_VEH_EXIT` & `INPUT_ENTER` suppressed while
    the 3D phone is open (and for 650 ms after pressing Triangle/Y) so toggling between
    `SYNDICATE OS` and the Stock GTA Phone inside a car or helicopter never makes you bail out!
- **Rock-Solid Peaceful Passenger Boarding on 2-Seat Cars, Sea Sparrow & Manager SUV**:
  - Uses persistent vehicle door locking (`SET_VEHICLE_DOORS_LOCKED(2)`) while you stand on foot
    beside any occupied syndicate vehicle (eliminating the frame-gap race where GTA VI started a
    carjacking animation between mod ticks!), then unlocks (`1`) and seats Lucia/Jason directly
    into `Seat::Passenger(0)` (on 2-seaters & Sea Sparrow) or `Seat::Passenger(2)` (on Manager SUV)
    on tap while keeping the pilot/driver 100% undisturbed in `Seat::Driver`.
- **Vertical-Aware Live Player Tracking, Immediate Stop & `"Pulled up for you, boss."`**:
  - Approaching syndicate cars and the Manager SUV continuously retarget your live position every
    `1.5 s` and require BOTH horizontal distance `<= 18 m` AND `|dz| <= 4.0 m` (so bridges &
    overpasses never trigger a false stop), immediately braking to `0` at 10 Hz and saying
    `"Pulled up for you, boss."` right beside you.
- **Zero-Orbit Direct Helicopter Landings**:
  - Expanded direct landing capture to `55 m` and engaged 10 Hz radial-braking + direct descent
    immediately upon arrival overhead (killing holding-orbit tangential velocity), so choppers
    fly straight to the waypoint, pick a clear landing zone once, slow down, and land directly
    without minutes of circling or swaying.
- **Full Multi-Line Manager SUV Heist Briefing**:
  - Managers in the Luxury SUV now automatically deliver the complete 6-line spoken heist briefing
    (target, required preps, approach choices, crew/risk, payout & reward, and how to launch) via
    both speech bubbles and subtitles every 6 s while cruising, alongside interactive reply choices.

## v0.5.5

Ideas & playtesting: deidara zika.

- **Circle / B Directly Closes 3D Phone + Single-Step L1 / R1 Tab Switching (`viper` `d2748916`)**:
  - Updated to `viper` `d2748916` removing both `disable_all_for(0)` calls from the 3D phone
    runtime (which previously blacked out Circle / B / Backspace / Escape for 500 ms!) and adding
    `INPUT_FRONTEND_RRIGHT` to `PHONE_ALLOWED_CONTROLS`, so Circle / B closes `SYNDICATE OS`
    natively back to gameplay on the very first tap.
  - Removed duplicate `{"type":"tab"}` messaging on both framework and `phone_ui.html` sides so
    `L1 / R1` (`LB / RB` / `Q / E`) switches cleanly by exactly 1 tab per press instead of
    skipping 2 tabs.

## v0.5.4

Ideas & playtesting: deidara zika.

- **True Native Circle / B / Backspace / Right-Click 3D Phone Close (`viper` `1d5001d0`)**:
  - Updated to `viper` `1d5001d0` which removes `disable_all_for` from the 3D phone path and leaves
    all 5 game cancel controls (`INPUT_CELLPHONE_CANCEL`, `INPUT_PHONE_CANCEL`,
    `INPUT_GAME_MENU_CANCEL`, `INPUT_FRONTEND_CANCEL`, `INPUT_SCRIPT_RRIGHT`) plus movement/camera
    sticks 100% untouched on every frame so Circle / B / Backspace / Right-Click closes `SYNDICATE OS`
    directly back to gameplay on the very first tap!
- **Guaranteed Linear 1D `viper-nav` Scrolling Across All 6 Tabs**:
  - Switched `SYNDICATE OS`'s `viper-nav` handler to a strict linear 1D focus list with centered
    scroll math (`scrollTop` + `scrollIntoView({ block: 'center', behavior: 'instant' })`) so D-Pad
    Up/Down visits every single Garage vehicle and every HQ Investment cleanly all the way to the
    very bottom of every tab.
  - Tip: update to **VIper Launcher v0.3.6+** so updated mod DLLs apply cleanly on launch.

## v0.5.3

Ideas & playtesting: deidara zika.

- **3D Phone UI Zero-Flicker Navigation, Full Tab Scrolling & HQ Investments**:
  - Added a direct `viper-nav` navigation handler inside `SYNDICATE OS` (`phone_ui.html`) that
    guarantees **exactly one** `.focused` button at all times, removes phantom `:hover` yellow
    outlines left behind by synthetic clicks, suppresses the blue CEF bridge outline clash, and
    stops 1-minute game-clock ticks from rebuilding the tab DOM (header updates in-place -> zero
    yellow outline flickering!).
  - Row-aware D-Pad Up/Down & Left/Right navigation steps cleanly from HQ Quick Actions straight
    into **every HQ Investment** and scrolls smoothly all the way to the very bottom item on all 6
    tabs (including every vehicle in **Garage**).
- **Removed Helicopter Teleport-to-Ground + Sea Sparrow Open-Water Landing**:
  - Removed the `set_position` ground-teleport fallback for helicopters so a helicopter never
    teleports onto a highway/road and gets destroyed; if a pickup spot stalls, the pilot smoothly
    relocates to a fresh clear landing zone and descends cleanly via velocity damping.
  - Amphibious **Sea Sparrow** now prefers **open water** whenever open ocean/bay water is nearby
    (checking open sky so it never lands under a bridge deck or on a highway bridge, and properly
    recognizing open-water floatation as landed!).
- **Easy "Pull Over & Stop" Passenger Control (`X / Square / Space` + 3D Phone Button)**:
  - While riding as a passenger in any chauffeured car, boat, chopper, or the Manager Luxury SUV,
    a crisp **`Pull over & stop`** prompt (`Square` PlayStation / `X` Xbox / `Space` Keyboard) and
    a top **`Pull Over & Stop`** button in `SYNDICATE OS` immediately tell the driver/pilot to
    brake smoothly to a complete halt (or set down the chopper) so Lucia/Jason can step out cleanly
    instead of jumping from a moving vehicle.
- **2-Seat & 4-Seat Passenger Boarding Expanded & Verified**:
  - Expanded per-frame `INPUT_ENTER` lockout radius (`9.5 m` cars/SUVs, `12.5 m` helis) and added
    a clear passenger-boarding prompt across all occupied syndicate rides (2-seat sports/hypercars,
    2-seat Sea Sparrow, and 4-seat Manager Luxury SUV).

## v0.5.2

Ideas & playtesting: deidara zika.

- **3D Phone UI Direct Close (`Circle / B / Backspace / Escape`)**:
  - Updated to latest VIper framework (`1113d59b`) so pressing Circle / B / Backspace / Escape /
    Right-Click directly closes the 3D `SYNDICATE OS` phone straight back to gameplay on the first
    tap without needing to switch to the stock phone first.
- **3D Phone UI Full Tab Scrolling & Bigger Readable Fonts**:
  - Fixed D-Pad Down getting trapped on the bottom tab bar instead of scrolling down through tall
    tabs like **Garage** (added `tabindex="-1"` to bottom tab buttons so spatial D-Pad navigation
    stays inside the active tab, plus explicit scroll-into-view math so you can scroll smoothly to
    the very last vehicle/item in every tab).
  - Eliminated 500 ms state-push DOM churn by skipping unchanged state payloads on both Rust and JS
    sides and preserving focus + scroll position whenever live state updates arrive.
  - Increased font sizes ~25-35% across `SYNDICATE OS` (`18.5-19px` buttons, `14.5-16px` labels &
    badges, higher-contrast muted text) for crisp in-hand 3D readability.
- **Manager SUV & Called-In Cars Never Drive Away Or Pass Straight By**:
  - `car_start` now prefers road nodes whose lane already faces toward the player (or aligns the
    spawned vehicle facing toward the player, never away down a one-way avenue).
  - Pickup driving now uses shortest-path / wrong-way-allowed flags (`ROAD_DRIVING_PICKUP`) so
    drivers turn directly toward you instead of looping 500 m around a block.
  - Added a live **wrong-way & stall watchdog** on both the Manager Luxury SUV and called-in cars:
    drifting `> 12 m` farther away or stalling `> 5 s` immediately switches to direct drive toward
    your live position (and if it somehow wandered `> 140 m` off, cleanly repositions `~45 m` ahead
    facing you).
  - Added **10 Hz deterministic active braking** as soon as an approaching car or Manager SUV comes
    within `<= 22 m` of your live position: immediately clears the drive task and smoothly damps
    speed to `0` over ~0.5 s so the driver pulls to a dead stop right beside you instead of rolling
    past.
- **Per-Frame `INPUT_ENTER` Lockout for Manager SUV & Occupied Syndicate Vehicles**:
  - Whenever you stand on foot beside the Manager Luxury SUV or any occupied syndicate ride with a
    free passenger seat, `INPUT_ENTER` is disabled on every frame so GTA VI's native carjacking
    animation never even starts — pressing `Triangle / Y / F` boards straight into the open rear
    cabin seat (`Seat::Passenger(2)` on the Manager SUV, `Seat::Passenger(0)` on 2-seaters) with
    zero driver/manager shoving, reliably starting the Heist Briefing every time.

## v0.5.1

Ideas & playtesting: deidara zika.

- **Helicopter Vertical Takeoff Climb & Parked Ground Hold (No Tree Crashes)**:
  - Before cruising forward from any landing pad, helicopter pilots now climb straight vertically
    (`+45 m` AGL) over the pad first so they clear surrounding palms, trees, and buildings cleanly.
  - On landing / drop-off, the pilot now clears active flight tasks, cuts engine throttle, and holds
    zero velocity on the skids so the chopper stays planted on the pad instead of flying straight
    forward into a tree after touchdown.
- **Two-Seat Vehicles Passenger Boarding (Never Shoves Driver/Pilot Out)**:
  - Removed the old 2-seat car wheel-handover override and extended Enter Vehicle interception to
    cover ALL chauffeured and piloted syndicate vehicles (2-seat sports/hyper/race cars, 2-seat
    choppers like the Sea Sparrow, boats, planes, and 4-seat SUVs). Pressing Enter beside any
    occupied syndicate vehicle now cleanly seats Jason or Lucia into the first free passenger seat
    (`Seat::Passenger(0)` on 2-seaters, rear seats on 4-seaters) while keeping the driver/pilot
    firmly in `Seat::Driver`.
- **Faster Vehicle Call-Ins (Half Spawn Distance + Continuous Live Player Tracking)**:
  - Cut initial spawn distances roughly in half for called cars (`~55-80 m` road nodes, down from
    `180 m`), helicopters (`140 m`, down from `280 m`), and boats (`~45-70 m`, down from `120 m`).
  - En-route cars and the Manager Luxury SUV now track your **live** position continuously: moving
    more than `8 m` retargets the driver immediately, and walking within `15 m` of the oncoming car
    makes the driver stop right beside you instead of driving past to the stale call-in spot.

## v0.5.0

Ideas & playtesting: deidara zika.

- **Live 3D In-Hand Phone UI (`SYNDICATE OS`)**:
  - Full interactive 512x1024 web app running directly on GTA VI's 3D in-hand phone screen via
    `viper::phone::PhoneApp`, with **6 tabs** covering 100% of Crime Syndicate (`HQ`, `Crew`,
    `Ops`, `Heists`, `Garage`, `Comms`): live Manager SUV briefing dialogue, High-Risk Ops (The
    Yacht Job + Owned Luxury Yacht controls, Military Jet Heist + Owned `P-996 LAZER`), Garage
    call-ins with fee readouts, Investments, Fences, Crew Roster & Morale/Welfare, Settings,
    Encrypted Ops Log, and Debug quick-test controls.
  - **Vanilla Phone Respect & Controls**: **D-Pad Up / Up Arrow** opens the 3D phone naturally,
    **LB/RB (L1/R1)** or **Q/E** switches tabs, **D-Pad / Arrows** navigate, **A/Cross / Enter**
    selects, **Y/Triangle / Tab** flips instantly between **SYNDICATE OS** and the **Stock GTA VI
    Phone** anytime (also configurable under `Settings -> 3D Phone UI: Syndicate OS / Stock GTA
    Phone`), and **B/Circle / Backspace** closes. The classic VIper mod menu (`m.mod_menu`) and all
    quick hotkeys remain 100% intact as fallback.
- **Manager SUV Briefing Fixes (Luxury SUV + Cabin-Only Seats + No Driver Jacking)**:
  - Manager briefings now spawn the exact same 4-seat cabin **Luxury SUV** model/paint/upgrades as
    your Garage (`Baller ST-D` / `Rebla GTS` / `Dubsta` / `Baller`) — never a Coast Guard Granger.
  - Managers strictly occupy interior cabin seats only (`Seat::Passenger(0)` and `Seat::Passenger(1)`
    when solo, or `Seat::Passenger(0)` only when your partner is nearby) — never exterior
    running-board seats (`>= 3`), always keeping `Seat::Passenger(2)` (rear-right) open inside the
    cabin for Jason/Lucia (and both backseats open with your partner).
  - Entering the Manager SUV now intercepts Enter Vehicle cleanly just like gang rides so Jason or
    Lucia step straight into the open rear cabin seat instead of dragging out the driver.
- **Faster, Steadied Helicopter Landings**:
  - Added a 10 Hz critically-damped landing stabilizer during `Descend` / `Touchdown` plus tighter
    flare/settle thresholds (`1.5 s` settle, lower approach glide-in), eliminating pendulum swaying
    before touchdown for crisp, fast landings on both pickups and drop-offs.
- **Gender-Matched NPC Names**:
  - Split driver/pilot, soldier, and fallback manager name pools into disjoint male and female lists
    matched against each ped model's actual GTA VI skeleton rig/gender, so female pilots and crew
    always receive fitting female names (Elena, Sofia, Camila, Valentina, Carmen, Maya, etc.) and
    male NPCs always receive male names.
- **VCIA Full-Perimeter No-Fly Zone Detour Fix**:
  - Expanded Vice City International Airport's exclusion coverage across the entire 1.3 km Runway 27
    and terminal footprint (alongside Leonida State Prison and Mile Zero Air Station) and replaced
    single-shot steering with a sequential multi-waypoint detour queue on both pickup and taxi
    flights so helicopter pilots fly cleanly around VCIA without cutting corners.

- **Owned Plane & Syndicate Vehicle Theft Wanted Level Fix**:
  - Re-secures every owned syndicate plane, `P-996 LAZER`, helicopter, yacht craft, and garage
    vehicle (`SET_VEHICLE_HAS_BEEN_OWNED_BY_PLAYER(true)`, `SET_VEHICLE_IS_STOLEN(false)`) on
    boarding, and automatically clears GTA VI's bogus 1–2 star aircraft/vehicle theft wanted spike
    within the first 10 seconds of taking your own craft (when entering with 0 stars; normal wanted
    levels from real crimes/shootouts afterwards stay intact).

## v0.4.0

Ideas & playtesting: deidara zika.

- **High-Risk Ops — Op 1: The Yacht Job** (unlocks at 25+ soldiers & 10+ successful ops, or via
  `Debug -> Unlock High-Risk Ops`):
  - **Manager SUV Cruising Briefing**: open `Operations Managers -> Meet up with Managers`
    (repeatable anytime; saying "Maybe later" never cancels the heist). A gang driver brings a
    full-size SUV (`Declasse Granger 3600LX`) with 3 managers — or 2 when Jason/Lucia's partner is
    nearby so both of you get backseats. Climb in and the driver cruises automatically with no
    waypoint needed while you talk through 4 interactive Jason/Lucia dialogue beats.
  - **Multi-Step Prep & Genuine High Risk**: choose your insertion craft (`Speedboat` $85K / +10%
    odds or `Sea Helicopter` $220K / +20% odds), `Train Elite Squad` ($150K / +16% odds, promotes
    6 veterans to Elite), and `Harbor Patrol Bribe & Coastal Intel` ($120K / +14% odds). Commits
    12 soldiers for ~8 game hours with capped max odds (80%) and real soldier KIA/jail risk even on
    wins.
  - **Reward — Owned Luxury Yacht**: awards $1.25M to the Syndicate Safe, +500 Rep, and a permanent
    anchored Luxury Yacht (`Calder Marquis`) off Ocean Beach / Vice Beach with a persistent map
    blip (`Syndicate Yacht`), parked amphibious `Sea Sparrow` moored beside the stern, 4 deck
    armory weapon stations (`Duke 556`, `AdB PD-90`, `Goodwin Comshot 12`, `Fairview FF-SR` &
    `Frag Grenades`), **Travel to Yacht**, **Ride to Yacht (Boat / Sea Heli)** pilot/captain
    shortcut, and a persisted **Spawn on Yacht** toggle (on game start and after respawning).
- **High-Risk Ops — Op 2: Military Jet Heist** (unlocks at 50+ soldiers & 30+ successful ops):
  - Same cruising Manager SUV briefing with tailored Mile Zero Air Station dialogue, 3 prep steps
    (`Airfield Inside Man & Security Keycards` $250K, `Train Elite Air-Raid Squad` $300K, `Radar
    Jammer & Extraction Chopper` $350K), 20 committed soldiers (~12 game hours), max 78% odds with
    heavy casualty risk, awarding $2.5M + **Owned Military Jet (`Hauners P-996 LAZER`)** callable
    onto Wild Hog Airfield's runway ($10,000 call-in fee) + quick travel option.
- **Heist Reminiscence Ride Dialogue**: after taking the Luxury Yacht, your boat captains reminisce
  about the midnight speedboat raid if you chose Speedboat, while helicopter pilots reminisce about
  the Sea Sparrow deck insert if you chose Sea Helicopter (and about stealing the `P-996 LAZER`
  after completing the Military Jet Heist).
- **Vehicle Call-In Costs**: calling owned gang vehicles now charges balanced gang-bank call-in
  fees ($250–$500 cars/SUVs, $1,000–$1,500 sports/hypercars/speedboat, $5,000 helicopters, $10,000
  planes/seaplane/military jet), clearly shown on each Garage row (with a temporary `Debug -> Free
  Vehicle Calls` toggle for testing).

## v0.3.19

Ideas & playtesting: deidara zika.

- **Outside third-person helicopter passenger camera**: when riding as a backseat passenger in a
  gang-piloted helicopter, Crime Syndicate now enables GTA VI's own outside third-person
  follow-helicopter camera behind the chopper (keeping native camera orbit, collision, and
  first-person toggle intact) instead of the cramped interior cabin view right above your head.
  Restores the game default immediately when you exit, bail out, or take the controls, and can be
  toggled anytime under `Settings -> Heli passenger camera` (`Outside (3rd person)` / `Game
  default`, persisted across saves).

## v0.3.18

Ideas & playtesting: deidara zika.

- **Faster, steadier helicopter landings & sway-to-bailout**: helicopter pickups and destination
  drop-offs now descend cleanly without the ~15 m terrain-clearance floor or 3-second landing task
  resets that made pilots sway laterally for minutes over the pad. Pickup helicopters spawn lower
  and glide down on approach; if trees or obstacles still keep a destination landing from
  descending steadily, the pilot aborts after ~16 s and climbs straight into the parachute
  bail-out. Rotor clearance checks now scan both trunk and canopy height.
- **Helicopter no-fly zone avoidance**: when your wanted level is below 3 (and your waypoint isn't
  inside the restricted area), gang pilots now detour around Leonida State Prison, Mile Zero Air
  Station, and Vice City International Airport instead of flying straight across restricted
  airspace for instant 4-star wanted levels.
- **Controller hotkey for the Crime Syndicate menu**: press `LB + D-pad Up` (`L1 + D-pad Up` on
  PlayStation) to open Crime Syndicate's menu directly on a controller (in addition to VIper's
  shared `View/Create + D-pad Down` chord). Configurable and persisted under `Settings ->
  Controller menu` (`LB/L1 + D-pad Up`, `RB/R1 + D-pad Up`, `LB/L1 + RB/R1 (hold)`, or `Off`).
- **Button prompt style setting**: new persisted `Settings -> Button prompts` option (`Auto`,
  `PlayStation`, `Xbox`, `Keyboard`) switches all Crime Syndicate button/key prompts, notifications,
  and menu help text to match your chosen glyphs (`Triangle / L1 / Create`, `Y / LB / View`, or
  `F / K / Y / N`).
- **Jason & Lucia backseat boarding**: playing as Lucia with Jason following (and vice versa) now
  treats your partner symmetrically across all garage vehicles — the gang driver holds at the wheel
  while your partner walks into the backseat beside you (instead of driving off while they jog
  behind on foot or putting them in the front passenger seat).
- **Steady highway driving**: chained multi-leg road routing (`<= 450 m` legs re-ordered 110 m
  before each leg's end, fanned road-node lookup for curved highways/interchanges, and on-road
  stall recovery without off-road backtracking) stops gang drivers from halting mid-highway.

## v0.3.17

Ideas & playtesting: deidara zika.

- **Lucia and the crew jump with you**: at the helicopter bail-out (no safe landing spot),
  everyone aboard now gets a real parachute (the pack on their back), the way the game itself
  gives one, and Lucia and the crew jump out after you and parachute down beside you. 0.3.15
  gave them only the parachute item, which a non-player can't use, so they had to stay aboard.
  Anyone the game still gives no pack stays aboard and is set down near you as before.

## v0.3.16

- **Shorter store description**: the mod store now shows a short summary that fits on screen;
  the full feature list is in the README.

## v0.3.15

Ideas & playtesting: deidara zika.

- **One press is enough**: yes (D-pad right), no (D-pad left) and "ask what's new" (D-pad down)
  answer on a single tap. Mod timers run only a few times a second, so a short tap fell between
  two reads; a small reader now catches every press. Tapping Triangle / F at a waiting gang
  vehicle (cars, boats, helicopters) is caught the same way, from a wider area around boats.
- **Asks only count when the driver answers**: an ask that got no line out is not one of the 3.
- **Jason and Lucia talk back**: your character answers crew requests in a speech bubble (Jason
  dry and protective, Lucia quick and warm to her people), then the crew member replies. They
  also speak up when asking for news, boarding, taking the wheel and at the bail-out.
- **Shorter notes**: they name only the button of the device you used last (Triangle, Y or F) and
  drop the filler ("Your helicopter is down. Tap Triangle to ride, hold Triangle to fly.").
- **Helicopters on roofs and helipads**: called on a roof, the pilot looks for room on that roof
  (12-34 m from you), comes in high, comes down slowly straight over the spot, hangs just above it
  and sets down gently.
- **Safe landings at the waypoint**: the pilot picks clear, loaded ground within 150 m of the
  waypoint (no trees, walls, props or people under the rotor) instead of the waypoint itself.
  With nowhere safe: "No safe landing spots, boss. You'll have to take the short way down." The
  pilot climbs to about 200 m, you get a parachute and jump (hold Triangle / F), and the pilot
  flies off. Lucia and the crew can't jump (the game has no parachute for anyone but you), so they
  stay aboard and the pilot sets them down near you once you've landed.
- **Lucia never jacks a gang driver or pilot**: she gets in by the game's own entry to a free
  seat, and only after you have your seat (two-seaters: once you're at the wheel; the sea
  helicopter: the back). Holding Triangle / F has the driver step out and you walk in to the
  wheel (no teleport).
- **Gentler, closer drivers**: cars start about 180 m out (was 300), boats about 120 m (was 190),
  helicopters 280 m (was 450); cars drive at 17 m/s and steer around parked cars and objects.
- **Boats steer round land**: a boat ride goes in legs over open water to the open water nearest
  the waypoint; a leg must be water all the way with nothing in the way at the waterline, a boat
  that stalls on its leg takes a detour, and boats swerve around other vehicles.
- **Crew keep their look**: each soldier keeps their model and clothes from their first spawn,
  saved with the crew, for every call (by name, backup, squads).
- **The Safe pays at most $100,000 into the bank per collection** (the game's bank limit); the
  rest stays in the Safe for the next collection.
- **Followers stay with you at any wanted level**: they don't flee or walk off, don't get
  suspicious of you or insult Lucia, and come back if a fight pulls them more than 45 m away.

## v0.3.14

Ideas & playtesting: deidara zika.

- Everything from 0.3.13 (the one-page menu, tap / hold at a waiting vehicle, the Safe paying into
  the bank, the family fund, party and funerals), checked in the game: every top-level row and
  every page under it opened, Garage's "Call again" row after a call, and the Safe row.
- **Syndicate Safe**: when your bank account doesn't take the deposit, the message says so ("Your
  bank account didn't take the deposit: took ... to your wallet instead") and the mod log has a
  clear `SAFE -> BANK FALLBACK` line.
- The mod log names every menu page as it comes up and every row you select, for bug reports.

## v0.3.13

Ideas & playtesting: deidara zika.

- **The menu fits on one page**: ten rows, grouped (your layout): Syndicate Safe (the amount, one
  press), Dispatch Squad Mission (jobs out), Garage (owned count), Operations Managers (how many
  running), Crew (requests, jailed count), Backup, Orders, Investments, Settings, Debug. Rep and
  crew size are in the title. Crew holds Crew Requests, Roster & Bailouts (with the jailed count),
  Scan & Recruit (the scan is its first row now) and the crew chat; Backup holds Call, Send Home
  and the stance; Orders the Lethality Directive and Fences; Settings Gang Colour, Notifications,
  Crew speech and a Keys reference. The hotkeys stay as they are.
- **Garage: the last vehicle you called is the first row** ("Call again: ...").
- **Tap or hold at a waiting gang vehicle**: tap Triangle / F to ride in the back as the VIP; hold
  it and the driver says a word, gets out the normal way (nobody shoved) and you take the wheel.
  Garage > Take the Wheel is still there.
- **Syndicate Safe to the bank**: the Safe row moves the whole Safe into your bank account
  (BuckMe), which has no $20,000 cap. If the game doesn't take the deposit (seen on an early-story
  save with no bank balance yet), what fits goes to your wallet as before.
- **Morale you can work on** (Crew > Crew Requests): a **family fund** (healthcare, housing and a
  legal fund: $25,000 + $4,000 per soldier a month, billed weekly from the Safe, then the wallet)
  keeps morale at 45 or more, halves the walk-off chance and halves bail; unpaid, it stops and
  morale drops 10. An **all-night party** ($100,000 + $5,000 per soldier, once a game day) gives
  +30. **Funerals** for fallen veterans (elite, or 3+ jobs): simple burial $50,000 (+8), church
  service $150,000 (+15), procession $400,000 (+25); a crew member by you says a few words.

## v0.3.12

Ideas & playtesting: deidara zika.

- **Your people ask you for things**: on a ride your driver or pilot may ask for a favour: their
  cousin wants in, bail for a cousin, their ma's surgery, an uncle's funeral, a sister's rent, a
  lawyer for a brother (each with its price). Answer on the spot: **D-pad right / Y** says yes,
  **D-pad left / N** says no (shown in the hint box for a minute), or later on the new
  **Crew Requests** page. Yes pays (Syndicate Safe first, then your wallet) and does it: the
  cousin really joins your crew as a soldier. No costs crew morale. A request nobody answers in
  10 minutes counts as half a no. At most one per ride, a few minutes apart.
- **Crew morale** (0-100, shown on the Crew Requests page and the status row): wins +2, failed
  jobs -3, every soldier lost -6 (on a job or in the street), every one jailed -3, yes to a request
  +3 to +6, no -3 to -6; it drifts back toward 55 a few points a game day. It moves job odds by up
  to 5 points either way, and below 60 a soldier may walk off after a successful job (up to 15%
  at 0).
- **Ask the driver**: during a ride, **D-pad down / K** asks your driver or pilot what's new (3
  times a trip).
- **Drivers wait for orders**: at your waypoint the driver or pilot stays at the wheel instead of
  getting out. Set a new waypoint and they take you on; get out and they wait there. Getting out
  in the middle of a ride works the same.
- **Trouble makes them leave**: while a driver waits for you, police after you close by or a fight
  next to the vehicle makes them warn you ("Boss, it's getting hot here!") and, after about 25
  seconds of it, drive off ("I'm out, boss!"). Call the vehicle again from the Garage.
- **The driver stops when you walk up**: a car still on its way in stops by you instead of driving
  on to the road where you had been.
- **Rides start from off the road**: a car that pulled up on a beach or a lawn and stood through a
  ride order (seen: a minute without moving, with or without followers aboard) now drives straight
  to the nearest road first.
- **Helicopters fly in**: a called helicopter starts 450 m out and 150 m up and flies in to land,
  instead of starting on the ground. Landing spots keep 18 m from any road (one landed next to a
  road and passing traffic wrecked it).
- **Lucia doesn't take the pilot's seat**: when she starts getting into a gang vehicle whose
  driver is at the wheel, or follows you in, she is seated in a free passenger seat instead.
- **No more riders hanging off the roof**: followers (and you as the VIP) only take seats inside
  the cabin. Cars list outside seats too (measured: hypercar 5, luxury SUV 6); whoever doesn't fit
  stays behind and catches up. A pickup's bed still counts.
- **Crew never fight you**: a follower, crew member or driver who starts a fight with you (for
  example after you fired near them) stands down at once.
- **Soldiers keep their look**: a soldier with no look of their own keeps the one they got the
  first time (saved), and called backup waits longer for its own models.
- **Seaplane**: the Dodo first (it floats: checked on the water for 30 s); 0.3.11 picked a plane
  that doesn't.
- **Wild Hog plane spot**: 65 m further down the runway and 5 m left of the centreline, clear of
  the props at the end of the runway.
- **Stories are told to the end**: the lines after the first of a ride story were dropped by the
  speech queue ("the ped talked lately").
- Debug > **Log My Position**: shows x, y, z and heading and writes them to the Ops Log and the mod
  log, for sending exact spots.

## v0.3.11

- **Your driver takes the GPS route**: Ride to Waypoint used to drive in 350 m legs ending on a road
  near the straight line to the waypoint, and when no road was found there the leg ended at a point
  in the water: the car stood still, or drove off the other way to reach a road the line crossed.
  The driver now gets the road at the waypoint itself and the game plans the whole route, the way
  the GPS does (checked in the game: a 1.2 km ride from Key Lento over the bridge went the GPS way
  and arrived). The car keeps its route while it moves instead of being re-ordered every 15 s.
- **Change the waypoint mid-ride** and the driver or pilot turns for the new one.
- **Called cars start on a road about 300 m away** and drive to the road by you, instead of
  appearing in odd spots (in a yard, on a building) and arriving damaged.
- **Your squad travels with you on jobs you lead**: dispatch with Lead It Yourself and the squad
  (up to 10) joins you where you stand, rides in your car (every seat that's free, truck beds too;
  the rest catch up when you get out), follows you into the water, and is your crew at the target.
  If you don't make it in time they go in without you, as before.
- **No more stolen rides**: pressing Triangle / F at a gang car or boat whose driver is at the wheel
  always seats you as the VIP, also while it is still pulling up or right after a ride, and also when
  the game's own entry started first (playing as Lucia it pulled the driver out).
- **Two-seaters**: with no back seat, Triangle / F at a waiting sports car gets you the wheel (the
  driver hands you the keys). The seat beside the driver didn't hold: the game moved you across,
  pulled you back out and the driver drove off with the car marked stolen.
- **Sea helicopter**: its back seats are outside on the skids, so you sit up front by the pilot
  (Lucia no longer rides hanging off the door).
- **The jet waits at Wild Hog Airfield** on Wild Hog Point: on the runway, facing down it towards
  the beach (measured in the game: 640 m, nothing in the way at wing height), with no airport
  security, so no wanted level. The VCIA trespassing fix is gone with it.
- **Sports car is a road car again** ('96 Infernus, else Thrax, Carbonizzare, Comet S2, Banshee);
  the Itali RSX with its race livery is the new **Race car** in the Garage.
- **Ride small talk**: on longer rides the driver or pilot chats now and then: small talk, gang
  talk that follows how the gang is doing (its size, the last job won or lost), personal stories
  and tall tales (ask the boat driver about the kraken; pilots have seen things over the Glades), different for cars, helicopters and boats,
  and no repeats until the pool is used up. Off with Crew speech.
- **Rounded speech bubbles** (VIper 38a1e8dd): the bubbles and the subtitle box have rounded
  corners and a smooth pointer.

## v0.3.10

- **The plane waits at Vice City International**: called planes are rolled out at the east end of
  runway 27 at VCIA (1.3 km long, 44 m wide, measured in the game), facing down the runway, instead
  of the Ambrosia strip, which was too short and narrow for the jet. Walking onto the runway is
  trespassing for the game (3 stars): while your plane is there and you are at the airport, your
  people keep security off you (up to 3 stars are cleared; real trouble still counts).

## v0.3.9

- **Called vehicles are visible again**: since 0.3.4 the Garage's "Upgraded" setting (on by
  default) fitted the last item of every customisation slot, and one of those items makes the body
  disappear (only the brake calipers, the plate and the driver were left floating). Checked in the
  game: the same car without that item looks normal. Upgraded now means +30% power and run-flat
  tyres only; shop body parts are left as the vehicle comes.
- **Drivers and pilots wait for you**: once your car, helicopter or boat is here, the driver stays
  at the wheel (and the pilot on the ground) for as long as you're around, instead of handing it
  over after 30 seconds or the moment you walk up. They park it for you only if you leave the area
  for a minute, or after 20 minutes.
- **Get in as the VIP**: press Triangle / F next to the waiting vehicle and you're seated in the
  back (the cabin in a helicopter, aboard a boat), the driver staying at the wheel. With a waypoint
  set, or as soon as you set one, they take you there; Garage > Take the Wheel from the back seat
  swaps you to the wheel. Boats can now take you to your waypoint over the water too.
- **Lucia is a VIP too**: when she's with you she sits in the back beside you (Ride to Waypoint and
  boarding), not in the front.
- **Followers stay in the car**: soldiers riding with you are kept calm (no bailing out at a crash
  or gunfire) and only get out once you have really left the car.
- **Followers follow you into the water**: when you swim off, soldiers left on the shore come out
  to you in the water.
- **Criminal profile**: every job that moves the Syndicate alignment now tells you where it stands
  and how far the next profile step is; the steps are closer together (Violent from 12, Psycho from
  45), and ransom ops count a bit more.
- **Debug > Reset All Gang Investments** sets Armory, Intel Network and Front Businesses back to 0.

## v0.3.8

- **Fixed: double presses in mod menus.** With several mods installed, one tap of an arrow key,
  Enter, the D-pad or A / Cross could count twice (moving two rows, or selecting and then closing
  the menu). Built on VIper 08494111, which stops the controller copy that older mods needed from
  being read a second time; one updated mod with a menu fixes it for every mod menu.

## v0.3.7

- **New controller chord: View + D-pad down** (hold it, 600 ms) opens the mod menus, instead of L3 + R3, which also is the game's focus mode. Change it with `pad_menu_chord` under `[viper]` in this mod's settings (for example `"L3+R3"` for the old one), and `pad_menu_hold_ms` for the hold time. Every mod uses the same chord. Arrow keys and controller buttons count once in menus. New: `game_language` under `[viper]` runs the game in any of its 13 languages, Japanese included (VIper 3b3fe10f).

## v0.3.6

- **Your crew talks** (VIper's new speech text: a bubble over the speaker's head while they're in
  sight, a subtitle line with their name otherwise; name tags in your gang colour). Menu: **Crew
  speech: On/Off** (on by default).
  - **Drivers and pilots** say a line when they pull up ("Your ride's here, boss.", "Bird's down,
    boss."), greet you as you walk up ("Hey boss, where to?", "Ready when you are.", "Car's warm.
    Hop in, boss.", ...), hand over the keys ("She's all yours, boss."), and talk on Ride to
    Waypoint ("Sit back, boss. I know the way." / "Here we are, boss.").
  - **Soldiers report back** after your own jobs: the squad leader says how it went ("Job's done,
    boss. Clean.", "Cops were all over it, boss.", "We lost people out there, boss."). The job's
    details then go to the notification feed so the two don't overlap at the bottom of the screen.
  - **Squad callouts in raids you lead**: "Contact!", "Got one!", "Reloading!", "Man down!",
    "Clear!", each with its own cooldown so they don't spam; then the leader's word on how it
    went, in person if they're by you.
  - **Managers in person**: the NPC you recruit as a manager says hello and, while they're still
    around, tells you their news face to face: crews sent out, jobs that came through, and bad
    news as "Boss, can we talk? ..." (jailed or lost crew, a job gone bad). Standing right next to
    them gets a bit of small talk now and then (ambient: VIper's speech settings can turn it off).
- Built on VIper b6f2f188 (speech API; includes the 707533a1 controller menu fixes).

## v0.3.5

- **Controller menus work alongside every other mod**: **L3 + R3** opens the newest mod's "VIper Mods" picker even when older mods are installed, and while any mod menu is open the game gets no controller or menu-key input at all (B no longer punches, D-pad up no longer opens the phone) until you let go of the buttons. Native DualSense under every runtime, LARP included (VIper 707533a1).

## v0.3.4

- **Ride to Waypoint follows the roads**: the driver used the game's "go to" task, which drives
  in a straight line (through trees). It now uses the game's road driving and goes leg by leg
  along road nodes towards your waypoint, like the GPS. The driver stays calm: no more "get out,
  now!" when you climb in. A car that stops where the road ends near you is handed over there.
- **Your crew rides with you**: followers take every free seat (the front seat stays free for
  Lucia when she's close). Nearby and the car standing, they walk up and get in; otherwise they
  are seated at once. Whoever finds no seat catches up when you get out.
- **Helicopter**: a gang pilot flies it in and lands on a checked spot: flat, open sky, room for
  the rotor, off the road and away from traffic (no more highway landings). Ride to Waypoint works
  with it too: the pilot flies you there and lands.
- **Speedboat**: it starts out on open water that connects to your shore by water all the way, and
  its driver uses the game's boat task, so it no longer tries to cross the beach. Pressing
  Triangle / F next to your boat (on foot or swimming) gets you aboard; if the game's own boarding
  doesn't take within a second, you're put at the wheel.
- **Jobs fit the place**: a gang raid needs a gang hangout your crew has seen (walk near real gang
  members and the spot is noted) or a gang district; a jewelry heist needs a jewelry district
  (Vice Beach Strip, Starfish Island Estates); a convoy hit a road; a ransom op a street. A
  waypoint in a forest or out at sea is refused with the reason, and nothing is spent. Managers
  only send jobs to districts that have them.
- **Leading a raid on a real gang base**: when the gang lives there, no guards are added. Your
  whole squad (up to 10) shows up, follows you in and fights the real gang once it starts (you
  shoot, get hurt, or anyone's hurt). Four minutes with nothing happening and they leave: their
  pay is lost. Arriving by teleport now waits for the crew to load instead of failing.
- **Soldiers fight properly**: best combat ability, they advance and fire often, and go straight
  for whoever is shooting at you (nearest attacker first). Your people stay in your group (it's
  checked every second), so none of them turns on you; on a gang raid they wear street-criminal
  looks, never the gang you are raiding.
- **Crew markers**: soldiers, backup and drivers are marked on the map in your gang colour, with
  their names (Gang Colour page > Crew markers, on by default).
- **Armory weapons**: soldiers always got the same gun (the game's weapon list has no group names,
  so the old pick fell back to the first weapon). Now the tiers are pistol, SMG, assault rifle and
  machine gun (Klose K17, Vom Feuer VF5, Duke 556 / Kozlov KZ-59, Goodwin LMG 6 / Vom Feuer VF-G1).
  Weapon attachments and tints can't be set by mods yet.
- **Criminal profile**: your Syndicate alignment (lethality, ransom work) now sets the game's
  criminal status after each job: Psycho, Violent, Hardened or Professional.
- **Garage**: models checked against the game: Muscle car is now a Dominator GT (it was a
  '70 Ganado ute carrying a load), Luxury SUV a Baller ST-D, Sports car an Itali RSX, Plane a
  Nimbus. New: Hypercar (Emerus), Seaplane (Lapwing Mallard, moored on the water near you) and Sea
  helicopter (Sea Sparrow). Garage > Vehicles: Upgraded (default) gives called vehicles +30%
  power, run-flat tyres, the shop's body parts and the gang paint; Street leaves them stock.
- **Plane**: it spawns above the strip and is set on its wheels, so it no longer clips into the
  runway and tips over.
- Skip the Trip still moves you at once: the game's screen fade has no command a mod can call yet.

## v0.3.3

- **Controller menus**: this mod's menu now works with a controller, a native DualSense included. Press **L3 + R3** to open it (with several mods, pick it in the "VIper Mods" list); the D-pad or left stick moves, A / Cross selects, B / Circle goes back, LB / RB change pages, and L3 + R3 closes it. `[viper] pad_menu = false` in its settings turns this off (VIper aa18256e).

## v0.3.2

- Called cars and the boat: the gang driver now hands the vehicle over when you walk up (they step
  out before you reach the door, so you never pull a crew member out of the seat, which made them
  fight back) or after 30 seconds. Every called vehicle is unlocked, not marked stolen, owned by you
  and drivable. The boat's driver climbs out onto the shore next to you.
- Garage > Ride to Waypoint: with your called car near you and its driver around, you ride in the
  back and the driver drives you to your map waypoint, in legs of about 150 m (the game ignores one
  long drive order). If the car stops for 40 seconds you're told so.
- Garage > Skip the Trip: sitting in a gang car you called, it goes straight to your waypoint and
  waits on the ground there.
- Garage > Take the Wheel: puts you at the wheel of the called vehicle within 30 m.
- Plane: parked aircraft on its spot at the Ambrosia airstrip are moved off first, the plane gets a
  green "Gang plane" blip, and the message says where it is and how far. The mod log notes it if
  the game removes it.
- Backup, gang drivers, your crew in led jobs and soldiers Recruiters find now look like gang
  members and street criminals (Cash City, Polilla Negra, Kingfishers, FAP, city and country
  criminals) instead of security guards. Soldiers recruited off the street keep their own look; the
  backup call waits a few seconds for it to load.
- Debug page: Own Every Garage Vehicle, Check Called Vehicle.
- Built on VIper framework 8711262f: the menu is drawn as before 0.3.1 (0.3.1's text-fitting menu
  could crash the game when a mod menu opened). Every menu text of this mod fits without it.

## v0.3.1

- Built on VIper framework 9d713180: menu text that is too long now shrinks, then ends in "…".
- New default keys, without Alt: Scan / recruit **O** (was Alt+O), Call Backup **I** (was Alt+I),
  Send Backup Home **U** (was Alt+U). Keyboard and Mouse Settings uses Alt to switch shoulders, so
  the old chords also did that; it binds none of O, I and U. Keys still on the old defaults (which
  earlier versions and the settings page wrote into the settings file) move once, in the same game;
  keys you set yourself stay. The menu, its hints and the settings page show the new keys.

## v0.3.0

- Spend gang money: a new Gang Investments page. Armory (+5% job odds per tier, better guns for
  backup and crew), Intel Network (-10% time on site per tier), Front Businesses (+10/20/35% on
  every score). Purchases pay from the Syndicate Safe first, then your wallet.
- Garage: buy an off-road pickup, a muscle car, a luxury SUV, a sports car, a speedboat, a
  helicopter and a plane. Owning a car or the boat cuts job trips 25%, an aircraft 50%; each
  vehicle adds 3% to every score (max 15%).
- Call an owned vehicle: a gang driver drops your car off near you and walks off (the game
  doesn't take AI drive orders from mods yet, so it can't be driven over from far away); the boat
  is brought to the water near you; the helicopter is parked on open ground near you; the plane
  waits on the Ambrosia airstrip (waypoint set).
- Gang Colour (experimental): pick a colour; gang vehicles you call get it as their tint, and
  "Paint the car I'm in" tints your current car. How the tint looks varies by vehicle. Clothing
  can't be recoloured by mods yet.
- Lead It Yourself (Dispatch page): the squad waits at the target (red blip and waypoint). When
  you get there, armed guards appear, up to 4 of your soldiers fight beside you, and taking the
  guards down wins the job with +50% score and extra Rep. Crew who die there are lost; leaving or
  going down loses the job. If you don't show up in time, the crew goes in without you.
- Bigger syndicate: crew cap up to 96 (64 at 2000 Rep, 80 at 2500, 96 at 3000), up to 6 job
  managers and a second Recruiter slot from 1200 Rep.
- Shorter menu titles and rows so nothing is cut off; Debug gains +$250,000 to the Safe and a
  garage model check.

## v0.2.0

- Repository created from the VIper monorepo (`mods/examples/crime-syndicate`). Same behaviour as the
  store's v0.2.0.
