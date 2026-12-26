use std::collections::HashMap;
use std::net::Ipv4Addr;
use std::path::{Path, PathBuf};

use qrcode::render::svg;
use qrcode::{EcLevel, QrCode};
use rand::RngCore;
use serde::{Deserialize, Serialize};

use crate::cmd_writer::{atomic_write_json, now_ms};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PairingPayload {
    pub schema: u32,
    pub active: bool,
    pub url: String,
    pub pair_url: String,
    pub lan_ip: String,
    pub port: u16,
    pub token: String,
    pub qr_svg: String,
    pub updated_ms: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DeviceRecord {
    pub device_id: String,
    pub device_key: String,
    pub label: String,
    pub paired_ms: u64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct DeviceStoreFile {
    schema: u32,
    devices: HashMap<String, DeviceRecord>,
}

pub struct PairingManager {
    mod_dir: PathBuf,
    lan_ip: Ipv4Addr,
    port: u16,
    current: PairingPayload,
    devices: HashMap<String, DeviceRecord>,
}

impl PairingManager {
    pub fn new(mod_dir: PathBuf, lan_ip: Ipv4Addr, port: u16) -> Result<Self, String> {
        let devices = load_devices(&mod_dir);
        let token = generate_hex_token(12);
        let current = build_payload(lan_ip, port, token)?;
        atomic_write_json(&mod_dir.join("companion_pairing.json"), &current)?;

        Ok(Self {
            mod_dir,
            lan_ip,
            port,
            current,
            devices,
        })
    }

    pub fn current(&self) -> &PairingPayload {
        &self.current
    }

    pub fn paired_count(&self) -> usize {
        self.devices.len()
    }

    pub fn verify_device_key(&self, key: &str) -> Option<&DeviceRecord> {
        self.devices.values().find(|d| constant_time_eq(&d.device_key, key))
    }

    pub fn rotate(&mut self) -> Result<PairingPayload, String> {
        let token = generate_hex_token(12);
        self.current = build_payload(self.lan_ip, self.port, token)?;
        atomic_write_json(&self.mod_dir.join("companion_pairing.json"), &self.current)?;
        Ok(self.current.clone())
    }

    pub fn exchange_token(&mut self, token: &str, label: Option<String>) -> Result<DeviceRecord, String> {
        if !constant_time_eq(&self.current.token, token.trim()) {
            return Err("invalid or expired pairing token".to_string());
        }

        let device_id = format!("dev_{}", generate_hex_token(4));
        let device_key = format!("dk_{}", generate_hex_token(24));
        let record = DeviceRecord {
            device_id: device_id.clone(),
            device_key,
            label: label.unwrap_or_else(|| "Companion Phone".to_string()),
            paired_ms: now_ms(),
        };

        self.devices.insert(device_id, record.clone());
        save_devices(&self.mod_dir, &self.devices)?;

        let _ = self.rotate();
        Ok(record)
    }

    pub fn mark_inactive(&mut self) {
        self.current.active = false;
        self.current.updated_ms = now_ms();
        let _ = atomic_write_json(&self.mod_dir.join("companion_pairing.json"), &self.current);
    }
}

fn build_payload(lan_ip: Ipv4Addr, port: u16, token: String) -> Result<PairingPayload, String> {
    let url = format!("http://{lan_ip}:{port}/#token={token}");
    let pair_url = format!("http://127.0.0.1:{port}/pair");
    let qr_svg = render_qr_svg(&url)?;

    Ok(PairingPayload {
        schema: 1,
        active: true,
        url,
        pair_url,
        lan_ip: lan_ip.to_string(),
        port,
        token,
        qr_svg,
        updated_ms: now_ms(),
    })
}

fn render_qr_svg(content: &str) -> Result<String, String> {
    let code = QrCode::with_error_correction_level(content.as_bytes(), EcLevel::M)
        .map_err(|e| format!("failed to encode QR code: {e}"))?;
    let svg_markup = code
        .render::<svg::Color<'_>>()
        .min_dimensions(220, 220)
        .quiet_zone(true)
        .dark_color(svg::Color("#0b0e14"))
        .light_color(svg::Color("#e8edf7"))
        .build();
    Ok(svg_markup)
}

fn devices_path(mod_dir: &Path) -> PathBuf {
    mod_dir.join("companion_devices.json")
}

fn load_devices(mod_dir: &Path) -> HashMap<String, DeviceRecord> {
    let path = devices_path(mod_dir);
    let Ok(raw) = std::fs::read_to_string(&path) else {
        return HashMap::new();
    };
    serde_json::from_str::<DeviceStoreFile>(&raw)
        .map(|s| s.devices)
        .unwrap_or_default()
}

fn save_devices(mod_dir: &Path, devices: &HashMap<String, DeviceRecord>) -> Result<(), String> {
    let store = DeviceStoreFile {
        schema: 1,
        devices: devices.clone(),
    };
    atomic_write_json(&devices_path(mod_dir), &store)
}

pub fn generate_hex_token(byte_len: usize) -> String {
    let mut bytes = vec![0u8; byte_len];
    rand::rngs::OsRng.fill_bytes(&mut bytes);
    let mut out = String::with_capacity(byte_len * 2);
    for b in bytes {
        use std::fmt::Write;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

fn constant_time_eq(a: &str, b: &str) -> bool {
    let ab = a.as_bytes();
    let bb = b.as_bytes();
    if ab.len() != bb.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in ab.iter().zip(bb.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}
