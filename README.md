# Crime Syndicate

Run your own gang. Recruit NPCs as soldiers (O), call armed backup (I), send them home (U). Send crews on gang raids, jewelry heists, convoy hits and ransom ops, or lead the job yourself. Spend gang money on an armory, intel, front businesses and a garage: gang drivers and pilots bring cars, boats, helicopters and planes and take you to your waypoint as the VIP. Operations managers and recruiters, payday and the Syndicate Safe, crew morale, crew requests and crew speech.

## Features

Run a gang: scan NPCs within 12 m and recruit them as soldiers (O twice); your crew grows with Rep up to 96. Call up to 3 armed soldiers as backup (I), in gang and street-criminal looks, marked on the map in your gang colour (Crew markers), who follow you, wait calmly when you stop, go for whoever attacks you, ride in your car (everyone who fits gets a seat; the rest catch up) and never turn on you; send them home with U. Send 1-10 soldiers on jobs to your map waypoint or a district, and only where the job fits: a gang raid on a gang hangout your crew has seen, a jewelry heist at a jewelry district, a convoy hit on a road, a ransom op where people live (a forest or the sea is refused, nothing spent); jobs take in-game hours, longer and richer the further away. Lead It Yourself: the squad joins you and rides with you to the target; at a real gang base your whole squad (up to 10) follows you in and fights the gang that lives there (no extra guards); if nothing happens they leave and their pay is lost; elsewhere armed guards appear; a win pays 50% more. Lethal and ransom work moves your criminal profile in the game (Psycho to Professional). Spend gang money: Investments (Armory: from pistols to SMGs, assault rifles and machine guns for your crew; Intel Network for shorter jobs; Front Businesses for bigger scores) and a Garage that shortens trips and raises scores: off-road pickup, muscle car, luxury SUV, sports car, hypercar, race car, speedboat, helicopter, sea helicopter, plane and seaplane, Street or Upgraded (more power, run-flat tyres, gang paint). A gang driver brings your car along the roads, or your boat over the water, and waits at the wheel while you are around: press the enter button by it to ride in the back as the VIP (Lucia beside you) and be driven to your map waypoint the GPS way (Ride to Waypoint; change the waypoint and they turn for it), or take the wheel; a gang pilot flies the helicopter in to a safe landing spot and waits to fly you to your waypoint; Skip the Trip goes straight there and Take the Wheel gets you in at once; the plane is rolled out on the runway at Wild Hog Airfield on Wild Hog Point (green blip), the seaplane is moored on the water near you. Pick a gang colour for gang vehicles and crew markers. Pick a fence for each kind of loot (Tyrone, Yasmani, street fence, broker, collector). Payday puts the whole score in your wallet, then pays each soldier's and manager's cut; what doesn't fit waits in the Syndicate Safe. Up to 6 Operations Managers run jobs on their own, plus up to 2 Recruiters; notifications can be bundled into a digest. Crew speech (on/off in the menu): drivers and pilots greet you ("Hey boss, where to?") and make small talk, gang talk and tall tales on the ride, soldiers report back after a job, your squad calls out contacts, reloads, losses and "Clear!" in raids you lead, and a manager you recruited tells you their news face to face while they are around ("Boss, can we talk?"), shown as bubbles over their heads or subtitles with their names in your gang colour. Gang colours on clothing are not in this version. Your people ask you for things on the ride (a cousin who wants in, bail, a mother's surgery, a funeral, rent, a lawyer): answer yes (D-pad right / Y: you pay, and the cousin really joins the crew) or no (D-pad left / N), or on the Crew Requests page; ask the driver what's new (D-pad down / K, 3 times a trip; an ask counts once the driver answers). Jason or Lucia answer requests in their own speech bubbles. Called on a roof, the helicopter lands on that roof; rides land on clear ground near the waypoint, and with nowhere safe everyone aboard gets a parachute: you jump, and Lucia and the crew jump after you and parachute down (anyone the game gives no pack is set down near you by the pilot). Lucia gets in by the game's own entry to a free seat, never the driver's. Boat rides go round land and obstacles. Crew keep their look for good; followers stay loyal at any wanted level. The Safe moves at most $100,000 into the bank per collection. Crew morale (0-100): wins, losses, deaths, arrests and your answers move it; it shifts job odds, and an unhappy crew may walk off after a job. Drivers and pilots wait at the wheel for orders when a ride ends and leave if trouble (police, a fight) stays too long. At a waiting gang vehicle tap the enter button to ride as the VIP, hold it and the driver steps out and hands you the wheel. Open the Crime Syndicate menu on a controller with LB/L1 + D-pad Up (customisable under Settings -> Controller menu, alongside VIper's View/Create + D-pad Down) and pick PlayStation, Xbox, Keyboard, or Auto glyphs under Settings -> Button prompts. Helicopter pilots land briskly, abort obstructed/swaying drop-offs into a parachute bail-out, and detour around restricted no-fly zones (Leonida State Prison, Mile Zero Air Station, VCIA) when your wanted level is low; riding in the backseat uses GTA VI's normal outside third-person follow camera behind the chopper (toggleable under Settings -> Heli passenger camera, while still letting you switch to first-person); both Jason and Lucia are waited for and seated in the backseat beside you. The Syndicate Safe pays into your bank account (BuckMe) when the game takes it. Keep morale up with a family fund (weekly), an all-night party and funerals for fallen veterans. At 25+ soldiers and 10+ wins (and 50+ soldiers / 30+ wins), unlock High-Risk Ops: call a cruising Manager SUV (`Operations Managers -> Meet up with Managers`) with 3 managers (2 if your partner is nearby) for interactive Jason/Lucia briefings, complete multi-step heist preps with genuine soldier casualty risk, and earn an Owned Luxury Yacht off Ocean Beach (permanent blip, parked Sea Sparrow, walkable deck armory, Travel/Ride to Yacht, and persisted Spawn on Yacht) and an Owned Military Jet (`P-996 LAZER`) at Wild Hog Airfield. Boat captains and helicopter pilots reminisce about the insertion craft you chose, and calling gang vehicles carries balanced per-call fees shown in Garage.

Ideas & playtesting: deidara zika.

A [VIper](https://github.com/viper-community/viper) mod for GTA VI. Install it from the mod store
in the VIper launcher.

## Building

```sh
rustup target add x86_64-pc-windows-msvc
cargo build --release --locked
```

The DLL is `target/x86_64-pc-windows-msvc/release/viper_crime_syndicate.dll`.

## Releasing

Bump `version` in `Cargo.toml`, add a `## v<version>` section to `CHANGELOG.md`, and merge the
change into `main` through a pull request. GitHub Actions builds and attests the DLL, and the
VIper marketplace publishes it after its checks. See
[docs/mod-repos.md](https://github.com/viper-community/viper/blob/main/docs/mod-repos.md).

Don't edit `.github/` or `CODEOWNERS`: they come from the VIper template.

## License

GPL-3.0-or-later. See `LICENSE`.

## Credits

- **deidarazika (deidara zika)** (`@davii02_`, [Discord](https://discord.com/users/734985859191013510)) — original mod request, gang design, ideas & extensive playtesting
