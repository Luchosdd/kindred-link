pub mod autostart;
pub mod clipboard;
pub mod firewall;
#[cfg(windows)]
pub mod gdiplus;
pub mod qr_model;
#[cfg(windows)]
pub mod qr_popup;
#[cfg(windows)]
pub mod tray;

#[cfg(windows)]
pub(crate) fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(windows)]
pub(crate) fn make_int_resource(id: u16) -> *const u16 {
    std::ptr::without_provenance(id as usize)
}
