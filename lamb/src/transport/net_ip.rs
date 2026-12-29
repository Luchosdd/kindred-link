use serde::{Deserialize, Serialize};
use std::net::{Ipv4Addr, UdpSocket};

const VIRTUAL_ADAPTER_KEYWORDS: &[&str] = &[
    "vethernet",
    "wsl",
    "hyper-v",
    "virtualbox",
    "vmware",
    "zerotier",
    "tailscale",
    "wireguard",
    "tap-windows",
    "openvpn",
    "nordlynx",
    "proton",
    "radmin",
    "hamachi",
    "loopback",
    "bluetooth",
    "npcap",
    "wintun",
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LanInterface {
    pub name: String,
    pub description: String,
    pub ip: Ipv4Addr,
    pub is_primary: bool,
}

/// Determina si una interfaz corresponde a un adaptador virtual, VPN o loopback.
pub fn is_virtual_adapter(name: &str, description: &str) -> bool {
    let name_lower = name.to_ascii_lowercase();
    let desc_lower = description.to_ascii_lowercase();
    VIRTUAL_ADAPTER_KEYWORDS
        .iter()
        .any(|kw| name_lower.contains(kw) || desc_lower.contains(kw))
}

/// Consulta la tabla de enrutamiento del SO para determinar la IP saliente principal.
/// En UDP `connect` no se transmite ningún paquete de red.
pub fn detect_primary_outbound_ip() -> Option<Ipv4Addr> {
    let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("8.8.8.8:80").ok()?;
    match socket.local_addr().ok()?.ip() {
        std::net::IpAddr::V4(ip) if !ip.is_loopback() && !ip.is_unspecified() => Some(ip),
        _ => None,
    }
}

/// Indica si la IP pertenece a la subred típica de red compartida / hotspot de Windows (`192.168.137.x`).
pub fn is_shared_hotspot_ip(ip: Ipv4Addr) -> bool {
    matches!(ip.octets(), [192, 168, 137, _])
}

/// Devuelve el prefijo de subred /24 de una IPv4 (ej. `"192.168.137."`).
pub fn ipv4_subnet_prefix(ip: Ipv4Addr) -> String {
    let o = ip.octets();
    format!("{}.{}.{}.", o[0], o[1], o[2])
}

/// Ordena las interfaces candidatas priorizando `preferred`, luego redes LAN normales
/// por encima de `192.168.137.x` (hotspot/ICS de Windows), luego `primary_outbound` y RFC1918.
pub fn sort_lan_interfaces(
    list: &mut Vec<LanInterface>,
    preferred: Option<Ipv4Addr>,
    primary_outbound: Option<Ipv4Addr>,
) {
    list.sort_by_key(|iface| {
        let is_pref = preferred == Some(iface.ip);
        let is_shared = is_shared_hotspot_ip(iface.ip);
        let is_outbound = primary_outbound == Some(iface.ip);
        let is_rfc1918 = iface.ip.is_private();
        let rank_prefix = match iface.ip.octets() {
            [192, 168, _, _] => 0u8,
            [10, _, _, _] => 1u8,
            [172, b, _, _] if (16..=31).contains(&b) => 2u8,
            _ => 3u8,
        };
        (
            !is_pref,
            is_shared,
            !is_outbound,
            !is_rfc1918,
            rank_prefix,
            iface.ip.octets(),
        )
    });

    list.dedup_by_key(|i| i.ip);
    for (idx, iface) in list.iter_mut().enumerate() {
        iface.is_primary = idx == 0;
    }
}

/// Lista las interfaces IPv4 candidatas para el código QR LAN, ordenadas por prioridad:
/// 1. `preferred_lan_ip` (si el usuario eligió una y sigue activa)
/// 2. Redes LAN normales por encima de `192.168.137.x` (red compartida / hotspot de Windows)
/// 3. IP principal de salida hacia la red local
/// 4. Redes privadas RFC1918 (192.168.x.x, 10.x.x.x, 172.16–31.x.x)
pub fn list_lan_interfaces(preferred_lan_ip: Option<&str>) -> Vec<LanInterface> {
    let primary_outbound = detect_primary_outbound_ip();
    let preferred = preferred_lan_ip.and_then(|s| s.parse::<Ipv4Addr>().ok());

    let mut list = enumerate_physical_ipv4_adapters();
    if list.is_empty() {
        if let Some(ip) = primary_outbound {
            if ip.is_private() {
                list.push(LanInterface {
                    name: "LAN".to_string(),
                    description: "Interfaz principal".to_string(),
                    ip,
                    is_primary: true,
                });
            }
        }
    }

    sort_lan_interfaces(&mut list, preferred, primary_outbound);
    list
}

#[cfg(windows)]
fn enumerate_physical_ipv4_adapters() -> Vec<LanInterface> {
    use windows_sys::Win32::Foundation::{ERROR_BUFFER_OVERFLOW, NO_ERROR};
    use windows_sys::Win32::NetworkManagement::IpHelper::{
        GetAdaptersAddresses, GAA_FLAG_SKIP_ANYCAST, GAA_FLAG_SKIP_DNS_SERVER,
        GAA_FLAG_SKIP_MULTICAST, IP_ADAPTER_ADDRESSES_LH,
    };
    use windows_sys::Win32::Networking::WinSock::{AF_INET, SOCKADDR_IN};

    const IF_OPER_STATUS_UP: i32 = 1;
    const IF_TYPE_SOFTWARE_LOOPBACK: u32 = 24;
    const IF_TYPE_TUNNEL: u32 = 131;

    let flags = GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST | GAA_FLAG_SKIP_DNS_SERVER;
    let mut size: u32 = 16 * 1024;
    let mut buffer: Vec<u8> = vec![0u8; size as usize];

    unsafe {
        let mut ret = GetAdaptersAddresses(
            AF_INET as u32,
            flags,
            std::ptr::null(),
            buffer.as_mut_ptr() as *mut IP_ADAPTER_ADDRESSES_LH,
            &mut size,
        );

        if ret == ERROR_BUFFER_OVERFLOW {
            buffer.resize(size as usize, 0);
            ret = GetAdaptersAddresses(
                AF_INET as u32,
                flags,
                std::ptr::null(),
                buffer.as_mut_ptr() as *mut IP_ADAPTER_ADDRESSES_LH,
                &mut size,
            );
        }

        if ret != NO_ERROR {
            return Vec::new();
        }

        let mut results = Vec::new();
        let mut adapter = buffer.as_ptr() as *const IP_ADAPTER_ADDRESSES_LH;
        while !adapter.is_null() {
            let a = &*adapter;
            if a.OperStatus == IF_OPER_STATUS_UP
                && a.IfType != IF_TYPE_SOFTWARE_LOOPBACK
                && a.IfType != IF_TYPE_TUNNEL
            {
                let name = pwstr_to_string(a.FriendlyName);
                let description = pwstr_to_string(a.Description);
                if !is_virtual_adapter(&name, &description) {
                    let mut unicast = a.FirstUnicastAddress;
                    while !unicast.is_null() {
                        let u = &*unicast;
                        let sock = u.Address.lpSockaddr;
                        if !sock.is_null() && (*sock).sa_family == AF_INET {
                            let sock_in = &*(sock as *const SOCKADDR_IN);
                            let ip = Ipv4Addr::from(sock_in.sin_addr.S_un.S_addr.to_ne_bytes());
                            if !ip.is_loopback() && !ip.is_link_local() && !ip.is_unspecified() {
                                results.push(LanInterface {
                                    name: name.clone(),
                                    description: description.clone(),
                                    ip,
                                    is_primary: false,
                                });
                            }
                        }
                        unicast = u.Next;
                    }
                }
            }
            adapter = a.Next;
        }
        results
    }
}

#[cfg(windows)]
unsafe fn pwstr_to_string(ptr: *const u16) -> String {
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;

    if ptr.is_null() {
        return String::new();
    }
    let mut len = 0usize;
    while *ptr.add(len) != 0 {
        len += 1;
    }
    let slice = std::slice::from_raw_parts(ptr, len);
    OsString::from_wide(slice).to_string_lossy().into_owned()
}

#[cfg(not(windows))]
fn enumerate_physical_ipv4_adapters() -> Vec<LanInterface> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_virtual_and_vpn_adapters() {
        assert!(is_virtual_adapter("vEthernet (WSL)", "Hyper-V Virtual Ethernet Adapter"));
        assert!(is_virtual_adapter("Tailscale", "Tailscale Tunnel"));
        assert!(is_virtual_adapter("wg0", "WireGuard Tunnel"));
        assert!(is_virtual_adapter("VMware Network Adapter VMnet8", ""));
        assert!(is_virtual_adapter("Ethernet 2", "VirtualBox Host-Only Ethernet Adapter"));
        assert!(is_virtual_adapter("ZeroTier One", ""));

        assert!(!is_virtual_adapter("Wi-Fi", "Intel(R) Wi-Fi 6 AX201 160MHz"));
        assert!(!is_virtual_adapter("Ethernet", "Realtek PCIe GbE Family Controller"));
    }

    #[test]
    fn deprioritizes_windows_shared_hotspot_subnet_unless_only_or_preferred() {
        assert!(is_shared_hotspot_ip(Ipv4Addr::new(192, 168, 137, 226)));
        assert!(!is_shared_hotspot_ip(Ipv4Addr::new(192, 168, 1, 15)));
        assert_eq!(
            ipv4_subnet_prefix(Ipv4Addr::new(192, 168, 137, 226)),
            "192.168.137."
        );

        let mut list = vec![
            LanInterface {
                name: "Ethernet".to_string(),
                description: "ICS".to_string(),
                ip: Ipv4Addr::new(192, 168, 137, 1),
                is_primary: false,
            },
            LanInterface {
                name: "Wi-Fi".to_string(),
                description: "Intel".to_string(),
                ip: Ipv4Addr::new(192, 168, 1, 15),
                is_primary: false,
            },
        ];
        sort_lan_interfaces(&mut list, None, Some(Ipv4Addr::new(192, 168, 137, 1)));
        assert_eq!(list[0].ip, Ipv4Addr::new(192, 168, 1, 15));
        assert!(list[0].is_primary);
        assert_eq!(list[1].ip, Ipv4Addr::new(192, 168, 137, 1));
        assert!(!list[1].is_primary);

        // Respeta preferencia manual explícita si el usuario la eligió.
        sort_lan_interfaces(
            &mut list,
            Some(Ipv4Addr::new(192, 168, 137, 1)),
            Some(Ipv4Addr::new(192, 168, 1, 15)),
        );
        assert_eq!(list[0].ip, Ipv4Addr::new(192, 168, 137, 1));

        // Si es la única interfaz disponible, la conserva.
        let mut single = vec![LanInterface {
            name: "Ethernet".to_string(),
            description: "ICS".to_string(),
            ip: Ipv4Addr::new(192, 168, 137, 226),
            is_primary: false,
        }];
        sort_lan_interfaces(&mut single, None, Some(Ipv4Addr::new(192, 168, 137, 226)));
        assert_eq!(single.len(), 1);
        assert_eq!(single[0].ip, Ipv4Addr::new(192, 168, 137, 226));
        assert!(single[0].is_primary);
    }
}
