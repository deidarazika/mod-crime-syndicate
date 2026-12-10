# Crime Syndicate

Run a gang: scan NPCs within 12 m and recruit them as soldiers (Alt+O twice); your crew grows with Rep up to 48. Call up to 3 armed soldiers as backup (Alt+I) who follow you, wait calmly when you stop, fight when you're hurt and ride in your car; send them home with Alt+U. Send 1-10 soldiers on jobs (raids, heists, convoy hits, ransom) to your map waypoint or a district: jobs take in-game hours, longer and richer the further away. Pick a fence for each kind of loot (Tyrone, Yasmani, street fence, broker, collector). Payday puts the whole score in your wallet, then pays each soldier's and manager's cut. Up to 3 Operations Managers run jobs on their own, plus a Recruiter slot; notifications can be bundled into a digest. Gang territories are not in this version.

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
