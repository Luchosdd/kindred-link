use crate::transport::auth::PairingChallenge;
use crate::transport::net_ip::LanInterface;
use qrcode::{Color, QrCode};
use std::net::Ipv4Addr;

/// Modelo puro y testeable para la micro-ventana nativa de vinculación QR.
#[derive(Debug, Clone)]
pub struct QrPopupModel {
    pub interfaces: Vec<LanInterface>,
    pub selected_index: usize,
    pub port: u16,
    pub challenge: PairingChallenge,
    pub copied_until_ms: Option<u64>,
}

impl QrPopupModel {
    pub fn new(
        interfaces: Vec<LanInterface>,
        preferred_ip: Option<&str>,
        port: u16,
        challenge: PairingChallenge,
    ) -> Self {
        let selected_index = find_preferred_index(&interfaces, preferred_ip);
        Self {
            interfaces,
            selected_index,
            port,
            challenge,
            copied_until_ms: None,
        }
    }

    pub fn current_interface(&self) -> Option<&LanInterface> {
        self.interfaces.get(self.selected_index)
    }

    pub fn current_ip(&self) -> Ipv4Addr {
        self.current_interface()
            .map(|i| i.ip)
            .unwrap_or(Ipv4Addr::LOCALHOST)
    }

    pub fn current_url(&self) -> String {
        format!(
            "http://{}:{}/?pair={}",
            self.current_ip(),
            self.port,
            self.challenge.pair_token
        )
    }

    pub fn formatted_pin(&self) -> String {
        let pin = &self.challenge.pin;
        if pin.len() == 6 {
            format!("{}   {}", &pin[..3], &pin[3..])
        } else {
            pin.clone()
        }
    }

    pub fn condensed_meta(&self, now_ms: u64) -> (String, bool) {
        let secs = self.remaining_secs(now_ms);
        if secs == 0 {
            return ("Código expirado · tocá Nuevo código".to_string(), true);
        }
        let iface_name = self
            .current_interface()
            .map(|i| i.name.as_str())
            .unwrap_or("Local");
        (
            format!("{}  ·  {}:{}  ·  {} s", iface_name, self.current_ip(), self.port, secs),
            false,
        )
    }

    #[cfg(test)]
    pub fn cycle_interface(&mut self) -> Option<Ipv4Addr> {
        if self.interfaces.len() <= 1 {
            return None;
        }
        self.selected_index = (self.selected_index + 1) % self.interfaces.len();
        self.copied_until_ms = None;
        Some(self.current_ip())
    }

    pub fn select_interface(&mut self, idx: usize) -> Option<Ipv4Addr> {
        if idx >= self.interfaces.len() {
            return None;
        }
        self.selected_index = idx;
        self.copied_until_ms = None;
        Some(self.current_ip())
    }

    pub fn short_label_for(&self, idx: usize) -> String {
        let Some(iface) = self.interfaces.get(idx) else {
            return "Local".to_string();
        };
        let octets = iface.ip.octets();
        let name = iface.name.trim();
        let short_name: String = if name.chars().count() > 10 {
            let mut s: String = name.chars().take(9).collect();
            s.push('…');
            s
        } else {
            name.to_string()
        };
        format!("{short_name} · .{}", octets[3])
    }

    /// Detecta si la IP LAN activa cambió respecto a la última registrada con dispositivos vinculados.
    pub fn detect_ip_change(
        &self,
        last_lan_ip: Option<&str>,
        has_paired_devices: bool,
    ) -> Option<(String, String)> {
        if !has_paired_devices {
            return None;
        }
        let prev = last_lan_ip?.trim();
        if prev.is_empty() {
            return None;
        }
        let cur = self.current_ip();
        if cur == Ipv4Addr::LOCALHOST {
            return None;
        }
        let cur_str = cur.to_string();
        if prev != cur_str {
            Some((prev.to_string(), cur_str))
        } else {
            None
        }
    }

    pub fn refresh_challenge(
        &mut self,
        challenge: PairingChallenge,
        interfaces: Vec<LanInterface>,
        preferred_ip: Option<&str>,
    ) {
        self.interfaces = interfaces;
        self.selected_index = find_preferred_index(&self.interfaces, preferred_ip);
        self.challenge = challenge;
        self.copied_until_ms = None;
    }

    pub fn remaining_secs(&self, now_ms: u64) -> u64 {
        self.challenge
            .expires_at_ms
            .saturating_sub(now_ms)
            .div_ceil(1000)
    }

    pub fn is_copied_visible(&self, now_ms: u64) -> bool {
        self.copied_until_ms
            .map(|until| now_ms < until)
            .unwrap_or(false)
    }

    /// Genera la matriz cuadrada del código QR (`true` = módulo oscuro).
    pub fn qr_matrix(&self) -> Result<(usize, Vec<bool>), String> {
        let code =
            QrCode::new(self.current_url().as_bytes()).map_err(|e| format!("error QR: {e}"))?;
        let width = code.width();
        let modules = code
            .into_colors()
            .into_iter()
            .map(|c| c == Color::Dark)
            .collect();
        Ok((width, modules))
    }
}

fn find_preferred_index(interfaces: &[LanInterface], preferred_ip: Option<&str>) -> usize {
    if let Some(pref) = preferred_ip.and_then(|s| s.parse::<Ipv4Addr>().ok()) {
        if let Some(idx) = interfaces.iter().position(|i| i.ip == pref) {
            return idx;
        }
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_challenge(expires_at_ms: u64) -> PairingChallenge {
        PairingChallenge {
            pair_token: "AbCdEfGhIjKlMnOpQrStUvWx".to_string(),
            pin: "482913".to_string(),
            expires_at_ms,
        }
    }

    fn sample_interfaces() -> Vec<LanInterface> {
        vec![
            LanInterface {
                name: "Ethernet".to_string(),
                description: "Realtek".to_string(),
                ip: Ipv4Addr::new(192, 168, 1, 15),
                is_primary: true,
            },
            LanInterface {
                name: "Wi-Fi".to_string(),
                description: "Intel".to_string(),
                ip: Ipv4Addr::new(192, 168, 0, 22),
                is_primary: false,
            },
        ]
    }

    #[test]
    fn generates_valid_square_qr_matrix() {
        let model = QrPopupModel::new(sample_interfaces(), None, 35190, sample_challenge(120_000));
        let (width, modules) = model.qr_matrix().unwrap();
        assert!(width >= 21);
        assert_eq!(modules.len(), width * width);
        assert!(modules.iter().any(|&m| m));
        assert!(modules.iter().any(|&m| !m));
        assert_eq!(model.formatted_pin(), "482   913");
        let (meta, expired) = model.condensed_meta(1_000);
        assert!(!expired);
        assert_eq!(meta, "Ethernet  ·  192.168.1.15:35190  ·  119 s");
    }

    #[test]
    fn cycles_lan_interfaces_and_updates_url() {
        let mut model = QrPopupModel::new(
            sample_interfaces(),
            Some("192.168.1.15"),
            35190,
            sample_challenge(120_000),
        );
        assert_eq!(
            model.current_url(),
            "http://192.168.1.15:35190/?pair=AbCdEfGhIjKlMnOpQrStUvWx"
        );

        let next = model.cycle_interface();
        assert_eq!(next, Some(Ipv4Addr::new(192, 168, 0, 22)));
        assert_eq!(
            model.current_url(),
            "http://192.168.0.22:35190/?pair=AbCdEfGhIjKlMnOpQrStUvWx"
        );

        let wrapped = model.cycle_interface();
        assert_eq!(wrapped, Some(Ipv4Addr::new(192, 168, 1, 15)));

        assert_eq!(model.select_interface(1), Some(Ipv4Addr::new(192, 168, 0, 22)));
        assert_eq!(model.select_interface(99), None);
        assert_eq!(model.short_label_for(0), "Ethernet · .15");
        assert_eq!(model.short_label_for(1), "Wi-Fi · .22");

        assert_eq!(
            model.detect_ip_change(Some("192.168.1.15"), true),
            Some(("192.168.1.15".to_string(), "192.168.0.22".to_string()))
        );
        assert_eq!(model.detect_ip_change(Some("192.168.0.22"), true), None);
        assert_eq!(model.detect_ip_change(Some("192.168.1.15"), false), None);
        assert_eq!(model.detect_ip_change(None, true), None);
    }

    #[test]
    fn remaining_seconds_clamps_to_zero() {
        let model = QrPopupModel::new(sample_interfaces(), None, 35190, sample_challenge(10_500));
        assert_eq!(model.remaining_secs(10_000), 1);
        assert_eq!(model.remaining_secs(10_500), 0);
        assert_eq!(model.remaining_secs(20_000), 0);
    }
}
