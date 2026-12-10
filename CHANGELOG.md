# Changelog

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
