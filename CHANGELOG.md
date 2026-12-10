# Changelog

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
