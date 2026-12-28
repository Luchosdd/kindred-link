use crate::config::AppConfig;
use crate::core::engine::LambEngine;
use crate::core::state::GameflowPhase;
use crate::transport::auth::AuthManager;
use crate::transport::net_ip::list_lan_interfaces;
use crate::ui::autostart;
use crate::ui::clipboard::copy_text_to_clipboard;
use crate::ui::qr_model::QrPopupModel;
use crate::ui::qr_popup::{close_qr_popup, show_or_focus_qr_popup, PopupView};
use crate::ui::{make_int_resource, to_wide};
use crate::updater;
use std::path::PathBuf;
use std::sync::{Arc, RwLock};
use tokio::sync::Notify;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY,
    NOTIFYICONDATAW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyIcon, DestroyMenu,
    DestroyWindow, DispatchMessageW, GetCursorPos, GetMessageW, GetWindowLongPtrW, LoadImageW, PostMessageW,
    PostQuitMessage, RegisterClassW, SetForegroundWindow, SetWindowLongPtrW, TrackPopupMenu,
    TranslateMessage, GWLP_USERDATA, HICON, IMAGE_ICON, LR_DEFAULTSIZE, MF_CHECKED, MF_GRAYED,
    MF_SEPARATOR, MF_STRING, MF_UNCHECKED, MSG, TPM_BOTTOMALIGN, TPM_LEFTALIGN, TPM_RIGHTBUTTON,
    WM_APP, WM_CLOSE, WM_COMMAND, WM_DESTROY, WM_LBUTTONUP, WM_NCDESTROY, WM_NULL, WM_RBUTTONUP,
    WNDCLASSW,
};

pub const TRAY_CLASS_NAME: &str = "KindredLinkTrayWindow";
const TRAY_ICON_ID: u32 = 1;
const WM_TRAY_CALLBACK: u32 = WM_APP + 1;
pub const WM_STATE_UPDATED: u32 = WM_APP + 2;
pub const WM_BRING_TO_FRONT: u32 = WM_APP + 3;

const IDM_OPEN_QR: usize = 1001;
const IDM_COPY_LINK: usize = 1002;
const IDM_REVOKE_ALL: usize = 1003;
const IDM_TOGGLE_AUTOSTART: usize = 1004;
const IDM_EXIT: usize = 1005;
const IDM_OPEN_SETTINGS: usize = 1006;
const IDM_OPEN_STATUS: usize = 1007;
const IDM_COPY_DIAGNOSTICS: usize = 1008;

pub struct TrayAppState {
    pub engine: Arc<LambEngine>,
    pub auth: Arc<AuthManager>,
    pub data_dir: PathBuf,
    pub config: Arc<RwLock<AppConfig>>,
    pub port: u16,
    pub shutdown: Arc<Notify>,
    pub rt_handle: tokio::runtime::Handle,
    icon_active: HICON,
    icon_idle: HICON,
}

/// Ejecuta el loop bloqueante nativo de la bandeja del sistema en el hilo principal.
/// Consume ~0.0% de CPU en reposo (sin polling).
pub fn run_tray_app(
    engine: Arc<LambEngine>,
    auth: Arc<AuthManager>,
    data_dir: PathBuf,
    config: Arc<RwLock<AppConfig>>,
    port: u16,
    shutdown: Arc<Notify>,
    rt_handle: &tokio::runtime::Handle,
) -> Result<(), String> {
    unsafe {
        let hinstance = GetModuleHandleW(std::ptr::null());
        let class_name = to_wide(TRAY_CLASS_NAME);

        let wc = WNDCLASSW {
            style: 0,
            lpfnWndProc: Some(tray_wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinstance,
            hIcon: std::ptr::null_mut(),
            hCursor: std::ptr::null_mut(),
            hbrBackground: std::ptr::null_mut(),
            lpszMenuName: std::ptr::null(),
            lpszClassName: class_name.as_ptr(),
        };
        RegisterClassW(&wc);

        let title = to_wide("Lamb Tray");
        let hwnd = CreateWindowExW(
            0,
            class_name.as_ptr(),
            title.as_ptr(),
            0,
            0,
            0,
            0,
            0,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            hinstance,
            std::ptr::null(),
        );
        if hwnd.is_null() {
            return Err("no se pudo crear la ventana oculta del tray".to_string());
        }

        let icon_active = LoadImageW(
            hinstance,
            make_int_resource(1),
            IMAGE_ICON,
            0,
            0,
            LR_DEFAULTSIZE,
        ) as HICON;
        let icon_idle = LoadImageW(
            hinstance,
            make_int_resource(2),
            IMAGE_ICON,
            0,
            0,
            LR_DEFAULTSIZE,
        ) as HICON;

        let state = Box::new(TrayAppState {
            engine: Arc::clone(&engine),
            auth,
            data_dir,
            config,
            port,
            shutdown: Arc::clone(&shutdown),
            rt_handle: rt_handle.clone(),
            icon_active,
            icon_idle,
        });
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, Box::into_raw(state) as isize);

        add_tray_icon(hwnd, icon_idle, "Lamb — Esperando cliente de LoL");

        // Tarea reactiva que avisa al tray solo cuando cambia la conexión o la fase de LoL.
        let mut rx = engine.subscribe_state();
        let watcher_shutdown = Arc::clone(&shutdown);
        let hwnd_addr = hwnd as isize;
        rt_handle.spawn(async move {
            let mut last = (false, GameflowPhase::Disconnected);
            loop {
                let current = {
                    let s = rx.borrow();
                    (s.lcu_connected, s.phase.clone())
                };
                if current != last {
                    last = current;
                    PostMessageW(hwnd_addr as HWND, WM_STATE_UPDATED, 0, 0);
                }
                tokio::select! {
                    _ = watcher_shutdown.notified() => break,
                    res = rx.changed() => {
                        if res.is_err() {
                            break;
                        }
                    }
                }
            }
        });

        let mut msg = std::mem::zeroed::<MSG>();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }

    Ok(())
}

unsafe extern "system" fn tray_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_TRAY_CALLBACK => {
            let event = (lparam & 0xFFFF) as u32;
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const TrayAppState;
            if !ptr.is_null() {
                if event == WM_LBUTTONUP {
                    let state = &*ptr;
                    let initial_view = if state.auth.device_count() > 0 {
                        PopupView::Status
                    } else {
                        PopupView::Qr
                    };
                    show_or_focus_qr_popup(
                        Arc::clone(&state.engine),
                        Arc::clone(&state.auth),
                        state.data_dir.clone(),
                        Arc::clone(&state.config),
                        state.port,
                        state.rt_handle.clone(),
                        hwnd,
                        initial_view,
                    );
                } else if event == WM_RBUTTONUP {
                    show_context_menu(hwnd, &*ptr);
                }
            }
            0
        }
        WM_STATE_UPDATED => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const TrayAppState;
            if !ptr.is_null() {
                let state = &*ptr;
                let snap = state.engine.snapshot();
                let (icon, tooltip) = if snap.lcu_connected {
                    let tip = format!("Lamb — LoL conectado ({})", phase_label_es(&snap.phase));
                    (state.icon_active, tip)
                } else {
                    (state.icon_idle, "Lamb — Esperando cliente de LoL".to_string())
                };
                modify_tray_icon(hwnd, icon, &tooltip);
            }
            0
        }
        WM_BRING_TO_FRONT => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const TrayAppState;
            if !ptr.is_null() {
                let state = &*ptr;
                let initial_view = if state.auth.device_count() > 0 {
                    PopupView::Status
                } else {
                    PopupView::Qr
                };
                show_or_focus_qr_popup(
                    Arc::clone(&state.engine),
                    Arc::clone(&state.auth),
                    state.data_dir.clone(),
                    Arc::clone(&state.config),
                    state.port,
                    state.rt_handle.clone(),
                    hwnd,
                    initial_view,
                );
            }
            0
        }
        WM_COMMAND => {
            let id = wparam & 0xFFFF;
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const TrayAppState;
            if !ptr.is_null() {
                let state = &*ptr;
                match id {
                    IDM_OPEN_STATUS => {
                        show_or_focus_qr_popup(
                            Arc::clone(&state.engine),
                            Arc::clone(&state.auth),
                            state.data_dir.clone(),
                            Arc::clone(&state.config),
                            state.port,
                            state.rt_handle.clone(),
                            hwnd,
                            PopupView::Status,
                        );
                    }
                    IDM_OPEN_QR => {
                        show_or_focus_qr_popup(
                            Arc::clone(&state.engine),
                            Arc::clone(&state.auth),
                            state.data_dir.clone(),
                            Arc::clone(&state.config),
                            state.port,
                            state.rt_handle.clone(),
                            hwnd,
                            PopupView::Qr,
                        );
                    }
                    IDM_OPEN_SETTINGS => {
                        show_or_focus_qr_popup(
                            Arc::clone(&state.engine),
                            Arc::clone(&state.auth),
                            state.data_dir.clone(),
                            Arc::clone(&state.config),
                            state.port,
                            state.rt_handle.clone(),
                            hwnd,
                            PopupView::Settings,
                        );
                    }
                    IDM_COPY_LINK => {
                        let preferred = state
                            .config
                            .read()
                            .ok()
                            .and_then(|c| c.preferred_lan_ip.clone());
                        let challenge = state.auth.create_pairing_challenge();
                        let interfaces = list_lan_interfaces(preferred.as_deref());
                        let model = QrPopupModel::new(
                            interfaces,
                            preferred.as_deref(),
                            state.port,
                            challenge,
                        );
                        let _ = copy_text_to_clipboard(&model.current_url());
                    }
                    IDM_COPY_DIAGNOSTICS => {
                        let snap = state.engine.snapshot();
                        let preferred = state
                            .config
                            .read()
                            .ok()
                            .and_then(|c| c.preferred_lan_ip.clone());
                        let interfaces = list_lan_interfaces(preferred.as_deref());
                        let primary_iface = interfaces
                            .first()
                            .map(|i| format!("{} ({})", i.name, i.ip))
                            .unwrap_or_else(|| "Ninguna detectada".to_string());
                        let summary = format_diagnostics_summary(
                            updater::CURRENT_VERSION,
                            snap.lcu_connected,
                            phase_label_es(&snap.phase),
                            snap.client_version.as_deref(),
                            snap.ddragon_version.as_deref(),
                            &snap.locale,
                            &primary_iface,
                            interfaces.len(),
                            state.port,
                            state.auth.device_count(),
                            state.engine.last_error().as_deref(),
                        );
                        let _ = copy_text_to_clipboard(&summary);
                    }
                    IDM_REVOKE_ALL => {
                        let _ = state.auth.revoke_all();
                    }
                    IDM_TOGGLE_AUTOSTART => {
                        let next = !autostart::is_autostart_enabled();
                        let _ = autostart::set_autostart_enabled(next);
                    }
                    IDM_EXIT => {
                        PostMessageW(hwnd, WM_CLOSE, 0, 0);
                    }
                    _ => {}
                }
            }
            0
        }
        WM_CLOSE => {
            close_qr_popup();
            remove_tray_icon(hwnd);
            DestroyWindow(hwnd);
            0
        }
        WM_DESTROY => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const TrayAppState;
            if !ptr.is_null() {
                (*ptr).shutdown.notify_waiters();
            }
            PostQuitMessage(0);
            0
        }
        WM_NCDESTROY => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut TrayAppState;
            if !ptr.is_null() {
                if !(*ptr).icon_active.is_null() {
                    DestroyIcon((*ptr).icon_active);
                }
                if !(*ptr).icon_idle.is_null() {
                    DestroyIcon((*ptr).icon_idle);
                }
                drop(Box::from_raw(ptr));
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            }
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe fn show_context_menu(hwnd: HWND, state: &TrayAppState) {
    let menu = CreatePopupMenu();
    if menu.is_null() {
        return;
    }

    let snap = state.engine.snapshot();
    let status_text = if snap.lcu_connected {
        format!(
            "Lamb v{} · LoL conectado ({})",
            updater::CURRENT_VERSION,
            phase_label_es(&snap.phase)
        )
    } else {
        format!(
            "Lamb v{} · LoL no detectado — en espera",
            updater::CURRENT_VERSION
        )
    };
    let devices = state.auth.device_count();
    let devices_text = format!("Dispositivos vinculados: {devices}");

    append_item(menu, MF_STRING | MF_GRAYED, 0, &status_text);
    append_item(menu, MF_STRING | MF_GRAYED, 0, &devices_text);
    AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
    if devices > 0 {
        append_item(menu, MF_STRING, IDM_OPEN_STATUS, "Estado y dispositivos...");
        append_item(menu, MF_STRING, IDM_OPEN_QR, "Vincular otro celular (QR)...");
    } else {
        append_item(menu, MF_STRING, IDM_OPEN_QR, "Vincular celular (QR)...");
    }
    append_item(menu, MF_STRING, IDM_OPEN_SETTINGS, "Ajustes...");
    append_item(menu, MF_STRING, IDM_COPY_LINK, "Copiar enlace de vinculación");
    append_item(menu, MF_STRING, IDM_COPY_DIAGNOSTICS, "Copiar diagnóstico");
    let revoke_flags = if devices > 0 {
        MF_STRING
    } else {
        MF_STRING | MF_GRAYED
    };
    append_item(
        menu,
        revoke_flags,
        IDM_REVOKE_ALL,
        "Revocar dispositivos vinculados",
    );
    let autostart_flags = MF_STRING
        | if autostart::is_autostart_enabled() {
            MF_CHECKED
        } else {
            MF_UNCHECKED
        };
    append_item(menu, autostart_flags, IDM_TOGGLE_AUTOSTART, "Iniciar con Windows");
    AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
    append_item(menu, MF_STRING, IDM_EXIT, "Salir");

    let mut pt = POINT::default();
    GetCursorPos(&mut pt);
    SetForegroundWindow(hwnd);
    TrackPopupMenu(
        menu,
        TPM_LEFTALIGN | TPM_BOTTOMALIGN | TPM_RIGHTBUTTON,
        pt.x,
        pt.y,
        0,
        hwnd,
        std::ptr::null(),
    );
    PostMessageW(hwnd, WM_NULL, 0, 0);
    DestroyMenu(menu);
}

unsafe fn append_item(menu: *mut std::ffi::c_void, flags: u32, id: usize, text: &str) {
    let wide = to_wide(text);
    AppendMenuW(menu, flags, id, wide.as_ptr());
}

unsafe fn build_notify_icon_data(hwnd: HWND, icon: HICON, tooltip: &str) -> NOTIFYICONDATAW {
    let mut nid = std::mem::zeroed::<NOTIFYICONDATAW>();
    nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
    nid.hWnd = hwnd;
    nid.uID = TRAY_ICON_ID;
    nid.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
    nid.uCallbackMessage = WM_TRAY_CALLBACK;
    nid.hIcon = icon;
    let tip_wide = to_wide(tooltip);
    let max_len = nid.szTip.len() - 1;
    let copy_len = tip_wide.len().saturating_sub(1).min(max_len);
    nid.szTip[..copy_len].copy_from_slice(&tip_wide[..copy_len]);
    nid.szTip[copy_len] = 0;
    nid
}

unsafe fn add_tray_icon(hwnd: HWND, icon: HICON, tooltip: &str) {
    let nid = build_notify_icon_data(hwnd, icon, tooltip);
    Shell_NotifyIconW(NIM_ADD, &nid);
}

unsafe fn modify_tray_icon(hwnd: HWND, icon: HICON, tooltip: &str) {
    let nid = build_notify_icon_data(hwnd, icon, tooltip);
    Shell_NotifyIconW(NIM_MODIFY, &nid);
}

unsafe fn remove_tray_icon(hwnd: HWND) {
    let mut nid = std::mem::zeroed::<NOTIFYICONDATAW>();
    nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
    nid.hWnd = hwnd;
    nid.uID = TRAY_ICON_ID;
    Shell_NotifyIconW(NIM_DELETE, &nid);
}

fn phase_label_es(phase: &GameflowPhase) -> &str {
    match phase {
        GameflowPhase::Disconnected => "Desconectado",
        GameflowPhase::None => "Inicio",
        GameflowPhase::Lobby => "En lobby",
        GameflowPhase::Matchmaking => "Buscando partida",
        GameflowPhase::ReadyCheck => "Partida encontrada",
        GameflowPhase::ChampSelect => "Selección de campeones",
        GameflowPhase::InProgress => "En partida",
        GameflowPhase::Reconnect => "Reconectar",
        GameflowPhase::WaitingForStats => "Esperando estadísticas",
        GameflowPhase::EndOfGame => "Fin de partida",
        GameflowPhase::Unknown(s) => s.as_str(),
    }
}

/// Genera un resumen de diagnóstico sin tokens, contraseñas ni datos personales.
#[allow(clippy::too_many_arguments)]
pub fn format_diagnostics_summary(
    lamb_version: &str,
    lcu_connected: bool,
    phase_label: &str,
    client_version: Option<&str>,
    ddragon_version: Option<&str>,
    locale: &str,
    lan_interface: &str,
    lan_count: usize,
    port: u16,
    device_count: usize,
    last_error: Option<&str>,
) -> String {
    let lcu_status = if lcu_connected {
        format!("Conectado ({phase_label})")
    } else {
        "No detectado (en espera)".to_string()
    };
    let lol_ver = client_version.unwrap_or("—");
    let dd_ver = ddragon_version.unwrap_or("—");
    let err = last_error.unwrap_or("Ninguno");

    format!(
        "kindred-link · Diagnóstico Lamb\n\
         Versión Lamb: v{lamb_version}\n\
         LCU: {lcu_status}\n\
         Cliente LoL: {lol_ver}\n\
         Data Dragon: {dd_ver} ({locale})\n\
         Red LAN: {lan_interface} · puerto {port} ({lan_count} interfaz/ces)\n\
         Dispositivos vinculados: {device_count}\n\
         Último error: {err}"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_sanitized_diagnostics_summary() {
        let out = format_diagnostics_summary(
            "0.1.0",
            false,
            "Desconectado",
            None,
            Some("16.24.1"),
            "es_MX",
            "Ethernet (192.168.1.15)",
            1,
            35190,
            1,
            Some("Cliente LoL no detectado"),
        );
        assert!(out.contains("Versión Lamb: v0.1.0"));
        assert!(out.contains("LCU: No detectado (en espera)"));
        assert!(out.contains("Ethernet (192.168.1.15) · puerto 35190"));
        assert!(out.contains("Dispositivos vinculados: 1"));
        assert!(out.contains("Último error: Cliente LoL no detectado"));
        assert!(!out.contains("token"));
        assert!(!out.contains("password"));
    }
}
