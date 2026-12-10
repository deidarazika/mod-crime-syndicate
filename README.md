# Crime Syndicate

Run a gang: scan NPCs within 12 m and recruit them as soldiers (O twice); your crew grows with Rep up to 96. Call up to 3 armed soldiers as backup (I), in gang and street-criminal looks, who follow you, wait calmly when you stop, fight when you're hurt and ride in your car; send them home with U. Send 1-10 soldiers on jobs (raids, heists, convoy hits, ransom) to your map waypoint or a district: jobs take in-game hours, longer and richer the further away. Lead It Yourself: the crew waits at the target, armed guards appear when you arrive, your crew fights beside you and a win pays 50% more. Spend gang money: Investments (Armory for better odds and guns, Intel Network for shorter jobs, Front Businesses for bigger scores) and a Garage (cars, a speedboat, a helicopter, a plane) that shortens trips and raises scores; a gang driver brings your car or boat and hands it over when you walk up, or drives you to your map waypoint as a passenger (Ride to Waypoint), with Skip the Trip to go straight there and Take the Wheel to get in at once; the helicopter is parked near you; the plane (a Dodo) is rolled out at the east end of the Ambrosia airstrip when you get there (green blip). Pick a gang colour for gang vehicles (experimental tint). Pick a fence for each kind of loot (Tyrone, Yasmani, street fence, broker, collector). Payday puts the whole score in your wallet, then pays each soldier's and manager's cut; what doesn't fit waits in the Syndicate Safe. Up to 6 Operations Managers run jobs on their own, plus up to 2 Recruiters; notifications can be bundled into a digest. Gang territories and gang colours on clothing are not in this version.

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
