use std::env;
use std::fs;
use std::net::{IpAddr, Ipv4Addr, UdpSocket};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

#[derive(Clone, Debug)]
pub struct BridgeConfig {
    pub mod_dir: PathBuf,
    pub mod_dir_explicit: bool,
    pub web_dir: Option<PathBuf>,
    pub phone_ui_path: Option<PathBuf>,
    pub port: u16,
    pub poll_ms: u64,
    pub stale_ms: u64,
    pub lan_ip: Ipv4Addr,
    pub enable_mp: bool,
    pub mock: bool,
    pub no_open: bool,
}

impl BridgeConfig {
    pub fn from_args_and_env() -> Result<Self, String> {
        let mut explicit_mod_dir = env::var("SYNDICATE_MOD_DIR").ok().map(PathBuf::from);
        let mut web_dir = env::var("SYNDICATE_WEB_DIR").ok().map(PathBuf::from);
        let mut phone_ui_path = env::var("SYNDICATE_PHONE_UI").ok().map(PathBuf::from);
        let mut port: u16 = env::var("SYNDICATE_PORT")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(18768);
        let mut poll_ms: u64 = env::var("SYNDICATE_POLL_MS")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(200);
        let mut stale_ms: u64 = env::var("SYNDICATE_STALE_MS")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(5000);
        let mut lan_ip: Option<Ipv4Addr> = env::var("SYNDICATE_LAN_IP")
            .ok()
            .and_then(|v| v.parse().ok());
        let mut enable_mp = matches!(
            env::var("SYNDICATE_ENABLE_MP").as_deref(),
            Ok("1") | Ok("true") | Ok("TRUE") | Ok("yes")
        );
        let mut mock = matches!(
            env::var("SYNDICATE_MOCK").as_deref(),
            Ok("1") | Ok("true") | Ok("TRUE") | Ok("yes")
        );
        let mut no_open = matches!(
            env::var("SYNDICATE_NO_OPEN").as_deref(),
            Ok("1") | Ok("true") | Ok("TRUE") | Ok("yes")
        );

        let args: Vec<String> = env::args().skip(1).collect();
        let mut i = 0;
        while i < args.len() {
            match args[i].as_str() {
                "--package" => {
                    i += 1;
                    let pkg = args
                        .get(i)
                        .ok_or_else(|| "--package requires a value".to_string())?;
                    explicit_mod_dir = Some(viper_dir_for_package(pkg));
                }
                "--mod-dir" => {
                    i += 1;
                    explicit_mod_dir = Some(PathBuf::from(
                        args.get(i)
                            .ok_or_else(|| "--mod-dir requires a value".to_string())?,
                    ));
                }
                "--web-dir" => {
                    i += 1;
                    web_dir = Some(PathBuf::from(
                        args.get(i)
                            .ok_or_else(|| "--web-dir requires a value".to_string())?,
                    ));
                }
                "--phone-ui" => {
                    i += 1;
                    phone_ui_path = Some(PathBuf::from(
                        args.get(i)
                            .ok_or_else(|| "--phone-ui requires a value".to_string())?,
                    ));
                }
                "--port" => {
                    i += 1;
                    let raw = args
                        .get(i)
                        .ok_or_else(|| "--port requires a value".to_string())?;
                    port = raw
                        .parse()
                        .map_err(|_| format!("invalid --port value: {raw}"))?;
                }
                "--poll-ms" => {
                    i += 1;
                    let raw = args
                        .get(i)
                        .ok_or_else(|| "--poll-ms requires a value".to_string())?;
                    poll_ms = raw
                        .parse()
                        .map_err(|_| format!("invalid --poll-ms value: {raw}"))?;
                }
                "--stale-ms" => {
                    i += 1;
                    let raw = args
                        .get(i)
                        .ok_or_else(|| "--stale-ms requires a value".to_string())?;
                    stale_ms = raw
                        .parse()
                        .map_err(|_| format!("invalid --stale-ms value: {raw}"))?;
                }
                "--lan-ip" => {
                    i += 1;
                    let raw = args
                        .get(i)
                        .ok_or_else(|| "--lan-ip requires a value".to_string())?;
                    lan_ip = Some(
                        raw.parse()
                            .map_err(|_| format!("invalid --lan-ip value: {raw}"))?,
                    );
                }
                "--enable-mp" => enable_mp = true,
                "--mock" => mock = true,
                "--no-open" => no_open = true,
                "--help" | "-h" => return Err(Self::usage()),
                other => return Err(format!("unknown argument: {other}\n\n{}", Self::usage())),
            }
            i += 1;
        }

        let mod_dir_explicit = explicit_mod_dir.is_some();
        let mod_dir = explicit_mod_dir.unwrap_or_else(detect_best_mod_dir);
        let resolved_lan_ip = lan_ip.unwrap_or_else(detect_private_lan_ipv4);

        Ok(Self {
            mod_dir,
            mod_dir_explicit,
            web_dir,
            phone_ui_path,
            port,
            poll_ms: poll_ms.max(50),
            stale_ms: stale_ms.max(1000),
            lan_ip: resolved_lan_ip,
            enable_mp,
            mock,
            no_open,
        })
    }

    pub fn usage() -> String {
        [
            "Syndicate Companion v1.2 (Zero-Flag PC Bridge)",
            "",
            "Usage: SyndicateCompanion [OPTIONS]",
            "",
            "Options:",
            "  --package <NAME>    Explicit VIper mod package folder name",
            "  --mod-dir <PATH>    Explicit mod data directory override",
            "  --web-dir <PATH>    Override embedded web assets from disk",
            "  --phone-ui <PATH>   Override phone_ui.html / phone_ui_hd.html path",
            "  --port <PORT>       HTTP + WebSocket port (default: 18768)",
            "  --poll-ms <MS>      state.json poll interval in ms (default: 200)",
            "  --stale-ms <MS>     Mark GTA VI offline after N ms without state updates (default: 5000)",
            "  --lan-ip <IP>       Override auto-detected private LAN IPv4 address",
            "  --mock              Emit mock state.json and auto-ack cmd.json",
            "  --no-open           Do not auto-open /pair in browser on first run",
            "  --enable-mp         Reserved for future opt-in async multiplayer hooks",
            "  -h, --help          Show this help message",
        ]
        .join("\n")
    }
}

pub fn candidate_mod_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    dirs.push(PathBuf::from(
        r"C:\Games\Grand Theft Auto VI\game\mods\viper-crime-syndicate",
    ));
    if let Ok(local) = env::var("LOCALAPPDATA") {
        let base = PathBuf::from(local);
        dirs.push(base.join("VIper").join("mods").join("viper-crime-syndicate"));
        dirs.push(base.join("VODKA").join("mods").join("viper-crime-syndicate"));
        dirs.push(base.join("VIper").join("mods").join("crime-syndicate"));
    }
    if let Ok(home) = env::var("HOME") {
        dirs.push(
            PathBuf::from(home)
                .join(".local")
                .join("share")
                .join("VIper")
                .join("mods")
                .join("viper-crime-syndicate"),
        );
    }
    dirs
}

/// Scans all known VIper/VODKA candidate directories and returns the one with
/// the newest `state.json` (falling back to the first existing directory, then
/// `%LOCALAPPDATA%\VIper\mods\viper-crime-syndicate`).
pub fn detect_best_mod_dir() -> PathBuf {
    let candidates = candidate_mod_dirs();
    let mut best: Option<(SystemTime, PathBuf)> = None;

    for dir in &candidates {
        let state_file = dir.join("state.json");
        if let Ok(meta) = fs::metadata(&state_file) {
            let mtime = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
            match &best {
                Some((best_t, _)) if mtime <= *best_t => {}
                _ => best = Some((mtime, dir.clone())),
            }
        }
    }

    if let Some((_, dir)) = best {
        return dir;
    }

    for dir in &candidates {
        if dir.is_dir() {
            return dir.clone();
        }
    }

    viper_dir_for_package("viper-crime-syndicate")
}

fn viper_dir_for_package(package_name: &str) -> PathBuf {
    if let Ok(local) = env::var("LOCALAPPDATA") {
        return PathBuf::from(local)
            .join("VIper")
            .join("mods")
            .join(package_name);
    }
    if let Ok(home) = env::var("HOME") {
        return PathBuf::from(home)
            .join(".local")
            .join("share")
            .join("VIper")
            .join("mods")
            .join(package_name);
    }
    PathBuf::from(".").join(package_name)
}

/// Auto-detects `phone_ui_hd.html` (preferred) or `phone_ui.html` relative to
/// exe, cwd, mod_dir, or the default repo path.
pub fn find_phone_ui_path(config: &BridgeConfig) -> Option<PathBuf> {
    if let Some(p) = &config.phone_ui_path {
        if p.is_file() {
            return Some(p.clone());
        }
    }

    let mut roots: Vec<PathBuf> = Vec::new();
    if let Ok(exe) = env::current_exe() {
        if let Some(dir) = exe.parent() {
            roots.push(dir.to_path_buf());
            if let Some(p) = dir.parent() {
                roots.push(p.to_path_buf());
            }
        }
    }
    if let Ok(cwd) = env::current_dir() {
        roots.push(cwd);
    }
    roots.push(config.mod_dir.clone());

    let names = ["phone_ui_hd.html", "phone_ui.html"];
    for root in &roots {
        for name in &names {
            let direct = root.join(name);
            if direct.is_file() {
                return Some(direct);
            }
            let src_child = root.join("src").join(name);
            if src_child.is_file() {
                return Some(src_child);
            }
        }
    }

    let repo_fallback_hd = Path::new(r"C:\Users\davic\mod-crime-syndicate\companion\phone_ui_hd.html");
    if repo_fallback_hd.is_file() {
        return Some(repo_fallback_hd.to_path_buf());
    }
    let repo_fallback = Path::new(r"C:\Users\davic\mod-crime-syndicate\src\phone_ui.html");
    if repo_fallback.is_file() {
        return Some(repo_fallback.to_path_buf());
    }

    None
}

pub fn detect_private_lan_ipv4() -> Ipv4Addr {
    for probe in ["192.168.0.1:80", "10.0.0.1:80", "172.16.0.1:80", "1.1.1.1:80"] {
        if let Ok(sock) = UdpSocket::bind("0.0.0.0:0") {
            if sock.connect(probe).is_ok() {
                if let Ok(local) = sock.local_addr() {
                    if let IpAddr::V4(ip) = local.ip() {
                        if is_private_ipv4(ip) {
                            return ip;
                        }
                    }
                }
            }
        }
    }
    Ipv4Addr::LOCALHOST
}

fn is_private_ipv4(ip: Ipv4Addr) -> bool {
    let octets = ip.octets();
    match octets {
        [10, ..] => true,
        [172, b, ..] if (16..=31).contains(&b) => true,
        [192, 168, ..] => true,
        _ => false,
    }
}
