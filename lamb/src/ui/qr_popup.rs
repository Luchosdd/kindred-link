use crate::config::{locale_region_label, save_config, AppConfig, FlashSlot, SUPPORTED_LOCALES};
use crate::core::activity::{ActivityEntry, ActivityOutcome};
use crate::core::engine::LambEngine;
use crate::core::state::{unix_now_ms, GameflowPhase};
use crate::ddragon::cache::format_bytes_es;
use crate::transport::auth::{AuthEvent, AuthManager, PublicPairedDevice};
use crate::transport::net_ip::{ipv4_subnet_prefix, is_shared_hotspot_ip, list_lan_interfaces};
use crate::ui::autostart;
use crate::ui::clipboard::copy_text_to_clipboard;
use crate::ui::firewall;
use crate::ui::gdiplus::{rgb, to_colorref, GpCanvas};
use crate::ui::qr_model::QrPopupModel;
use crate::ui::{make_int_resource, to_wide};
use crate::updater::{self, ReleaseInfo, UpdateCheckResult};
use std::ffi::c_void;
use std::path::PathBuf;
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use tokio::sync::Notify;
use windows_sys::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, CreateFontW, DeleteDC,
    DeleteObject, DrawTextW, EndPaint, GetDC, GetDeviceCaps, InvalidateRect, ReleaseDC,
    SelectObject, SetBkMode, SetTextColor, CLEARTYPE_QUALITY, DT_CENTER, DT_END_ELLIPSIS,
    DT_LEFT, DT_SINGLELINE, DT_VCENTER, DT_WORDBREAK, FW_MEDIUM, FW_NORMAL, FW_SEMIBOLD,
    LOGPIXELSX, PAINTSTRUCT, SRCCOPY, TRANSPARENT,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AdjustWindowRectEx, CreateWindowExW, DefWindowProcW, DestroyIcon, DestroyWindow, DrawIconEx,
    GetSystemMetrics, GetWindowLongPtrW, KillTimer, LoadCursorW, LoadImageW, PostMessageW,
    RegisterClassW, SetCursor, SetForegroundWindow, SetTimer, SetWindowLongPtrW, SetWindowPos,
    ShowWindow, DI_NORMAL, GWLP_USERDATA, HICON, IDC_ARROW, IDC_HAND, IMAGE_ICON, SM_CXSCREEN,
    SM_CYSCREEN, SWP_NOMOVE, SWP_NOZORDER, SW_SHOWNORMAL, WM_APP, WM_CLOSE, WM_DESTROY,
    WM_ERASEBKGND, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_NCDESTROY, WM_PAINT,
    WM_SETCURSOR, WM_TIMER, WNDCLASSW, WS_CAPTION, WS_OVERLAPPED, WS_SYSMENU,
};

const POPUP_CLASS_NAME: &str = "KindredLinkQrPopup";
const TIMER_REFRESH_ID: usize = 1;
const WM_UPDATE_RESULT: u32 = WM_APP + 10;
const WM_POPUP_REFRESH: u32 = WM_APP + 11;
const WM_RESCAN_RESULT: u32 = WM_APP + 12;
const WM_CACHE_RESULT: u32 = WM_APP + 13;
const WM_MOUSELEAVE_MSG: u32 = 0x02A3;

const DWMWA_CAPTION_COLOR: u32 = 35;
const DWMWA_TEXT_COLOR: u32 = 36;

// Tamaño lógico único para las 3 vistas (escalado por DPI)
const BASE_CLIENT_W: i32 = 380;
const BASE_CLIENT_H: i32 = 520;
const BASE_CLIENT_H_EXPANDED: i32 = 660;
const MAX_VISIBLE_DEVICES: usize = 4;
const MAX_VISIBLE_LOG_ROWS: usize = 6;

// Paleta clara Kindred refinada (ARGB para GDI+)
const C_BG: u32 = rgb(0xF6, 0xF5, 0xFA); // #F6F5FA
const C_SURFACE: u32 = rgb(0xFF, 0xFF, 0xFF); // #FFFFFF
const C_LOG_SURFACE: u32 = rgb(0xFA, 0xF9, 0xFC); // #FAF9FC
const C_BORDER: u32 = rgb(0xE5, 0xE1, 0xEE); // #E5E1EE
const C_DIVIDER: u32 = rgb(0xEA, 0xE6, 0xF2); // #EAE6F2
const C_INK: u32 = rgb(0x1A, 0x0F, 0x24); // #1A0F24
const C_MUTED: u32 = rgb(0x5E, 0x52, 0x70); // #5E5270
const C_SUBTLE: u32 = rgb(0x7B, 0x6F, 0x8E); // #7B6F8E

const C_PRIMARY: u32 = rgb(0x2E, 0x15, 0x45); // #2E1545 (violeta profundo Kindred)
const C_PRIMARY_HOVER: u32 = rgb(0x3D, 0x1D, 0x5A); // #3D1D5A
const C_PRIMARY_PRESS: u32 = rgb(0x1E, 0x0C, 0x2E); // #1E0C2E

const C_SEC_HOVER: u32 = rgb(0xF2, 0xEF, 0xF8); // #F2EFF8
const C_SEC_PRESS: u32 = rgb(0xE8, 0xE3, 0xF2); // #E8E3F2
const C_SEC_BORDER: u32 = rgb(0xDD, 0xD6, 0xEA); // #DDD6EA

const C_DANGER_BG: u32 = rgb(0xFF, 0xF5, 0xF6); // #FFF5F6
const C_DANGER_HOVER: u32 = rgb(0xFE, 0xEC, 0xEF); // #FEECEF
const C_DANGER_PRESS: u32 = rgb(0xFC, 0xDC, 0xE2); // #FCDCE2
const C_DANGER_BORDER: u32 = rgb(0xF6, 0xCF, 0xD6); // #F6CFD6
const C_DANGER_INK: u32 = rgb(0xBE, 0x12, 0x3C); // #BE123C

const C_WARN_BG: u32 = rgb(0xFE, 0xF7, 0xE6); // #FEF7E6
const C_WARN_BORDER: u32 = rgb(0xF5, 0xCB, 0x7A); // #F5CB7A
const C_WARN_INK: u32 = rgb(0x92, 0x40, 0x0E); // #92400E

const C_OK: u32 = rgb(0x10, 0xB9, 0x81); // #10B981
const C_OK_TEXT: u32 = rgb(0x05, 0x96, 0x69); // #059669
const C_OK_HALO: u32 = rgb(0xD1, 0xFA, 0xE5); // #D1FAE5
const C_IDLE_DOT: u32 = rgb(0x9C, 0x93, 0xAB); // #9C93AB
const C_IDLE_HALO: u32 = rgb(0xEC, 0xE8, 0xF3); // #ECE8F3
const C_SWITCH_OFF: u32 = rgb(0xD5, 0xCE, 0xE0); // #D5CEE0
const C_SWITCH_OFF_HOVER: u32 = rgb(0xC6, 0xBD, 0xD5); // #C6BDD5
const C_WHITE: u32 = rgb(0xFF, 0xFF, 0xFF);
const C_VERSION_BG: u32 = rgb(0xEC, 0xE8, 0xF4);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PopupView {
    Status,
    Qr,
    Settings,
    Help,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SettingsTab {
    General,
    LolAndData,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HitAction {
    ToggleSettings,
    CopyLink,
    NewCode,
    SelectInterface(usize),
    RefreshInterfaces,
    DismissIpWarning,
    PairAnother,
    RevokeAll,
    RescanLol,
    ToggleLog,
    SelectSettingsTab(SettingsTab),
    ToggleAutostart,
    SetFlashSlot(FlashSlot),
    SetLocale(&'static str),
    OpenDataDir,
    ClearCache,
    CheckUpdate,
    InstallUpdate,
    OpenHelp,
    AllowFirewall,
    TestLocalBrowser,
    Unpair(usize),
}

#[derive(Clone)]
struct HitRegion {
    action: HitAction,
    rect: RECT,
}

#[derive(Debug, Clone)]
enum UpdateUiState {
    Idle,
    Checking,
    UpToDate,
    Available(ReleaseInfo),
    Downloading,
    Error(String),
}

/// Snapshot visual desacoplado de HWND para renderizado real y tests de vista previa.
struct SceneData<'a> {
    view: PopupView,
    settings_tab: SettingsTab,
    model: &'a QrPopupModel,
    lcu_connected: bool,
    phase_label: &'a str,
    devices: &'a [PublicPairedDevice],
    recent_activity: &'a [ActivityEntry],
    log_expanded: bool,
    rescan_busy: bool,
    rescan_feedback: Option<(String, bool)>,
    firewall_feedback: Option<(String, bool)>,
    cache_feedback: Option<(String, bool)>,
    cache_size_bytes: u64,
    data_dir_label: &'a str,
    pairing_banner: Option<String>,
    ip_change_notice: Option<(String, String)>,
    autostart_on: bool,
    flash_slot: FlashSlot,
    locale: &'a str,
    update_state: &'a UpdateUiState,
    hovered: Option<HitAction>,
    pressed: Option<HitAction>,
    logo_icon: HICON,
    now_ms: u64,
    scale: f32,
}

#[derive(Clone, Copy)]
enum BtnStyle {
    Primary,
    Secondary,
    Danger,
    Ghost,
}

static ACTIVE_POPUP_HWND: AtomicIsize = AtomicIsize::new(0);
static CLASS_REGISTERED: AtomicIsize = AtomicIsize::new(0);

/// Cierra la ventana emergente de Lamb si se encuentra abierta.
pub fn close_qr_popup() {
    let existing = ACTIVE_POPUP_HWND.load(Ordering::SeqCst);
    if existing != 0 {
        unsafe {
            DestroyWindow(existing as HWND);
        }
    }
}

struct PopupContext {
    view: PopupView,
    settings_tab: SettingsTab,
    model: QrPopupModel,
    engine: Arc<LambEngine>,
    auth: Arc<AuthManager>,
    data_dir: PathBuf,
    data_dir_label: String,
    config: Arc<RwLock<AppConfig>>,
    rt_handle: tokio::runtime::Handle,
    tray_hwnd: HWND,
    popup_shutdown: Arc<Notify>,
    update_state: Arc<Mutex<UpdateUiState>>,
    rescan_busy: bool,
    rescan_feedback: Arc<Mutex<Option<(String, bool, u64)>>>,
    firewall_feedback: Option<(String, bool, u64)>,
    cache_busy: bool,
    cache_size_bytes: u64,
    cache_feedback: Arc<Mutex<Option<(String, bool, u64)>>>,
    pairing_banner: Arc<Mutex<Option<(String, u64)>>>,
    visible_devices: Vec<PublicPairedDevice>,
    recent_activity: Vec<ActivityEntry>,
    log_expanded: bool,
    hit_regions: Vec<HitRegion>,
    hovered: Option<HitAction>,
    pressed: Option<HitAction>,
    tracking_mouse: bool,
    dpi_scale: f32,
    logo_icon: HICON,
}

fn logical_client_height(view: PopupView, log_expanded: bool) -> i32 {
    if view == PopupView::Status && log_expanded {
        BASE_CLIENT_H_EXPANDED
    } else {
        BASE_CLIENT_H
    }
}

fn scale_px(logical: i32, scale: f32) -> i32 {
    (logical as f32 * scale).round() as i32
}

fn scale_f(logical: f32, scale: f32) -> f32 {
    logical * scale
}

unsafe fn query_dpi_scale(hwnd: HWND) -> f32 {
    let hdc = GetDC(hwnd);
    if hdc.is_null() {
        return 1.0;
    }
    let dpi = GetDeviceCaps(hdc, LOGPIXELSX as i32).max(96);
    ReleaseDC(hwnd, hdc);
    dpi as f32 / 96.0
}

/// Abre la micro-ventana nativa GDI+ (Estado / QR / Ajustes) o la trae al frente si ya está abierta.
#[allow(clippy::too_many_arguments)]
pub fn show_or_focus_qr_popup(
    engine: Arc<LambEngine>,
    auth: Arc<AuthManager>,
    data_dir: PathBuf,
    config: Arc<RwLock<AppConfig>>,
    port: u16,
    rt_handle: tokio::runtime::Handle,
    tray_hwnd: HWND,
    initial_view: PopupView,
) {
    let effective_view = if initial_view == PopupView::Status && auth.device_count() == 0 {
        PopupView::Qr
    } else {
        initial_view
    };

    let existing = ACTIVE_POPUP_HWND.load(Ordering::SeqCst);
    if existing != 0 {
        let hwnd = existing as HWND;
        unsafe {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut PopupContext;
            if !ptr.is_null() {
                let ctx = &mut *ptr;
                ctx.view = effective_view;
                ctx.tray_hwnd = tray_hwnd;
                ctx.visible_devices = ctx.auth.list_devices();
                ctx.recent_activity = ctx.engine.recent_activity();
                ctx.hovered = None;
                ctx.pressed = None;
                if effective_view == PopupView::Qr {
                    refresh_qr_challenge(ctx);
                }
                sync_window_size(hwnd, ctx);
                InvalidateRect(hwnd, std::ptr::null(), 0);
            }
            ShowWindow(hwnd, SW_SHOWNORMAL);
            SetForegroundWindow(hwnd);
        }
        return;
    }

    let preferred = config
        .read()
        .ok()
        .and_then(|c| c.preferred_lan_ip.clone());
    let challenge = auth.create_pairing_challenge();
    let interfaces = list_lan_interfaces(preferred.as_deref());
    let model = QrPopupModel::new(interfaces, preferred.as_deref(), port, challenge);
    let visible_devices = auth.list_devices();
    let recent_activity = engine.recent_activity();

    unsafe {
        let hinstance = GetModuleHandleW(std::ptr::null());
        let class_name = to_wide(POPUP_CLASS_NAME);

        if CLASS_REGISTERED
            .compare_exchange(0, 1, Ordering::SeqCst, Ordering::SeqCst)
            .is_ok()
        {
            let icon =
                LoadImageW(hinstance, make_int_resource(1), IMAGE_ICON, 0, 0, 0) as HICON;

            let wc = WNDCLASSW {
                style: 0,
                lpfnWndProc: Some(popup_wnd_proc),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: hinstance,
                hIcon: icon,
                hCursor: LoadCursorW(std::ptr::null_mut(), IDC_ARROW),
                hbrBackground: std::ptr::null_mut(),
                lpszMenuName: std::ptr::null(),
                lpszClassName: class_name.as_ptr(),
            };
            RegisterClassW(&wc);
        }

        let dpi_scale = query_dpi_scale(std::ptr::null_mut());
        let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU;
        let client_w = scale_px(BASE_CLIENT_W, dpi_scale);
        let client_h = scale_px(logical_client_height(effective_view, false), dpi_scale);
        let mut rect = RECT {
            left: 0,
            top: 0,
            right: client_w,
            bottom: client_h,
        };
        AdjustWindowRectEx(&mut rect, style, 0, 0);
        let win_w = rect.right - rect.left;
        let win_h = rect.bottom - rect.top;
        let x = (GetSystemMetrics(SM_CXSCREEN) - win_w) / 2;
        let y = (GetSystemMetrics(SM_CYSCREEN) - win_h) / 2;

        let hwnd = CreateWindowExW(
            0,
            class_name.as_ptr(),
            to_wide("Lamb").as_ptr(),
            style,
            x,
            y,
            win_w,
            win_h,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            hinstance,
            std::ptr::null(),
        );
        if hwnd.is_null() {
            return;
        }

        // Barra de título clara integrada con #F6F5FA
        let dark_mode: i32 = 0;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
            &dark_mode as *const _ as *const _,
            std::mem::size_of::<i32>() as u32,
        );
        let caption_color: COLORREF = to_colorref(C_BG);
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_CAPTION_COLOR,
            &caption_color as *const _ as *const _,
            std::mem::size_of::<COLORREF>() as u32,
        );
        let text_color: COLORREF = to_colorref(C_INK);
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_TEXT_COLOR,
            &text_color as *const _ as *const _,
            std::mem::size_of::<COLORREF>() as u32,
        );

        let icon_px = scale_px(24, dpi_scale);
        let logo_icon =
            LoadImageW(hinstance, make_int_resource(1), IMAGE_ICON, icon_px, icon_px, 0) as HICON;

        let popup_shutdown = Arc::new(Notify::new());
        let pairing_banner = Arc::new(Mutex::new(None));
        let rescan_feedback = Arc::new(Mutex::new(None));

        let mut auth_rx = auth.subscribe();
        let mut state_rx = engine.subscribe_state();
        let mut activity_rx = engine.subscribe_activity();
        let watcher_shutdown = Arc::clone(&popup_shutdown);
        let watcher_banner = Arc::clone(&pairing_banner);
        let hwnd_addr = hwnd as isize;
        rt_handle.spawn(async move {
            loop {
                tokio::select! {
                    _ = watcher_shutdown.notified() => break,
                    ev = auth_rx.recv() => {
                        match ev {
                            Ok(AuthEvent::Paired { device_name, already_paired }) => {
                                let msg = if already_paired {
                                    "Este dispositivo ya estaba vinculado".to_string()
                                } else {
                                    format!("¡{device_name} vinculado!")
                                };
                                if let Ok(mut b) = watcher_banner.lock() {
                                    *b = Some((msg, unix_now_ms().saturating_add(4000)));
                                }
                                if ACTIVE_POPUP_HWND.load(Ordering::SeqCst) == hwnd_addr {
                                    PostMessageW(hwnd_addr as HWND, WM_POPUP_REFRESH, 1, 0);
                                }
                            }
                            Ok(AuthEvent::Revoked) => {
                                if ACTIVE_POPUP_HWND.load(Ordering::SeqCst) == hwnd_addr {
                                    PostMessageW(hwnd_addr as HWND, WM_POPUP_REFRESH, 0, 0);
                                }
                            }
                            Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {
                                if ACTIVE_POPUP_HWND.load(Ordering::SeqCst) == hwnd_addr {
                                    PostMessageW(hwnd_addr as HWND, WM_POPUP_REFRESH, 0, 0);
                                }
                            }
                            Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                        }
                    }
                    res = state_rx.changed() => {
                        if res.is_err() {
                            break;
                        }
                        if ACTIVE_POPUP_HWND.load(Ordering::SeqCst) == hwnd_addr {
                            PostMessageW(hwnd_addr as HWND, WM_POPUP_REFRESH, 0, 0);
                        }
                    }
                    res = activity_rx.changed() => {
                        if res.is_err() {
                            break;
                        }
                        if ACTIVE_POPUP_HWND.load(Ordering::SeqCst) == hwnd_addr {
                            PostMessageW(hwnd_addr as HWND, WM_POPUP_REFRESH, 0, 0);
                        }
                    }
                }
            }
        });

        let initial_cache_size = engine.ddragon().cache_size_bytes();
        let data_dir_label = format_data_dir_label(&data_dir);
        let cache_feedback = Arc::new(Mutex::new(None));

        let boxed = Box::new(PopupContext {
            view: effective_view,
            settings_tab: SettingsTab::General,
            model,
            engine,
            auth,
            data_dir,
            data_dir_label,
            config,
            rt_handle,
            tray_hwnd,
            popup_shutdown,
            update_state: Arc::new(Mutex::new(UpdateUiState::Idle)),
            rescan_busy: false,
            rescan_feedback,
            firewall_feedback: None,
            cache_busy: false,
            cache_size_bytes: initial_cache_size,
            cache_feedback,
            pairing_banner,
            visible_devices,
            recent_activity,
            log_expanded: false,
            hit_regions: Vec::new(),
            hovered: None,
            pressed: None,
            tracking_mouse: false,
            dpi_scale,
            logo_icon,
        });
        let raw_ptr = Box::into_raw(boxed);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, raw_ptr as isize);

        ACTIVE_POPUP_HWND.store(hwnd as isize, Ordering::SeqCst);
        SetTimer(hwnd, TIMER_REFRESH_ID, 1000, None);
        ShowWindow(hwnd, SW_SHOWNORMAL);
        SetForegroundWindow(hwnd);
    }
}

unsafe fn sync_window_size(hwnd: HWND, ctx: &PopupContext) {
    let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU;
    let client_w = scale_px(BASE_CLIENT_W, ctx.dpi_scale);
    let client_h = scale_px(
        logical_client_height(ctx.view, ctx.log_expanded),
        ctx.dpi_scale,
    );
    let mut rect = RECT {
        left: 0,
        top: 0,
        right: client_w,
        bottom: client_h,
    };
    AdjustWindowRectEx(&mut rect, style, 0, 0);
    SetWindowPos(
        hwnd,
        std::ptr::null_mut(),
        0,
        0,
        rect.right - rect.left,
        rect.bottom - rect.top,
        SWP_NOMOVE | SWP_NOZORDER,
    );
}

fn refresh_qr_challenge(ctx: &mut PopupContext) {
    let preferred = ctx
        .config
        .read()
        .ok()
        .and_then(|c| c.preferred_lan_ip.clone());
    let challenge = ctx.auth.create_pairing_challenge();
    let interfaces = list_lan_interfaces(preferred.as_deref());
    ctx.model
        .refresh_challenge(challenge, interfaces, preferred.as_deref());
}

fn hit_test(regions: &[HitRegion], x: i32, y: i32) -> Option<HitAction> {
    regions.iter().rev().find_map(|r| {
        (x >= r.rect.left && x < r.rect.right && y >= r.rect.top && y < r.rect.bottom)
            .then_some(r.action)
    })
}

fn point_from_lparam(lparam: LPARAM) -> (i32, i32) {
    let x = (lparam & 0xFFFF) as u16 as i16 as i32;
    let y = ((lparam >> 16) & 0xFFFF) as u16 as i16 as i32;
    (x, y)
}

unsafe fn handle_action(hwnd: HWND, ctx: &mut PopupContext, action: HitAction) {
    match action {
        HitAction::ToggleSettings => {
            let has_devices = !ctx.visible_devices.is_empty();
            ctx.view = match ctx.view {
                PopupView::Status => {
                    ctx.cache_size_bytes = ctx.engine.ddragon().cache_size_bytes();
                    PopupView::Settings
                }
                PopupView::Settings => {
                    if has_devices {
                        PopupView::Status
                    } else {
                        PopupView::Qr
                    }
                }
                PopupView::Qr => {
                    if has_devices {
                        PopupView::Status
                    } else {
                        ctx.cache_size_bytes = ctx.engine.ddragon().cache_size_bytes();
                        PopupView::Settings
                    }
                }
                PopupView::Help => PopupView::Qr,
            };
            ctx.hovered = None;
            ctx.pressed = None;
            sync_window_size(hwnd, ctx);
            InvalidateRect(hwnd, std::ptr::null(), 0);
        }
        HitAction::CopyLink => {
            if copy_text_to_clipboard(&ctx.model.current_url()).is_ok() {
                ctx.model.copied_until_ms = Some(unix_now_ms().saturating_add(2500));
                if let Ok(mut cfg) = ctx.config.write() {
                    let ip_str = ctx.model.current_ip().to_string();
                    if cfg.last_lan_ip.as_deref() != Some(ip_str.as_str()) {
                        cfg.last_lan_ip = Some(ip_str);
                        let _ = save_config(&ctx.data_dir, &cfg);
                    }
                }
                InvalidateRect(hwnd, std::ptr::null(), 0);
            }
        }
        HitAction::NewCode => {
            refresh_qr_challenge(ctx);
            InvalidateRect(hwnd, std::ptr::null(), 0);
        }
        HitAction::SelectInterface(idx) => {
            if let Some(new_ip) = ctx.model.select_interface(idx) {
                if let Ok(mut cfg) = ctx.config.write() {
                    let ip_str = new_ip.to_string();
                    cfg.preferred_lan_ip = Some(ip_str.clone());
                    cfg.last_lan_ip = Some(ip_str);
                    let _ = save_config(&ctx.data_dir, &cfg);
                }
                InvalidateRect(hwnd, std::ptr::null(), 0);
            }
        }
        HitAction::RefreshInterfaces => {
            let preferred = ctx
                .config
                .read()
                .ok()
                .and_then(|c| c.preferred_lan_ip.clone());
            let interfaces = list_lan_interfaces(preferred.as_deref());
            let challenge = ctx.model.challenge.clone();
            ctx.model
                .refresh_challenge(challenge, interfaces, preferred.as_deref());
            InvalidateRect(hwnd, std::ptr::null(), 0);
        }
        HitAction::DismissIpWarning => {
            if let Ok(mut cfg) = ctx.config.write() {
                cfg.last_lan_ip = Some(ctx.model.current_ip().to_string());
                let _ = save_config(&ctx.data_dir, &cfg);
            }
            InvalidateRect(hwnd, std::ptr::null(), 0);
        }
        HitAction::PairAnother => {
            refresh_qr_challenge(ctx);
            ctx.view = PopupView::Qr;
            ctx.hovered = None;
            ctx.pressed = None;
            sync_window_size(hwnd, ctx);
            InvalidateRect(hwnd, std::ptr::null(), 0);
        }
        HitAction::RevokeAll => {
            let _ = ctx.auth.revoke_all();
            ctx.visible_devices.clear();
            refresh_qr_challenge(ctx);
            ctx.view = PopupView::Qr;
            ctx.hovered = None;
            ctx.pressed = None;
            sync_window_size(hwnd, ctx);
            InvalidateRect(hwnd, std::ptr::null(), 0);
        }
        HitAction::Unpair(idx) => {
            if let Some(dev) = ctx.visible_devices.get(idx).cloned() {
                let _ = ctx.auth.revoke_device(&dev.id);
                ctx.visible_devices = ctx.auth.list_devices();
                if ctx.visible_devices.is_empty() {
                    refresh_qr_challenge(ctx);
                    ctx.view = PopupView::Qr;
                    ctx.hovered = None;
                    sync_window_size(hwnd, ctx);
                }
                InvalidateRect(hwnd, std::ptr::null(), 0);
            }
        }
        HitAction::ToggleLog => {
            ctx.log_expanded = !ctx.log_expanded;
            ctx.recent_activity = ctx.engine.recent_activity();
            sync_window_size(hwnd, ctx);
            InvalidateRect(hwnd, std::ptr::null(), 0);
        }
        HitAction::RescanLol => {
            if !ctx.rescan_busy {
                ctx.rescan_busy = true;
                InvalidateRect(hwnd, std::ptr::null(), 0);
                let eng = Arc::clone(&ctx.engine);
                let fb = Arc::clone(&ctx.rescan_feedback);
                let hwnd_addr = hwnd as isize;
                ctx.rt_handle.spawn(async move {
                    let res = eng.rescan_lcu().await;
                    let short = if res.lcu_connected {
                        "¡Conectado!"
                    } else if res.lockfile_found {
                        "Conectando…"
                    } else {
                        "No encontrado"
                    };
                    if let Ok(mut g) = fb.lock() {
                        *g = Some((
                            short.to_string(),
                            res.lcu_connected || res.lockfile_found,
                            unix_now_ms().saturating_add(4000),
                        ));
                    }
                    if ACTIVE_POPUP_HWND.load(Ordering::SeqCst) == hwnd_addr {
                        PostMessageW(hwnd_addr as HWND, WM_RESCAN_RESULT, 0, 0);
                    }
                });
            }
        }
        HitAction::OpenHelp => {
            ctx.view = PopupView::Help;
            ctx.hovered = None;
            ctx.pressed = None;
            sync_window_size(hwnd, ctx);
            InvalidateRect(hwnd, std::ptr::null(), 0);
        }
        HitAction::AllowFirewall => {
            let until = unix_now_ms().saturating_add(5000);
            match firewall::request_firewall_allow_rule(ctx.model.port) {
                Ok(()) => {
                    ctx.firewall_feedback =
                        Some(("Regla de Firewall solicitada ✓".to_string(), true, until));
                    ctx.engine
                        .record_activity("Regla de Firewall solicitada", ActivityOutcome::Ok);
                }
                Err(msg) => {
                    ctx.firewall_feedback = Some((msg, false, until));
                    ctx.engine
                        .record_activity("Permiso de Firewall cancelado", ActivityOutcome::Fail);
                }
            }
            InvalidateRect(hwnd, std::ptr::null(), 0);
        }
        HitAction::TestLocalBrowser => {
            if let Err(msg) = firewall::open_local_test_in_browser(ctx.model.port) {
                ctx.firewall_feedback =
                    Some((msg, false, unix_now_ms().saturating_add(4000)));
                InvalidateRect(hwnd, std::ptr::null(), 0);
            }
        }
        HitAction::SelectSettingsTab(tab) => {
            ctx.settings_tab = tab;
            if tab == SettingsTab::LolAndData {
                ctx.cache_size_bytes = ctx.engine.ddragon().cache_size_bytes();
            }
            ctx.hovered = None;
            ctx.pressed = None;
            InvalidateRect(hwnd, std::ptr::null(), 0);
        }
        HitAction::ToggleAutostart => {
            let next = !autostart::is_autostart_enabled();
            let _ = autostart::set_autostart_enabled(next);
            InvalidateRect(hwnd, std::ptr::null(), 0);
        }
        HitAction::SetFlashSlot(slot) => {
            let saved = if let Ok(mut cfg) = ctx.config.write() {
                cfg.flash_slot = slot;
                Some(cfg.clone())
            } else {
                None
            };
            if let Some(cfg_clone) = saved {
                let _ = save_config(&ctx.data_dir, &cfg_clone);
            }
            ctx.engine.set_flash_slot(slot);
            ctx.engine.record_activity(
                format!("Lamb: Flash en {}", slot.label_es()),
                ActivityOutcome::Info,
            );
            InvalidateRect(hwnd, std::ptr::null(), 0);
        }
        HitAction::SetLocale(code) => {
            let saved = if let Ok(mut cfg) = ctx.config.write() {
                cfg.locale = code.to_string();
                Some(cfg.clone())
            } else {
                None
            };
            if let Some(cfg_clone) = saved {
                let _ = save_config(&ctx.data_dir, &cfg_clone);
            }
            ctx.engine.set_locale(code.to_string());
            ctx.engine.record_activity(
                format!("Lamb: idioma {}", locale_region_label(code)),
                ActivityOutcome::Info,
            );
            InvalidateRect(hwnd, std::ptr::null(), 0);
        }
        HitAction::OpenDataDir => {
            if let Err(msg) = firewall::open_directory_in_explorer(&ctx.data_dir) {
                if let Ok(mut g) = ctx.cache_feedback.lock() {
                    *g = Some((msg, false, unix_now_ms().saturating_add(4000)));
                }
                InvalidateRect(hwnd, std::ptr::null(), 0);
            }
        }
        HitAction::ClearCache => {
            if !ctx.cache_busy {
                ctx.cache_busy = true;
                InvalidateRect(hwnd, std::ptr::null(), 0);
                let eng = Arc::clone(&ctx.engine);
                let fb = Arc::clone(&ctx.cache_feedback);
                let hwnd_addr = hwnd as isize;
                ctx.rt_handle.spawn(async move {
                    let until = unix_now_ms().saturating_add(5000);
                    match eng.ddragon().clear_cache().await {
                        Ok(freed) => {
                            let label = format_bytes_es(freed);
                            if let Ok(mut g) = fb.lock() {
                                *g = Some((
                                    format!("Caché limpiada ✓ ({label} liberados)"),
                                    true,
                                    until,
                                ));
                            }
                            eng.record_activity(
                                format!("Caché Data Dragon limpiada ({label})"),
                                ActivityOutcome::Ok,
                            );
                        }
                        Err(_) => {
                            if let Ok(mut g) = fb.lock() {
                                *g = Some((
                                    "No se pudo limpiar la caché.".to_string(),
                                    false,
                                    until,
                                ));
                            }
                            eng.record_activity(
                                "Error limpiando caché Data Dragon",
                                ActivityOutcome::Fail,
                            );
                        }
                    }
                    if ACTIVE_POPUP_HWND.load(Ordering::SeqCst) == hwnd_addr {
                        PostMessageW(hwnd_addr as HWND, WM_CACHE_RESULT, 0, 0);
                    }
                });
            }
        }
        HitAction::CheckUpdate => {
            let can_start = if let Ok(mut st) = ctx.update_state.lock() {
                if matches!(*st, UpdateUiState::Checking | UpdateUiState::Downloading) {
                    false
                } else {
                    *st = UpdateUiState::Checking;
                    true
                }
            } else {
                false
            };
            if can_start {
                InvalidateRect(hwnd, std::ptr::null(), 0);
                let state_arc = Arc::clone(&ctx.update_state);
                let hwnd_addr = hwnd as isize;
                ctx.rt_handle.spawn(async move {
                    let next = match updater::check_for_updates().await {
                        Ok(UpdateCheckResult::UpToDate { .. }) => UpdateUiState::UpToDate,
                        Ok(UpdateCheckResult::UpdateAvailable(info)) => {
                            UpdateUiState::Available(info)
                        }
                        Err(err) => UpdateUiState::Error(err.to_string()),
                    };
                    if let Ok(mut st) = state_arc.lock() {
                        *st = next;
                    }
                    if ACTIVE_POPUP_HWND.load(Ordering::SeqCst) == hwnd_addr {
                        PostMessageW(hwnd_addr as HWND, WM_UPDATE_RESULT, 0, 0);
                    }
                });
            }
        }
        HitAction::InstallUpdate => {
            let maybe_release = if let Ok(mut st) = ctx.update_state.lock() {
                if let UpdateUiState::Available(info) = st.clone() {
                    *st = UpdateUiState::Downloading;
                    Some(info)
                } else {
                    None
                }
            } else {
                None
            };
            if let Some(release) = maybe_release {
                InvalidateRect(hwnd, std::ptr::null(), 0);
                let state_arc = Arc::clone(&ctx.update_state);
                let hwnd_addr = hwnd as isize;
                let tray_addr = ctx.tray_hwnd as isize;
                ctx.rt_handle.spawn(async move {
                    match updater::download_and_install_update(&release).await {
                        Ok(()) => {
                            PostMessageW(tray_addr as HWND, WM_CLOSE, 0, 0);
                        }
                        Err(err) => {
                            if let Ok(mut st) = state_arc.lock() {
                                *st = UpdateUiState::Error(err.to_string());
                            }
                            if ACTIVE_POPUP_HWND.load(Ordering::SeqCst) == hwnd_addr {
                                PostMessageW(hwnd_addr as HWND, WM_UPDATE_RESULT, 0, 0);
                            }
                        }
                    }
                });
            }
        }
    }
}

unsafe extern "system" fn popup_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_ERASEBKGND => 1,
        WM_SETCURSOR => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const PopupContext;
            if !ptr.is_null() && (*ptr).hovered.is_some() {
                SetCursor(LoadCursorW(std::ptr::null_mut(), IDC_HAND));
                return 1;
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_MOUSEMOVE => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut PopupContext;
            if !ptr.is_null() {
                let ctx = &mut *ptr;
                if !ctx.tracking_mouse {
                    let mut tme = TRACKMOUSEEVENT {
                        cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    TrackMouseEvent(&mut tme);
                    ctx.tracking_mouse = true;
                }
                let (x, y) = point_from_lparam(lparam);
                let next_hover = hit_test(&ctx.hit_regions, x, y);
                if next_hover != ctx.hovered {
                    ctx.hovered = next_hover;
                    InvalidateRect(hwnd, std::ptr::null(), 0);
                }
            }
            0
        }
        WM_MOUSELEAVE_MSG => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut PopupContext;
            if !ptr.is_null() {
                let ctx = &mut *ptr;
                ctx.tracking_mouse = false;
                if ctx.hovered.is_some() || ctx.pressed.is_some() {
                    ctx.hovered = None;
                    ctx.pressed = None;
                    InvalidateRect(hwnd, std::ptr::null(), 0);
                }
            }
            0
        }
        WM_LBUTTONDOWN => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut PopupContext;
            if !ptr.is_null() {
                let ctx = &mut *ptr;
                let (x, y) = point_from_lparam(lparam);
                let hit = hit_test(&ctx.hit_regions, x, y);
                if hit != ctx.pressed {
                    ctx.pressed = hit;
                    InvalidateRect(hwnd, std::ptr::null(), 0);
                }
            }
            0
        }
        WM_LBUTTONUP => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut PopupContext;
            if !ptr.is_null() {
                let ctx = &mut *ptr;
                let (x, y) = point_from_lparam(lparam);
                let hit = hit_test(&ctx.hit_regions, x, y);
                let was_pressed = ctx.pressed.take();
                if was_pressed.is_some() && hit == was_pressed {
                    if let Some(action) = hit {
                        handle_action(hwnd, ctx, action);
                    }
                } else {
                    InvalidateRect(hwnd, std::ptr::null(), 0);
                }
            }
            0
        }
        WM_PAINT => {
            let mut ps = std::mem::zeroed::<PAINTSTRUCT>();
            let hdc = BeginPaint(hwnd, &mut ps);

            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut PopupContext;
            if !ptr.is_null() {
                let ctx = &mut *ptr;
                let w = scale_px(BASE_CLIENT_W, ctx.dpi_scale);
                let h = scale_px(
                    logical_client_height(ctx.view, ctx.log_expanded),
                    ctx.dpi_scale,
                );

                // Doble buffer offscreen: cero flicker y antialiasing GDI+ limpio
                let mem_dc = CreateCompatibleDC(hdc);
                let mem_bmp = CreateCompatibleBitmap(hdc, w, h);
                let old_bmp = SelectObject(mem_dc, mem_bmp as _);

                let snap = ctx.engine.snapshot();
                let now_ms = unix_now_ms();
                let banner = ctx
                    .pairing_banner
                    .lock()
                    .ok()
                    .and_then(|g| g.clone())
                    .filter(|(_, until)| now_ms < *until)
                    .map(|(msg, _)| msg);
                let rescan_fb = ctx
                    .rescan_feedback
                    .lock()
                    .ok()
                    .and_then(|g| g.clone())
                    .filter(|(_, _, until)| now_ms < *until)
                    .map(|(msg, ok, _)| (msg, ok));
                let fw_fb = ctx
                    .firewall_feedback
                    .clone()
                    .filter(|(_, _, until)| now_ms < *until)
                    .map(|(msg, ok, _)| (msg, ok));
                let cache_fb = ctx
                    .cache_feedback
                    .lock()
                    .ok()
                    .and_then(|g| g.clone())
                    .filter(|(_, _, until)| now_ms < *until)
                    .map(|(msg, ok, _)| (msg, ok));
                let last_lan_ip = ctx.config.read().ok().and_then(|c| c.last_lan_ip.clone());
                let ip_change_notice = ctx
                    .model
                    .detect_ip_change(last_lan_ip.as_deref(), !ctx.visible_devices.is_empty());
                let upd = ctx
                    .update_state
                    .lock()
                    .map(|g| g.clone())
                    .unwrap_or(UpdateUiState::Idle);

                let scene = SceneData {
                    view: ctx.view,
                    settings_tab: ctx.settings_tab,
                    model: &ctx.model,
                    lcu_connected: snap.lcu_connected,
                    phase_label: phase_label_es_popup(&snap.phase),
                    devices: &ctx.visible_devices,
                    recent_activity: &ctx.recent_activity,
                    log_expanded: ctx.log_expanded,
                    rescan_busy: ctx.rescan_busy,
                    rescan_feedback: rescan_fb,
                    firewall_feedback: fw_fb,
                    cache_feedback: cache_fb,
                    cache_size_bytes: ctx.cache_size_bytes,
                    data_dir_label: &ctx.data_dir_label,
                    pairing_banner: banner,
                    ip_change_notice,
                    autostart_on: autostart::is_autostart_enabled(),
                    flash_slot: snap.flash_slot,
                    locale: &snap.locale,
                    update_state: &upd,
                    hovered: ctx.hovered,
                    pressed: ctx.pressed,
                    logo_icon: ctx.logo_icon,
                    now_ms,
                    scale: ctx.dpi_scale,
                };

                ctx.hit_regions = render_scene(mem_dc, w, h, &scene);
                BitBlt(hdc, 0, 0, w, h, mem_dc, 0, 0, SRCCOPY);

                SelectObject(mem_dc, old_bmp);
                DeleteObject(mem_bmp as _);
                DeleteDC(mem_dc);
            }

            EndPaint(hwnd, &ps);
            0
        }
        WM_UPDATE_RESULT | WM_POPUP_REFRESH => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut PopupContext;
            if !ptr.is_null() {
                let ctx = &mut *ptr;
                if msg == WM_POPUP_REFRESH {
                    ctx.visible_devices = ctx.auth.list_devices();
                    ctx.recent_activity = ctx.engine.recent_activity();
                    if wparam == 1 {
                        if let Ok(mut cfg) = ctx.config.write() {
                            let ip_str = ctx.model.current_ip().to_string();
                            if ip_str != "127.0.0.1"
                                && cfg.last_lan_ip.as_deref() != Some(ip_str.as_str())
                            {
                                cfg.last_lan_ip = Some(ip_str);
                                let _ = save_config(&ctx.data_dir, &cfg);
                            }
                        }
                        ctx.view = PopupView::Status;
                        ctx.hovered = None;
                        ctx.pressed = None;
                        sync_window_size(hwnd, ctx);
                    } else if ctx.view == PopupView::Status && ctx.visible_devices.is_empty() {
                        refresh_qr_challenge(ctx);
                        ctx.view = PopupView::Qr;
                        ctx.hovered = None;
                        ctx.pressed = None;
                        sync_window_size(hwnd, ctx);
                    }
                }
                InvalidateRect(hwnd, std::ptr::null(), 0);
            }
            0
        }
        WM_RESCAN_RESULT => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut PopupContext;
            if !ptr.is_null() {
                let ctx = &mut *ptr;
                ctx.rescan_busy = false;
                InvalidateRect(hwnd, std::ptr::null(), 0);
            }
            0
        }
        WM_CACHE_RESULT => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut PopupContext;
            if !ptr.is_null() {
                let ctx = &mut *ptr;
                ctx.cache_busy = false;
                ctx.cache_size_bytes = ctx.engine.ddragon().cache_size_bytes();
                InvalidateRect(hwnd, std::ptr::null(), 0);
            }
            0
        }
        WM_TIMER => {
            if wparam == TIMER_REFRESH_ID {
                let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut PopupContext;
                if !ptr.is_null() {
                    let ctx = &mut *ptr;
                    let now = unix_now_ms();
                    let mut dirty = false;
                    if ctx
                        .firewall_feedback
                        .as_ref()
                        .map(|(_, _, u)| now >= *u)
                        .unwrap_or(false)
                    {
                        ctx.firewall_feedback = None;
                        dirty = true;
                    }
                    if ctx.view == PopupView::Qr {
                        dirty = true;
                    } else if ctx.view == PopupView::Status {
                        if let Ok(mut b) = ctx.pairing_banner.lock() {
                            if b.as_ref().map(|(_, u)| now >= *u).unwrap_or(false) {
                                *b = None;
                                dirty = true;
                            }
                        }
                        if let Ok(mut fb) = ctx.rescan_feedback.lock() {
                            if fb.as_ref().map(|(_, _, u)| now >= *u).unwrap_or(false) {
                                *fb = None;
                                dirty = true;
                            }
                        }
                    } else if ctx.view == PopupView::Settings {
                        if let Ok(mut cfb) = ctx.cache_feedback.lock() {
                            if cfb.as_ref().map(|(_, _, u)| now >= *u).unwrap_or(false) {
                                *cfb = None;
                                dirty = true;
                            }
                        }
                    }
                    if dirty {
                        InvalidateRect(hwnd, std::ptr::null(), 0);
                    }
                }
            }
            0
        }
        WM_CLOSE => {
            DestroyWindow(hwnd);
            0
        }
        WM_DESTROY => {
            KillTimer(hwnd, TIMER_REFRESH_ID);
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const PopupContext;
            if !ptr.is_null() {
                (*ptr).popup_shutdown.notify_waiters();
            }
            0
        }
        WM_NCDESTROY => {
            ACTIVE_POPUP_HWND.store(0, Ordering::SeqCst);
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut PopupContext;
            if !ptr.is_null() {
                if !(*ptr).logo_icon.is_null() {
                    DestroyIcon((*ptr).logo_icon);
                }
                drop(Box::from_raw(ptr));
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            }
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe fn render_scene(hdc: *mut c_void, width: i32, height: i32, s: &SceneData<'_>) -> Vec<HitRegion> {
    let mut hits = Vec::with_capacity(12);
    let Some(gp) = GpCanvas::from_hdc(hdc) else {
        return hits;
    };

    SetBkMode(hdc, TRANSPARENT as i32);
    gp.fill_rect(0.0, 0.0, width as f32, height as f32, C_BG);

    render_header(hdc, &gp, s, &mut hits);

    match s.view {
        PopupView::Status => render_status_view(hdc, &gp, s, &mut hits),
        PopupView::Qr => render_qr_view(hdc, &gp, s, &mut hits),
        PopupView::Settings => render_settings_view(hdc, &gp, s, &mut hits),
        PopupView::Help => render_help_view(hdc, &gp, s, &mut hits),
    }

    hits
}

unsafe fn render_header(
    hdc: *mut c_void,
    gp: &GpCanvas,
    s: &SceneData<'_>,
    hits: &mut Vec<HitRegion>,
) {
    let sc = s.scale;
    let icon_sz = scale_px(24, sc);
    let icon_x = scale_px(20, sc);
    let icon_y = scale_px(16, sc);

    if !s.logo_icon.is_null() {
        DrawIconEx(
            hdc,
            icon_x,
            icon_y,
            s.logo_icon,
            icon_sz,
            icon_sz,
            0,
            std::ptr::null_mut(),
            DI_NORMAL,
        );
    } else {
        gp.fill_ellipse(
            icon_x as f32,
            icon_y as f32,
            icon_sz as f32,
            icon_sz as f32,
            C_PRIMARY,
        );
    }

    let title = match s.view {
        PopupView::Status => "Lamb",
        PopupView::Qr => "Vincular Wolf",
        PopupView::Settings => "Ajustes",
        PopupView::Help => "Ayuda de red",
    };

    let title_font = create_ui_font(scale_px(16, sc), FW_SEMIBOLD as i32, "Segoe UI");
    let old_font = SelectObject(hdc, title_font as _);
    SetTextColor(hdc, to_colorref(C_INK));

    // Medir el ancho real del título para evitar que la píldora de versión toque la última letra.
    const DT_CALCRECT: u32 = 0x0400;
    let title_wide = to_wide(title);
    let mut calc_rect = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    DrawTextW(
        hdc,
        title_wide.as_ptr(),
        (title_wide.len() - 1) as i32,
        &mut calc_rect,
        DT_CALCRECT | DT_SINGLELINE,
    );
    let measured_title_w = (calc_rect.right - calc_rect.left).max(0);
    let title_left_px = scale_px(52, sc);
    let title_right_px = title_left_px + measured_title_w + scale_px(4, sc);
    draw_text_left(
        hdc,
        title,
        title_left_px,
        scale_px(14, sc),
        title_right_px,
        scale_px(42, sc),
    );
    DeleteObject(title_font as _);

    // Badge discreto de versión con separación fija de 10 px tras el borde real del título
    let badge_left_px = title_left_px + measured_title_w + scale_px(10, sc);
    let badge_w_px = scale_px(44, sc);
    gp.fill_round_rect(
        badge_left_px as f32,
        scale_f(19.0, sc),
        badge_w_px as f32,
        scale_f(18.0, sc),
        scale_f(9.0, sc),
        C_VERSION_BG,
    );
    let ver_font = create_ui_font(scale_px(11, sc), FW_NORMAL as i32, "Segoe UI");
    SelectObject(hdc, ver_font as _);
    SetTextColor(hdc, to_colorref(C_MUTED));
    let ver = format!("v{}", updater::CURRENT_VERSION);
    draw_text_center(
        hdc,
        &ver,
        badge_left_px,
        scale_px(18, sc),
        badge_left_px + badge_w_px,
        scale_px(38, sc),
    );
    SelectObject(hdc, old_font);
    DeleteObject(ver_font as _);

    // Botón derecho del header
    let btn_label = match s.view {
        PopupView::Settings | PopupView::Help => "← Volver",
        PopupView::Qr if !s.devices.is_empty() => "← Volver",
        _ => "Ajustes",
    };
    draw_button(
        hdc,
        gp,
        s,
        hits,
        HitAction::ToggleSettings,
        282,
        13,
        78,
        30,
        btn_label,
        BtnStyle::Secondary,
        12,
        9.0,
    );

    // Línea divisoria sutil bajo el header
    gp.draw_line(
        0.0,
        scale_f(56.0, sc),
        scale_f(BASE_CLIENT_W as f32, sc),
        scale_f(56.0, sc),
        C_DIVIDER,
        1.0,
    );
}

unsafe fn render_status_view(
    hdc: *mut c_void,
    gp: &GpCanvas,
    s: &SceneData<'_>,
    hits: &mut Vec<HitRegion>,
) {
    let sc = s.scale;
    let margin = 20;
    let card_w = BASE_CLIENT_W - margin * 2; // 340
    let pad = 16;

    // Banner opcional de vinculación reciente o aviso claro de cambio de IP LAN
    let mut y = 68;
    let has_banner = s.pairing_banner.is_some() || s.ip_change_notice.is_some();
    if let Some(ref banner) = s.pairing_banner {
        gp.fill_and_stroke_round_rect(
            scale_f(margin as f32, sc),
            scale_f(y as f32, sc),
            scale_f(card_w as f32, sc),
            scale_f(32.0, sc),
            scale_f(10.0, sc),
            C_OK_HALO,
            C_OK,
            1.0,
        );
        let f = create_ui_font(scale_px(12, sc), FW_MEDIUM as i32, "Segoe UI");
        let old = SelectObject(hdc, f as _);
        SetTextColor(hdc, to_colorref(C_OK_TEXT));
        draw_text_center(hdc, banner, scale_px(margin, sc), scale_px(y, sc), scale_px(margin + card_w, sc), scale_px(y + 32, sc));
        SelectObject(hdc, old);
        DeleteObject(f as _);
        y += 42;
    } else if let Some((ref old_ip, ref new_ip)) = s.ip_change_notice {
        let old_last = old_ip.rsplit('.').next().unwrap_or(old_ip.as_str());
        let new_last = new_ip.rsplit('.').next().unwrap_or(new_ip.as_str());
        gp.fill_and_stroke_round_rect(
            scale_f(margin as f32, sc),
            scale_f(y as f32, sc),
            scale_f(card_w as f32, sc),
            scale_f(48.0, sc),
            scale_f(10.0, sc),
            C_WARN_BG,
            C_WARN_BORDER,
            1.0,
        );
        let warn_font = create_ui_font(scale_px(11, sc), FW_MEDIUM as i32, "Segoe UI");
        let old = SelectObject(hdc, warn_font as _);
        SetTextColor(hdc, to_colorref(C_WARN_INK));
        let msg = format!("Tu IP LAN cambió (.{old_last} → .{new_last}). Abrí el QR en tu celular.");
        draw_text_wrap(
            hdc,
            &msg,
            scale_px(margin + 10, sc),
            scale_px(y + 8, sc),
            scale_px(margin + card_w - 94, sc),
            scale_px(y + 42, sc),
        );
        SelectObject(hdc, old);
        DeleteObject(warn_font as _);

        draw_button(
            hdc,
            gp,
            s,
            hits,
            HitAction::PairAnother,
            margin + card_w - 86,
            y + 11,
            56,
            26,
            "Ver QR",
            BtnStyle::Secondary,
            11,
            8.0,
        );
        draw_button(
            hdc,
            gp,
            s,
            hits,
            HitAction::DismissIpWarning,
            margin + card_w - 28,
            y + 11,
            22,
            26,
            "×",
            BtnStyle::Ghost,
            13,
            6.0,
        );
        y += 58;
    }

    // Tarjeta 1: Cliente de League of Legends
    let lol_h = if s.lcu_connected { 74 } else { 98 };
    draw_card(gp, margin, y, card_w, lol_h, C_SURFACE, C_BORDER, sc);

    let title_font = create_ui_font(scale_px(13, sc), FW_SEMIBOLD as i32, "Segoe UI");
    let body_font = create_ui_font(scale_px(12, sc), FW_NORMAL as i32, "Segoe UI");
    let medium_font = create_ui_font(scale_px(13, sc), FW_MEDIUM as i32, "Segoe UI");

    if s.lcu_connected {
        draw_status_dot(gp, margin + pad + 1, y + 20, 14, C_OK, C_OK_HALO, sc);
        let old = SelectObject(hdc, title_font as _);
        SetTextColor(hdc, to_colorref(C_INK));
        draw_text_left(
            hdc,
            "League of Legends conectado",
            scale_px(margin + pad + 22, sc),
            scale_px(y + 15, sc),
            scale_px(margin + card_w - pad, sc),
            scale_px(y + 37, sc),
        );
        SelectObject(hdc, body_font as _);
        SetTextColor(hdc, to_colorref(C_MUTED));
        let phase_line = format!("Fase actual: {}", s.phase_label);
        draw_text_left(
            hdc,
            &phase_line,
            scale_px(margin + pad + 22, sc),
            scale_px(y + 39, sc),
            scale_px(margin + card_w - pad, sc),
            scale_px(y + 59, sc),
        );
        SelectObject(hdc, old);
    } else {
        draw_status_dot(gp, margin + pad + 1, y + 20, 14, C_IDLE_DOT, C_IDLE_HALO, sc);
        let old = SelectObject(hdc, title_font as _);
        SetTextColor(hdc, to_colorref(C_INK));
        draw_text_ellipsis(
            hdc,
            "Cliente de LoL no detectado — en espera",
            scale_px(margin + pad + 22, sc),
            scale_px(y + 15, sc),
            scale_px(margin + card_w - pad, sc),
            scale_px(y + 37, sc),
        );
        SelectObject(hdc, old);

        let btn_label = if s.rescan_busy {
            "Buscando…"
        } else {
            "Buscar cliente"
        };
        draw_button(
            hdc,
            gp,
            s,
            hits,
            HitAction::RescanLol,
            margin + pad,
            y + 50,
            128,
            32,
            btn_label,
            BtnStyle::Secondary,
            12,
            10.0,
        );

        if let Some((ref msg, ok)) = s.rescan_feedback {
            let old = SelectObject(hdc, body_font as _);
            SetTextColor(hdc, to_colorref(if ok { C_OK_TEXT } else { C_MUTED }));
            draw_text_left(
                hdc,
                msg,
                scale_px(margin + pad + 138, sc),
                scale_px(y + 50, sc),
                scale_px(margin + card_w - pad, sc),
                scale_px(y + 82, sc),
            );
            SelectObject(hdc, old);
        }
    }

    y += lol_h + 14;

    // Tarjeta 2: Dispositivos vinculados (alto compacto ajustado al espacio disponible)
    let dev_count = s.devices.len();
    let available_for_dev = 374 - y;
    let max_devs = if has_banner {
        ((available_for_dev - 50) / 38).clamp(1, MAX_VISIBLE_DEVICES as i32) as usize
    } else {
        MAX_VISIBLE_DEVICES
    };
    let shown = dev_count.clamp(1, max_devs) as i32;
    let extra_h = if dev_count > max_devs { 20 } else { 0 };
    let dev_h = 44 + shown * 38 + 6 + extra_h;
    draw_card(gp, margin, y, card_w, dev_h, C_SURFACE, C_BORDER, sc);

    let old = SelectObject(hdc, title_font as _);
    SetTextColor(hdc, to_colorref(C_MUTED));
    let dev_header = if dev_count == 1 {
        "Dispositivo vinculado"
    } else {
        "Dispositivos vinculados"
    };
    draw_text_left(
        hdc,
        dev_header,
        scale_px(margin + pad, sc),
        scale_px(y + 12, sc),
        scale_px(margin + card_w - pad - 40, sc),
        scale_px(y + 32, sc),
    );
    let count_str = format!("{dev_count}");
    draw_text_right(
        hdc,
        &count_str,
        scale_px(margin + card_w - pad - 36, sc),
        scale_px(y + 12, sc),
        scale_px(margin + card_w - pad, sc),
        scale_px(y + 32, sc),
    );
    SelectObject(hdc, old);

    gp.draw_line(
        scale_f((margin + pad) as f32, sc),
        scale_f((y + 38) as f32, sc),
        scale_f((margin + card_w - pad) as f32, sc),
        scale_f((y + 38) as f32, sc),
        C_DIVIDER,
        1.0,
    );

    for (i, dev) in s.devices.iter().take(max_devs).enumerate() {
        let row_y = y + 44 + (i as i32) * 38;
        draw_status_dot(gp, margin + pad, row_y + 13, 10, C_OK, C_OK_HALO, sc);

        let old = SelectObject(hdc, medium_font as _);
        SetTextColor(hdc, to_colorref(C_INK));
        draw_text_ellipsis(
            hdc,
            &dev.name,
            scale_px(margin + pad + 18, sc),
            scale_px(row_y + 4, sc),
            scale_px(margin + card_w - pad - 94, sc),
            scale_px(row_y + 32, sc),
        );
        SelectObject(hdc, old);

        draw_button(
            hdc,
            gp,
            s,
            hits,
            HitAction::Unpair(i),
            margin + card_w - pad - 86,
            row_y + 5,
            86,
            26,
            "Desvincular",
            BtnStyle::Danger,
            12,
            8.0,
        );
    }

    if dev_count > max_devs {
        let old = SelectObject(hdc, body_font as _);
        SetTextColor(hdc, to_colorref(C_SUBTLE));
        let extra = format!("+{} dispositivo(s) más", dev_count - max_devs);
        draw_text_left(
            hdc,
            &extra,
            scale_px(margin + pad, sc),
            scale_px(y + dev_h - 24, sc),
            scale_px(margin + card_w - pad, sc),
            scale_px(y + dev_h - 6, sc),
        );
        SelectObject(hdc, old);
    }

    // Línea discreta de interfaz LAN activa sobre el pie
    let net_name = s
        .model
        .current_interface()
        .map(|i| i.name.as_str())
        .unwrap_or("Local");
    let net_line = format!(
        "Red LAN: {net_name} · {}:{}",
        s.model.current_ip(),
        s.model.port
    );
    let old = SelectObject(hdc, body_font as _);
    SetTextColor(hdc, to_colorref(C_SUBTLE));
    draw_text_center(
        hdc,
        &net_line,
        scale_px(margin, sc),
        scale_px(382, sc),
        scale_px(margin + card_w, sc),
        scale_px(402, sc),
    );
    SelectObject(hdc, old);

    // Pie alineado consistentemente al fondo de la ventana (380x520)
    let footer_y = 408;
    if dev_count >= 2 {
        draw_button(
            hdc,
            gp,
            s,
            hits,
            HitAction::PairAnother,
            margin,
            footer_y,
            220,
            40,
            "Vincular otro dispositivo",
            BtnStyle::Primary,
            13,
            11.0,
        );
        draw_button(
            hdc,
            gp,
            s,
            hits,
            HitAction::RevokeAll,
            margin + 228,
            footer_y,
            112,
            40,
            "Revocar todos",
            BtnStyle::Danger,
            12,
            11.0,
        );
    } else {
        draw_button(
            hdc,
            gp,
            s,
            hits,
            HitAction::PairAnother,
            margin,
            footer_y,
            card_w,
            40,
            "Vincular otro dispositivo",
            BtnStyle::Primary,
            13,
            11.0,
        );
    }

    let log_y = 458;
    let log_count = s.recent_activity.len();
    let log_label = if s.log_expanded {
        "▾  Últimos movimientos".to_string()
    } else if log_count > 0 {
        format!("▸  Últimos movimientos ({log_count})")
    } else {
        "▸  Últimos movimientos".to_string()
    };
    draw_button_left(
        hdc,
        gp,
        s,
        hits,
        HitAction::ToggleLog,
        margin,
        log_y,
        card_w,
        36,
        &log_label,
        BtnStyle::Ghost,
        12,
        10.0,
    );

    if s.log_expanded {
        let box_y = 504;
        let box_h = 136;
        draw_card(gp, margin, box_y, card_w, box_h, C_LOG_SURFACE, C_BORDER, sc);
        let mono_font = create_ui_font(scale_px(11, sc), FW_NORMAL as i32, "Consolas");
        let old = SelectObject(hdc, mono_font as _);
        if s.recent_activity.is_empty() {
            SetTextColor(hdc, to_colorref(C_SUBTLE));
            draw_text_left(
                hdc,
                "Sin movimientos recientes.",
                scale_px(margin + 14, sc),
                scale_px(box_y + 12, sc),
                scale_px(margin + card_w - 14, sc),
                scale_px(box_y + 32, sc),
            );
        } else {
            for (i, entry) in s.recent_activity.iter().take(MAX_VISIBLE_LOG_ROWS).enumerate() {
                let ry = box_y + 10 + (i as i32) * 19;
                let color = match entry.outcome {
                    ActivityOutcome::Ok => C_INK,
                    ActivityOutcome::Fail => C_DANGER_INK,
                    ActivityOutcome::Info => C_MUTED,
                };
                SetTextColor(hdc, to_colorref(color));
                draw_text_ellipsis(
                    hdc,
                    &entry.format_line(),
                    scale_px(margin + 12, sc),
                    scale_px(ry, sc),
                    scale_px(margin + card_w - 12, sc),
                    scale_px(ry + 18, sc),
                );
            }
        }
        SelectObject(hdc, old);
        DeleteObject(mono_font as _);
    }

    DeleteObject(title_font as _);
    DeleteObject(body_font as _);
    DeleteObject(medium_font as _);
}

unsafe fn render_qr_view(
    hdc: *mut c_void,
    gp: &GpCanvas,
    s: &SceneData<'_>,
    hits: &mut Vec<HitRegion>,
) {
    let sc = s.scale;
    let margin = 20;
    let card_w = BASE_CLIENT_W - margin * 2;
    let is_shared = is_shared_hotspot_ip(s.model.current_ip());

    // Contenedor QR blanco centrado y limpio
    let qr_box = 200;
    let qr_x = (BASE_CLIENT_W - qr_box) / 2;
    let qr_y = 66;
    draw_card(gp, qr_x, qr_y, qr_box, qr_box, C_WHITE, C_BORDER, sc);

    if let Ok((width, modules)) = s.model.qr_matrix() {
        let inner_max = scale_px(qr_box - 24, sc);
        let module_px = (inner_max / width as i32).max(2);
        let draw_size = module_px * width as i32;
        let ox = scale_px(qr_x, sc) + (scale_px(qr_box, sc) - draw_size) / 2;
        let oy = scale_px(qr_y, sc) + (scale_px(qr_box, sc) - draw_size) / 2;

        for my in 0..width {
            for mx in 0..width {
                if modules[my * width + mx] {
                    gp.fill_rect(
                        (ox + mx as i32 * module_px) as f32,
                        (oy + my as i32 * module_px) as f32,
                        module_px as f32,
                        module_px as f32,
                        C_INK,
                    );
                }
            }
        }
    }

    // PIN nítido con espaciado amplio
    let pin_font = create_ui_font(scale_px(29, sc), FW_NORMAL as i32, "Segoe UI");
    let old = SelectObject(hdc, pin_font as _);
    SetTextColor(hdc, to_colorref(C_INK));
    draw_text_center(
        hdc,
        &s.model.formatted_pin(),
        scale_px(margin, sc),
        scale_px(272, sc),
        scale_px(margin + card_w, sc),
        scale_px(308, sc),
    );
    DeleteObject(pin_font as _);

    // Metadata condensada
    let meta_font = create_ui_font(scale_px(12, sc), FW_NORMAL as i32, "Segoe UI");
    SelectObject(hdc, meta_font as _);
    if s.model.is_copied_visible(s.now_ms) {
        SetTextColor(hdc, to_colorref(C_OK_TEXT));
        draw_text_center(
            hdc,
            "¡Enlace copiado al portapapeles!",
            scale_px(margin, sc),
            scale_px(310, sc),
            scale_px(margin + card_w, sc),
            scale_px(330, sc),
        );
    } else {
        let (meta_text, expired) = s.model.condensed_meta(s.now_ms);
        SetTextColor(hdc, to_colorref(if expired { C_DANGER_INK } else { C_MUTED }));
        draw_text_center(
            hdc,
            &meta_text,
            scale_px(margin, sc),
            scale_px(310, sc),
            scale_px(margin + card_w, sc),
            scale_px(330, sc),
        );
    }
    DeleteObject(meta_font as _);

    // Zona media: selector directo de interfaz LAN y/o advertencia de red compartida (192.168.137.x)
    let iface_count = s.model.interfaces.len();
    if iface_count > 1 {
        let shown = iface_count.min(3);
        let gap = 6;
        let chip_w = (card_w - gap * (shown as i32 - 1)) / shown as i32;
        let chip_y = if is_shared { 336 } else { 350 };
        for i in 0..shown {
            let cx = margin + (i as i32) * (chip_w + gap);
            let active = s.model.selected_index == i;
            let action = HitAction::SelectInterface(i);
            let label = s.model.short_label_for(i);
            draw_button(
                hdc,
                gp,
                s,
                hits,
                action,
                cx,
                chip_y,
                chip_w,
                28,
                &label,
                if active {
                    BtnStyle::Primary
                } else {
                    BtnStyle::Secondary
                },
                11,
                9.0,
            );
        }
        if is_shared {
            gp.fill_and_stroke_round_rect(
                scale_f(margin as f32, sc),
                scale_f(370.0, sc),
                scale_f(card_w as f32, sc),
                scale_f(28.0, sc),
                scale_f(8.0, sc),
                C_WARN_BG,
                C_WARN_BORDER,
                1.0,
            );
            let warn_font = create_ui_font(scale_px(11, sc), FW_MEDIUM as i32, "Segoe UI");
            SelectObject(hdc, warn_font as _);
            SetTextColor(hdc, to_colorref(C_WARN_INK));
            draw_text_center(
                hdc,
                "Red compartida (192.168.137.x): verificá tu Wi-Fi.",
                scale_px(margin + 8, sc),
                scale_px(370, sc),
                scale_px(margin + card_w - 8, sc),
                scale_px(398, sc),
            );
            DeleteObject(warn_font as _);
        }
    } else if is_shared {
        gp.fill_and_stroke_round_rect(
            scale_f(margin as f32, sc),
            scale_f(344.0, sc),
            scale_f(card_w as f32, sc),
            scale_f(48.0, sc),
            scale_f(10.0, sc),
            C_WARN_BG,
            C_WARN_BORDER,
            1.0,
        );
        let warn_font = create_ui_font(scale_px(11, sc), FW_MEDIUM as i32, "Segoe UI");
        SelectObject(hdc, warn_font as _);
        SetTextColor(hdc, to_colorref(C_WARN_INK));
        draw_text_wrap(
            hdc,
            "Red compartida (192.168.137.x): verificá que tu celular esté en esta misma red.",
            scale_px(margin + 10, sc),
            scale_px(352, sc),
            scale_px(margin + card_w - 10, sc),
            scale_px(388, sc),
        );
        DeleteObject(warn_font as _);
    } else {
        draw_button(
            hdc,
            gp,
            s,
            hits,
            HitAction::RefreshInterfaces,
            95,
            352,
            190,
            28,
            "↻ Actualizar IP de red",
            BtnStyle::Ghost,
            12,
            9.0,
        );
    }

    // Acciones principales alineadas al pie
    draw_button(
        hdc,
        gp,
        s,
        hits,
        HitAction::CopyLink,
        margin,
        408,
        164,
        40,
        "Copiar enlace",
        BtnStyle::Primary,
        13,
        11.0,
    );
    draw_button(
        hdc,
        gp,
        s,
        hits,
        HitAction::NewCode,
        margin + 176,
        408,
        164,
        40,
        "Nuevo código",
        BtnStyle::Secondary,
        13,
        11.0,
    );

    // Botón asistente interactivo «¿No carga?»
    draw_button(
        hdc,
        gp,
        s,
        hits,
        HitAction::OpenHelp,
        margin,
        460,
        card_w,
        34,
        "¿No carga en el celular? Ver ayuda y Firewall ▸",
        BtnStyle::Ghost,
        12,
        10.0,
    );
    SelectObject(hdc, old);
}

unsafe fn render_help_view(
    hdc: *mut c_void,
    gp: &GpCanvas,
    s: &SceneData<'_>,
    hits: &mut Vec<HitRegion>,
) {
    let sc = s.scale;
    let margin = 20;
    let card_w = BASE_CLIENT_W - margin * 2;
    let pad = 16;
    let cur_ip = s.model.current_ip();
    let prefix = ipv4_subnet_prefix(cur_ip);
    let is_shared = is_shared_hotspot_ip(cur_ip);

    let section_font = create_ui_font(scale_px(13, sc), FW_SEMIBOLD as i32, "Segoe UI");
    let body_font = create_ui_font(scale_px(12, sc), FW_NORMAL as i32, "Segoe UI");
    let small_font = create_ui_font(scale_px(11, sc), FW_MEDIUM as i32, "Segoe UI");

    // Tarjeta 1: Firewall de Windows (1 clic)
    let fw_y = 70;
    let fw_h = 132;
    draw_card(gp, margin, fw_y, card_w, fw_h, C_SURFACE, C_BORDER, sc);

    let old = SelectObject(hdc, section_font as _);
    SetTextColor(hdc, to_colorref(C_INK));
    draw_text_left(
        hdc,
        "1. Firewall de Windows",
        scale_px(margin + pad, sc),
        scale_px(fw_y + 12, sc),
        scale_px(margin + card_w - pad, sc),
        scale_px(fw_y + 32, sc),
    );

    SelectObject(hdc, body_font as _);
    let (fw_msg, fw_color) = match &s.firewall_feedback {
        Some((msg, ok)) => (msg.as_str(), if *ok { C_OK_TEXT } else { C_DANGER_INK }),
        None => (
            "Si tu red está en Pública o cerraste el aviso, Windows bloquea el puerto.",
            C_MUTED,
        ),
    };
    SetTextColor(hdc, to_colorref(fw_color));
    draw_text_wrap(
        hdc,
        fw_msg,
        scale_px(margin + pad, sc),
        scale_px(fw_y + 36, sc),
        scale_px(margin + card_w - pad, sc),
        scale_px(fw_y + 76, sc),
    );

    draw_button(
        hdc,
        gp,
        s,
        hits,
        HitAction::AllowFirewall,
        margin + pad,
        fw_y + 80,
        card_w - pad * 2,
        38,
        "Permitir en Firewall (1 clic)",
        BtnStyle::Primary,
        13,
        11.0,
    );

    // Tarjeta 2: Verificá tu Wi-Fi y celular
    let wifi_y = 214;
    let wifi_h = 192;
    draw_card(gp, margin, wifi_y, card_w, wifi_h, C_SURFACE, C_BORDER, sc);

    SelectObject(hdc, section_font as _);
    SetTextColor(hdc, to_colorref(C_INK));
    draw_text_left(
        hdc,
        "2. Verificá tu Wi-Fi y celular",
        scale_px(margin + pad, sc),
        scale_px(wifi_y + 12, sc),
        scale_px(margin + card_w - pad, sc),
        scale_px(wifi_y + 32, sc),
    );

    SelectObject(hdc, body_font as _);
    SetTextColor(hdc, to_colorref(C_MUTED));
    let same_net = format!(
        "• Misma red: revisá en tu celular que su IP Wi-Fi empiece con {prefix} (si es distinta, están en redes separadas)."
    );
    draw_text_wrap(
        hdc,
        &same_net,
        scale_px(margin + pad, sc),
        scale_px(wifi_y + 36, sc),
        scale_px(margin + card_w - pad, sc),
        scale_px(wifi_y + 92, sc),
    );
    draw_text_wrap(
        hdc,
        "• iPhone (iOS): Configuración → Privacidad → Red local → activá tu navegador (o probá en Safari).",
        scale_px(margin + pad, sc),
        scale_px(wifi_y + 98, sc),
        scale_px(margin + card_w - pad, sc),
        scale_px(wifi_y + 152, sc),
    );

    if is_shared {
        SelectObject(hdc, small_font as _);
        SetTextColor(hdc, to_colorref(C_WARN_INK));
        draw_text_left(
            hdc,
            "Tu PC usa una red compartida (192.168.137.x).",
            scale_px(margin + pad, sc),
            scale_px(wifi_y + 158, sc),
            scale_px(margin + card_w - pad, sc),
            scale_px(wifi_y + 180, sc),
        );
    }

    // Pie: botón de autoprueba local
    draw_button(
        hdc,
        gp,
        s,
        hits,
        HitAction::TestLocalBrowser,
        margin,
        420,
        card_w,
        38,
        "Probar Wolf en esta PC (127.0.0.1)",
        BtnStyle::Secondary,
        13,
        11.0,
    );

    SelectObject(hdc, body_font as _);
    SetTextColor(hdc, to_colorref(C_SUBTLE));
    draw_text_wrap(
        hdc,
        "Si abre en la PC pero no en el celular, el bloqueo es de red o Firewall.",
        scale_px(margin, sc),
        scale_px(466, sc),
        scale_px(margin + card_w, sc),
        scale_px(506, sc),
    );

    SelectObject(hdc, old);
    DeleteObject(section_font as _);
    DeleteObject(body_font as _);
    DeleteObject(small_font as _);
}

unsafe fn render_settings_view(
    hdc: *mut c_void,
    gp: &GpCanvas,
    s: &SceneData<'_>,
    hits: &mut Vec<HitRegion>,
) {
    let sc = s.scale;
    let margin = 20;
    let card_w = BASE_CLIENT_W - margin * 2;
    let pad = 16;

    let section_font = create_ui_font(scale_px(13, sc), FW_SEMIBOLD as i32, "Segoe UI");
    let row_title_font = create_ui_font(scale_px(13, sc), FW_MEDIUM as i32, "Segoe UI");
    let body_font = create_ui_font(scale_px(12, sc), FW_NORMAL as i32, "Segoe UI");
    let seg_font = create_ui_font(scale_px(12, sc), FW_MEDIUM as i32, "Segoe UI");
    let old = SelectObject(hdc, seg_font as _);

    // Control segmentado superior de pestañas: [General | LoL y Datos]
    let tab_y = 62;
    let tab_h = 30;
    gp.fill_and_stroke_round_rect(
        scale_f(margin as f32, sc),
        scale_f(tab_y as f32, sc),
        scale_f(card_w as f32, sc),
        scale_f(tab_h as f32, sc),
        scale_f(10.0, sc),
        C_VERSION_BG,
        C_BORDER,
        1.0,
    );
    let half_w = (card_w - 4) / 2;
    for (tab, label, tx) in [
        (SettingsTab::General, "General", margin + 2),
        (SettingsTab::LolAndData, "LoL y Datos", margin + 2 + half_w),
    ] {
        let ty = tab_y + 2;
        let th = tab_h - 4;
        let action = HitAction::SelectSettingsTab(tab);
        let active = s.settings_tab == tab;
        let hovered = s.hovered == Some(action);
        if active {
            gp.fill_round_rect(
                scale_f(tx as f32, sc),
                scale_f(ty as f32, sc),
                scale_f(half_w as f32, sc),
                scale_f(th as f32, sc),
                scale_f(8.0, sc),
                C_SURFACE,
            );
            SetTextColor(hdc, to_colorref(C_INK));
        } else {
            if hovered {
                gp.fill_round_rect(
                    scale_f(tx as f32, sc),
                    scale_f(ty as f32, sc),
                    scale_f(half_w as f32, sc),
                    scale_f(th as f32, sc),
                    scale_f(8.0, sc),
                    C_SEC_HOVER,
                );
            }
            SetTextColor(hdc, to_colorref(if hovered { C_INK } else { C_MUTED }));
        }
        draw_text_center(
            hdc,
            label,
            scale_px(tx, sc),
            scale_px(ty, sc),
            scale_px(tx + half_w, sc),
            scale_px(ty + th, sc),
        );
        hits.push(HitRegion {
            action,
            rect: RECT {
                left: scale_px(tx, sc),
                top: scale_px(ty, sc),
                right: scale_px(tx + half_w, sc),
                bottom: scale_px(ty + th, sc),
            },
        });
    }

    if s.settings_tab == SettingsTab::General {
        // Tarjeta 1: Sistema (Iniciar con Windows + Firewall en 1 clic)
        let sys_y = 104;
        let sys_h = 136;
        draw_card(gp, margin, sys_y, card_w, sys_h, C_SURFACE, C_BORDER, sc);

        SelectObject(hdc, section_font as _);
        SetTextColor(hdc, to_colorref(C_MUTED));
        draw_text_left(
            hdc,
            "Sistema",
            scale_px(margin + pad, sc),
            scale_px(sys_y + 9, sc),
            scale_px(margin + card_w - pad, sc),
            scale_px(sys_y + 25, sc),
        );

        SelectObject(hdc, row_title_font as _);
        SetTextColor(hdc, to_colorref(C_INK));
        draw_text_left(
            hdc,
            "Iniciar con Windows",
            scale_px(margin + pad, sc),
            scale_px(sys_y + 30, sc),
            scale_px(margin + card_w - pad - 56, sc),
            scale_px(sys_y + 49, sc),
        );

        SelectObject(hdc, body_font as _);
        SetTextColor(hdc, to_colorref(C_MUTED));
        draw_text_wrap(
            hdc,
            "Abrir en bandeja al iniciar",
            scale_px(margin + pad, sc),
            scale_px(sys_y + 49, sc),
            scale_px(margin + card_w - pad - 56, sc),
            scale_px(sys_y + 68, sc),
        );

        let sw_x = margin + card_w - pad - 44;
        let sw_y = sys_y + 38;
        let sw_hovered = s.hovered == Some(HitAction::ToggleAutostart);
        let track_color = if s.autostart_on {
            if sw_hovered { C_PRIMARY_HOVER } else { C_PRIMARY }
        } else if sw_hovered {
            C_SWITCH_OFF_HOVER
        } else {
            C_SWITCH_OFF
        };
        gp.fill_round_rect(
            scale_f(sw_x as f32, sc),
            scale_f(sw_y as f32, sc),
            scale_f(44.0, sc),
            scale_f(24.0, sc),
            scale_f(12.0, sc),
            track_color,
        );
        let thumb_x = if s.autostart_on { sw_x + 23 } else { sw_x + 3 };
        gp.fill_ellipse(
            scale_f(thumb_x as f32, sc),
            scale_f((sw_y + 3) as f32, sc),
            scale_f(18.0, sc),
            scale_f(18.0, sc),
            C_WHITE,
        );
        hits.push(HitRegion {
            action: HitAction::ToggleAutostart,
            rect: RECT {
                left: scale_px(margin + pad, sc),
                top: scale_px(sys_y + 27, sc),
                right: scale_px(margin + card_w - pad, sc),
                bottom: scale_px(sys_y + 70, sc),
            },
        });

        gp.draw_line(
            scale_f((margin + pad) as f32, sc),
            scale_f((sys_y + 72) as f32, sc),
            scale_f((margin + card_w - pad) as f32, sc),
            scale_f((sys_y + 72) as f32, sc),
            C_DIVIDER,
            1.0,
        );

        SelectObject(hdc, row_title_font as _);
        SetTextColor(hdc, to_colorref(C_INK));
        draw_text_left(
            hdc,
            "Firewall de Windows",
            scale_px(margin + pad, sc),
            scale_px(sys_y + 80, sc),
            scale_px(margin + card_w - pad - 94, sc),
            scale_px(sys_y + 98, sc),
        );

        SelectObject(hdc, body_font as _);
        let (fw_sub, fw_sub_color) = match &s.firewall_feedback {
            Some((msg, ok)) => (msg.as_str(), if *ok { C_OK_TEXT } else { C_DANGER_INK }),
            None => ("Permitir puerto LAN (Privada/Pública)", C_MUTED),
        };
        SetTextColor(hdc, to_colorref(fw_sub_color));
        draw_text_wrap(
            hdc,
            fw_sub,
            scale_px(margin + pad, sc),
            scale_px(sys_y + 98, sc),
            scale_px(margin + card_w - pad - 94, sc),
            scale_px(sys_y + 130, sc),
        );

        draw_button(
            hdc,
            gp,
            s,
            hits,
            HitAction::AllowFirewall,
            margin + card_w - pad - 84,
            sys_y + 88,
            84,
            28,
            "Permitir",
            BtnStyle::Secondary,
            12,
            9.0,
        );

        // Tarjeta 2: Actualizaciones
        let upd_y = 250;
        let show_install = matches!(
            s.update_state,
            UpdateUiState::Available(_) | UpdateUiState::Downloading
        );
        let upd_h = if show_install { 178 } else { 134 };
        draw_card(gp, margin, upd_y, card_w, upd_h, C_SURFACE, C_BORDER, sc);

        SelectObject(hdc, section_font as _);
        SetTextColor(hdc, to_colorref(C_MUTED));
        draw_text_left(
            hdc,
            "Actualizaciones",
            scale_px(margin + pad, sc),
            scale_px(upd_y + 10, sc),
            scale_px(margin + card_w - pad, sc),
            scale_px(upd_y + 26, sc),
        );

        SelectObject(hdc, row_title_font as _);
        SetTextColor(hdc, to_colorref(C_INK));
        let installed = format!("Versión instalada: v{}", updater::CURRENT_VERSION);
        draw_text_left(
            hdc,
            &installed,
            scale_px(margin + pad, sc),
            scale_px(upd_y + 32, sc),
            scale_px(margin + card_w - pad, sc),
            scale_px(upd_y + 50, sc),
        );

        let (status_text, status_color) = match s.update_state {
            UpdateUiState::Idle => (
                "Comprobación manual desde GitHub Releases.".to_string(),
                C_MUTED,
            ),
            UpdateUiState::Checking => (
                "Consultando el último release disponible…".to_string(),
                C_MUTED,
            ),
            UpdateUiState::UpToDate => (
                format!("Estás al día (v{}).", updater::CURRENT_VERSION),
                C_OK_TEXT,
            ),
            UpdateUiState::Available(info) => (
                format!("Nueva versión disponible: v{}", info.version),
                C_INK,
            ),
            UpdateUiState::Downloading => (
                "Descargando e instalando actualización…".to_string(),
                C_INK,
            ),
            UpdateUiState::Error(msg) => (msg.clone(), C_DANGER_INK),
        };

        SelectObject(hdc, body_font as _);
        SetTextColor(hdc, to_colorref(status_color));
        draw_text_wrap(
            hdc,
            &status_text,
            scale_px(margin + pad, sc),
            scale_px(upd_y + 52, sc),
            scale_px(margin + card_w - pad, sc),
            scale_px(upd_y + 78, sc),
        );

        let check_label = if matches!(s.update_state, UpdateUiState::Checking) {
            "Buscando…"
        } else {
            "Buscar actualizaciones"
        };
        draw_button(
            hdc,
            gp,
            s,
            hits,
            HitAction::CheckUpdate,
            margin + pad,
            upd_y + 84,
            card_w - pad * 2,
            36,
            check_label,
            BtnStyle::Secondary,
            13,
            11.0,
        );

        if show_install {
            let install_label = match s.update_state {
                UpdateUiState::Available(info) => format!("Actualizar a v{}", info.version),
                UpdateUiState::Downloading => "Instalando…".to_string(),
                _ => "Actualizar".to_string(),
            };
            draw_button(
                hdc,
                gp,
                s,
                hits,
                HitAction::InstallUpdate,
                margin + pad,
                upd_y + 128,
                card_w - pad * 2,
                36,
                &install_label,
                BtnStyle::Primary,
                13,
                11.0,
            );
        }
    } else {
        // Pestaña LoL y Datos
        // Tarjeta 1: Preferencias de LoL (Tecla de Flash + Idioma regional Data Dragon)
        let pref_y = 104;
        let pref_h = 178;
        draw_card(gp, margin, pref_y, card_w, pref_h, C_SURFACE, C_BORDER, sc);

        SelectObject(hdc, section_font as _);
        SetTextColor(hdc, to_colorref(C_MUTED));
        draw_text_left(
            hdc,
            "Preferencias de LoL",
            scale_px(margin + pad, sc),
            scale_px(pref_y + 10, sc),
            scale_px(margin + card_w - pad, sc),
            scale_px(pref_y + 26, sc),
        );

        SelectObject(hdc, row_title_font as _);
        SetTextColor(hdc, to_colorref(C_INK));
        draw_text_left(
            hdc,
            "Tecla de Flash",
            scale_px(margin + pad, sc),
            scale_px(pref_y + 34, sc),
            scale_px(margin + card_w - pad - 134, sc),
            scale_px(pref_y + 52, sc),
        );

        SelectObject(hdc, body_font as _);
        SetTextColor(hdc, to_colorref(C_MUTED));
        draw_text_wrap(
            hdc,
            "En runas recomendadas",
            scale_px(margin + pad, sc),
            scale_px(pref_y + 52, sc),
            scale_px(margin + card_w - pad - 134, sc),
            scale_px(pref_y + 72, sc),
        );

        // Segmentado Flash: [Auto | D | F]
        let seg_x = margin + card_w - pad - 126;
        let seg_y = pref_y + 39;
        let seg_w = 126;
        let seg_h = 30;
        gp.fill_and_stroke_round_rect(
            scale_f(seg_x as f32, sc),
            scale_f(seg_y as f32, sc),
            scale_f(seg_w as f32, sc),
            scale_f(seg_h as f32, sc),
            scale_f(9.0, sc),
            C_BG,
            C_BORDER,
            1.0,
        );
        SelectObject(hdc, seg_font as _);
        for (slot, label, sx, sw) in [
            (FlashSlot::Auto, "Auto", seg_x + 2, 54),
            (FlashSlot::D, "D", seg_x + 56, 34),
            (FlashSlot::F, "F", seg_x + 90, 34),
        ] {
            let sy = seg_y + 2;
            let sh = seg_h - 4;
            let action = HitAction::SetFlashSlot(slot);
            let active = s.flash_slot == slot;
            let hovered = s.hovered == Some(action);
            if active {
                gp.fill_round_rect(
                    scale_f(sx as f32, sc),
                    scale_f(sy as f32, sc),
                    scale_f(sw as f32, sc),
                    scale_f(sh as f32, sc),
                    scale_f(7.0, sc),
                    if hovered { C_PRIMARY_HOVER } else { C_PRIMARY },
                );
                SetTextColor(hdc, to_colorref(C_WHITE));
            } else {
                if hovered {
                    gp.fill_round_rect(
                        scale_f(sx as f32, sc),
                        scale_f(sy as f32, sc),
                        scale_f(sw as f32, sc),
                        scale_f(sh as f32, sc),
                        scale_f(7.0, sc),
                        C_SURFACE,
                    );
                }
                SetTextColor(hdc, to_colorref(if hovered { C_INK } else { C_MUTED }));
            }
            draw_text_center(
                hdc,
                label,
                scale_px(sx, sc),
                scale_px(sy, sc),
                scale_px(sx + sw, sc),
                scale_px(sy + sh, sc),
            );
            hits.push(HitRegion {
                action,
                rect: RECT {
                    left: scale_px(sx, sc),
                    top: scale_px(sy, sc),
                    right: scale_px(sx + sw, sc),
                    bottom: scale_px(sy + sh, sc),
                },
            });
        }

        // Divisor
        gp.draw_line(
            scale_f((margin + pad) as f32, sc),
            scale_f((pref_y + 82) as f32, sc),
            scale_f((margin + card_w - pad) as f32, sc),
            scale_f((pref_y + 82) as f32, sc),
            C_DIVIDER,
            1.0,
        );

        SelectObject(hdc, row_title_font as _);
        SetTextColor(hdc, to_colorref(C_INK));
        draw_text_left(
            hdc,
            "Idioma de Data Dragon",
            scale_px(margin + pad, sc),
            scale_px(pref_y + 92, sc),
            scale_px(margin + card_w - pad, sc),
            scale_px(pref_y + 110, sc),
        );

        SelectObject(hdc, body_font as _);
        SetTextColor(hdc, to_colorref(C_MUTED));
        draw_text_left(
            hdc,
            "Nombres de campeones y runas según región",
            scale_px(margin + pad, sc),
            scale_px(pref_y + 110, sc),
            scale_px(margin + card_w - pad, sc),
            scale_px(pref_y + 128, sc),
        );

        // Segmentado Idioma regional: [México | Argentina | España]
        let loc_x = margin + pad;
        let loc_y = pref_y + 134;
        let loc_w = card_w - pad * 2;
        let loc_h = 32;
        gp.fill_and_stroke_round_rect(
            scale_f(loc_x as f32, sc),
            scale_f(loc_y as f32, sc),
            scale_f(loc_w as f32, sc),
            scale_f(loc_h as f32, sc),
            scale_f(9.0, sc),
            C_BG,
            C_BORDER,
            1.0,
        );
        SelectObject(hdc, seg_font as _);
        let lw = (loc_w - 4) / 3;
        for (i, &(code, label)) in SUPPORTED_LOCALES.iter().enumerate() {
            let sx = loc_x + 2 + (i as i32) * lw;
            let sy = loc_y + 2;
            let sw = if i == 2 {
                loc_x + loc_w - 2 - sx
            } else {
                lw
            };
            let sh = loc_h - 4;
            let action = HitAction::SetLocale(code);
            let active = s.locale.eq_ignore_ascii_case(code)
                || (code == "es_AR" && s.locale.eq_ignore_ascii_case("es_ARG"));
            let hovered = s.hovered == Some(action);
            if active {
                gp.fill_round_rect(
                    scale_f(sx as f32, sc),
                    scale_f(sy as f32, sc),
                    scale_f(sw as f32, sc),
                    scale_f(sh as f32, sc),
                    scale_f(7.0, sc),
                    if hovered { C_PRIMARY_HOVER } else { C_PRIMARY },
                );
                SetTextColor(hdc, to_colorref(C_WHITE));
            } else {
                if hovered {
                    gp.fill_round_rect(
                        scale_f(sx as f32, sc),
                        scale_f(sy as f32, sc),
                        scale_f(sw as f32, sc),
                        scale_f(sh as f32, sc),
                        scale_f(7.0, sc),
                        C_SURFACE,
                    );
                }
                SetTextColor(hdc, to_colorref(if hovered { C_INK } else { C_MUTED }));
            }
            draw_text_center(
                hdc,
                label,
                scale_px(sx, sc),
                scale_px(sy, sc),
                scale_px(sx + sw, sc),
                scale_px(sy + sh, sc),
            );
            hits.push(HitRegion {
                action,
                rect: RECT {
                    left: scale_px(sx, sc),
                    top: scale_px(sy, sc),
                    right: scale_px(sx + sw, sc),
                    bottom: scale_px(sy + sh, sc),
                },
            });
        }

        // Tarjeta 2: Datos y caché
        let data_y = 294;
        let data_h = 142;
        draw_card(gp, margin, data_y, card_w, data_h, C_SURFACE, C_BORDER, sc);

        SelectObject(hdc, section_font as _);
        SetTextColor(hdc, to_colorref(C_MUTED));
        draw_text_left(
            hdc,
            "Datos y caché",
            scale_px(margin + pad, sc),
            scale_px(data_y + 10, sc),
            scale_px(margin + card_w - pad, sc),
            scale_px(data_y + 26, sc),
        );

        SelectObject(hdc, row_title_font as _);
        SetTextColor(hdc, to_colorref(C_INK));
        draw_text_ellipsis(
            hdc,
            s.data_dir_label,
            scale_px(margin + pad, sc),
            scale_px(data_y + 34, sc),
            scale_px(margin + card_w - pad, sc),
            scale_px(data_y + 52, sc),
        );

        SelectObject(hdc, body_font as _);
        let (cache_text, cache_color) = match &s.cache_feedback {
            Some((msg, ok)) => (msg.clone(), if *ok { C_OK_TEXT } else { C_DANGER_INK }),
            None => (
                format!(
                    "Caché Data Dragon: {} · no borra dispositivos",
                    format_bytes_es(s.cache_size_bytes)
                ),
                C_MUTED,
            ),
        };
        SetTextColor(hdc, to_colorref(cache_color));
        draw_text_wrap(
            hdc,
            &cache_text,
            scale_px(margin + pad, sc),
            scale_px(data_y + 54, sc),
            scale_px(margin + card_w - pad, sc),
            scale_px(data_y + 84, sc),
        );

        let btn_w = (card_w - pad * 2 - 10) / 2;
        draw_button(
            hdc,
            gp,
            s,
            hits,
            HitAction::OpenDataDir,
            margin + pad,
            data_y + 92,
            btn_w,
            36,
            "Abrir carpeta",
            BtnStyle::Secondary,
            12,
            10.0,
        );
        draw_button(
            hdc,
            gp,
            s,
            hits,
            HitAction::ClearCache,
            margin + pad + btn_w + 10,
            data_y + 92,
            btn_w,
            36,
            "Limpiar caché",
            BtnStyle::Danger,
            12,
            10.0,
        );
    }

    DeleteObject(seg_font as _);

    // Pie discreto y equilibrado
    SelectObject(hdc, body_font as _);
    SetTextColor(hdc, to_colorref(C_SUBTLE));
    draw_text_center(
        hdc,
        "kindred-link · 100 % LAN · Sin telemetría",
        scale_px(margin, sc),
        scale_px(486, sc),
        scale_px(margin + card_w, sc),
        scale_px(506, sc),
    );

    SelectObject(hdc, old);
    DeleteObject(section_font as _);
    DeleteObject(row_title_font as _);
    DeleteObject(body_font as _);
}

#[allow(clippy::too_many_arguments)]
fn draw_card(
    gp: &GpCanvas,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    fill: u32,
    border: u32,
    sc: f32,
) {
    gp.fill_and_stroke_round_rect(
        scale_f(x as f32, sc),
        scale_f(y as f32, sc),
        scale_f(w as f32, sc),
        scale_f(h as f32, sc),
        scale_f(14.0, sc),
        fill,
        border,
        1.0,
    );
}

fn draw_status_dot(
    gp: &GpCanvas,
    x: i32,
    y: i32,
    halo_size: i32,
    core_color: u32,
    halo_color: u32,
    sc: f32,
) {
    gp.fill_ellipse(
        scale_f(x as f32, sc),
        scale_f(y as f32, sc),
        scale_f(halo_size as f32, sc),
        scale_f(halo_size as f32, sc),
        halo_color,
    );
    let inset = (halo_size as f32 * 0.23).max(2.0);
    let core = halo_size as f32 - inset * 2.0;
    gp.fill_ellipse(
        scale_f(x as f32 + inset, sc),
        scale_f(y as f32 + inset, sc),
        scale_f(core, sc),
        scale_f(core, sc),
        core_color,
    );
}

#[allow(clippy::too_many_arguments)]
unsafe fn draw_button(
    hdc: *mut c_void,
    gp: &GpCanvas,
    s: &SceneData<'_>,
    hits: &mut Vec<HitRegion>,
    action: HitAction,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    label: &str,
    style: BtnStyle,
    font_size: i32,
    radius: f32,
) {
    draw_button_inner(
        hdc, gp, s, hits, action, x, y, w, h, label, style, font_size, radius, false,
    );
}

#[allow(clippy::too_many_arguments)]
unsafe fn draw_button_left(
    hdc: *mut c_void,
    gp: &GpCanvas,
    s: &SceneData<'_>,
    hits: &mut Vec<HitRegion>,
    action: HitAction,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    label: &str,
    style: BtnStyle,
    font_size: i32,
    radius: f32,
) {
    draw_button_inner(
        hdc, gp, s, hits, action, x, y, w, h, label, style, font_size, radius, true,
    );
}

#[allow(clippy::too_many_arguments)]
unsafe fn draw_button_inner(
    hdc: *mut c_void,
    gp: &GpCanvas,
    s: &SceneData<'_>,
    hits: &mut Vec<HitRegion>,
    action: HitAction,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    label: &str,
    style: BtnStyle,
    font_size: i32,
    radius: f32,
    align_left: bool,
) {
    let sc = s.scale;
    let is_hovered = s.hovered == Some(action);
    let is_pressed = s.pressed == Some(action);

    let (fill, border, text_color) = match style {
        BtnStyle::Primary => {
            let bg = if is_pressed {
                C_PRIMARY_PRESS
            } else if is_hovered {
                C_PRIMARY_HOVER
            } else {
                C_PRIMARY
            };
            (bg, bg, C_WHITE)
        }
        BtnStyle::Secondary => {
            let bg = if is_pressed {
                C_SEC_PRESS
            } else if is_hovered {
                C_SEC_HOVER
            } else {
                C_SURFACE
            };
            (bg, C_SEC_BORDER, C_INK)
        }
        BtnStyle::Danger => {
            let bg = if is_pressed {
                C_DANGER_PRESS
            } else if is_hovered {
                C_DANGER_HOVER
            } else {
                C_DANGER_BG
            };
            (bg, C_DANGER_BORDER, C_DANGER_INK)
        }
        BtnStyle::Ghost => {
            let bg = if is_pressed {
                C_SEC_PRESS
            } else if is_hovered {
                C_SEC_HOVER
            } else {
                C_BG
            };
            let brd = if is_hovered || is_pressed {
                C_SEC_BORDER
            } else {
                C_BORDER
            };
            (bg, brd, C_MUTED)
        }
    };

    gp.fill_and_stroke_round_rect(
        scale_f(x as f32, sc),
        scale_f(y as f32, sc),
        scale_f(w as f32, sc),
        scale_f(h as f32, sc),
        scale_f(radius, sc),
        fill,
        border,
        1.0,
    );

    let font = create_ui_font(scale_px(font_size, sc), FW_MEDIUM as i32, "Segoe UI");
    let old = SelectObject(hdc, font as _);
    SetTextColor(hdc, to_colorref(text_color));

    let rect = RECT {
        left: scale_px(x, sc),
        top: scale_px(y, sc),
        right: scale_px(x + w, sc),
        bottom: scale_px(y + h, sc),
    };
    if align_left {
        draw_text_left(hdc, label, rect.left + scale_px(12, sc), rect.top, rect.right - scale_px(10, sc), rect.bottom);
    } else {
        draw_text_center(hdc, label, rect.left, rect.top, rect.right, rect.bottom);
    }

    SelectObject(hdc, old);
    DeleteObject(font as _);

    hits.push(HitRegion { action, rect });
}

unsafe fn create_ui_font(height: i32, weight: i32, face: &str) -> *mut c_void {
    let face_wide = to_wide(face);
    CreateFontW(
        -height,
        0,
        0,
        0,
        weight,
        0,
        0,
        0,
        0,
        0,
        0,
        CLEARTYPE_QUALITY as u32,
        0,
        face_wide.as_ptr(),
    )
}

unsafe fn draw_text_center(
    hdc: *mut c_void,
    text: &str,
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
) {
    let wide = to_wide(text);
    let mut rect = RECT {
        left,
        top,
        right,
        bottom,
    };
    DrawTextW(
        hdc,
        wide.as_ptr(),
        (wide.len() - 1) as i32,
        &mut rect,
        DT_CENTER | DT_SINGLELINE | DT_VCENTER,
    );
}

unsafe fn draw_text_left(
    hdc: *mut c_void,
    text: &str,
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
) {
    let wide = to_wide(text);
    let mut rect = RECT {
        left,
        top,
        right,
        bottom,
    };
    DrawTextW(
        hdc,
        wide.as_ptr(),
        (wide.len() - 1) as i32,
        &mut rect,
        DT_LEFT | DT_SINGLELINE | DT_VCENTER,
    );
}

unsafe fn draw_text_right(
    hdc: *mut c_void,
    text: &str,
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
) {
    let wide = to_wide(text);
    let mut rect = RECT {
        left,
        top,
        right,
        bottom,
    };
    const DT_RIGHT: u32 = 0x0002;
    DrawTextW(
        hdc,
        wide.as_ptr(),
        (wide.len() - 1) as i32,
        &mut rect,
        DT_RIGHT | DT_SINGLELINE | DT_VCENTER,
    );
}

unsafe fn draw_text_ellipsis(
    hdc: *mut c_void,
    text: &str,
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
) {
    let wide = to_wide(text);
    let mut rect = RECT {
        left,
        top,
        right,
        bottom,
    };
    DrawTextW(
        hdc,
        wide.as_ptr(),
        (wide.len() - 1) as i32,
        &mut rect,
        DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS,
    );
}

unsafe fn draw_text_wrap(
    hdc: *mut c_void,
    text: &str,
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
) {
    let wide = to_wide(text);
    let mut rect = RECT {
        left,
        top,
        right,
        bottom,
    };
    DrawTextW(
        hdc,
        wide.as_ptr(),
        (wide.len() - 1) as i32,
        &mut rect,
        DT_LEFT | DT_WORDBREAK,
    );
}

fn phase_label_es_popup(phase: &GameflowPhase) -> &str {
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

fn format_data_dir_label(dir: &std::path::Path) -> String {
    let raw = dir.to_string_lossy();
    if let Ok(lad) = std::env::var("LOCALAPPDATA") {
        if let Some(rest) = raw.strip_prefix(&lad) {
            return format!("%LOCALAPPDATA%{rest}");
        }
    }
    if dir.file_name().and_then(|n| n.to_str()) == Some("data") {
        return r"Modo portable · .\data".to_string();
    }
    raw.into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transport::auth::PairingChallenge;
    use crate::transport::net_ip::LanInterface;
    use std::net::Ipv4Addr;

    #[test]
    fn renders_visual_previews_when_requested() {
        let Ok(out_dir) = std::env::var("LAMB_RENDER_PREVIEW_DIR") else {
            return;
        };
        let dir = PathBuf::from(out_dir);
        std::fs::create_dir_all(&dir).unwrap();

        let model = QrPopupModel::new(
            vec![LanInterface {
                name: "Ethernet".to_string(),
                description: "Realtek PCIe".to_string(),
                ip: Ipv4Addr::new(192, 168, 1, 15),
                is_primary: true,
            }],
            None,
            35190,
            PairingChallenge {
                pair_token: "PreviewToken123456".to_string(),
                pin: "438583".to_string(),
                expires_at_ms: 200_000,
            },
        );
        let devices = vec![PublicPairedDevice {
            id: "dev1".to_string(),
            name: "Android · Brave".to_string(),
            created_at_ms: 1,
            last_seen_ms: 1,
        }];
        let activity = vec![
            ActivityEntry {
                time_hm: "18:49".into(),
                text: "Wolf: ban Blitzcrank".into(),
                outcome: ActivityOutcome::Ok,
            },
            ActivityEntry {
                time_hm: "18:49".into(),
                text: "Wolf: aceptar partida".into(),
                outcome: ActivityOutcome::Ok,
            },
            ActivityEntry {
                time_hm: "18:48".into(),
                text: "Wolf: buscar partida".into(),
                outcome: ActivityOutcome::Ok,
            },
            ActivityEntry {
                time_hm: "18:47".into(),
                text: "Conectado al cliente de LoL".into(),
                outcome: ActivityOutcome::Info,
            },
            ActivityEntry {
                time_hm: "18:45".into(),
                text: "Dispositivo vinculado (Android · Brave)".into(),
                outcome: ActivityOutcome::Info,
            },
        ];
        let idle_upd = UpdateUiState::Idle;
        let avail_upd = UpdateUiState::Available(ReleaseInfo {
            version: "0.2.0".to_string(),
            tag_name: "v0.2.0".to_string(),
            download_url: "https://github.com/Luchosdd/kindred-link/releases/download/v0.2.0/lamb.exe".to_string(),
        });

        let shared_model = QrPopupModel::new(
            vec![LanInterface {
                name: "Ethernet".to_string(),
                description: "ICS".to_string(),
                ip: Ipv4Addr::new(192, 168, 137, 226),
                is_primary: true,
            }],
            None,
            35190,
            PairingChallenge {
                pair_token: "PreviewToken123456".to_string(),
                pin: "438583".to_string(),
                expires_at_ms: 200_000,
            },
        );
        let multi_model = QrPopupModel::new(
            vec![
                LanInterface {
                    name: "Ethernet".to_string(),
                    description: "Realtek PCIe".to_string(),
                    ip: Ipv4Addr::new(192, 168, 1, 15),
                    is_primary: true,
                },
                LanInterface {
                    name: "Wi-Fi".to_string(),
                    description: "Intel".to_string(),
                    ip: Ipv4Addr::new(192, 168, 0, 22),
                    is_primary: false,
                },
            ],
            None,
            35190,
            PairingChallenge {
                pair_token: "PreviewToken123456".to_string(),
                pin: "438583".to_string(),
                expires_at_ms: 200_000,
            },
        );
        let cases = [
            ("status.png", PopupView::Status, SettingsTab::General, false, false, &model, &idle_upd, None),
            ("status_ip_changed.png", PopupView::Status, SettingsTab::General, false, false, &model, &idle_upd, Some(("192.168.1.12".to_string(), "192.168.1.15".to_string()))),
            ("status_expanded.png", PopupView::Status, SettingsTab::General, true, false, &model, &idle_upd, None),
            ("qr.png", PopupView::Qr, SettingsTab::General, false, false, &model, &idle_upd, None),
            ("qr_multi.png", PopupView::Qr, SettingsTab::General, false, false, &multi_model, &idle_upd, None),
            ("qr_shared.png", PopupView::Qr, SettingsTab::General, false, false, &shared_model, &idle_upd, None),
            ("help.png", PopupView::Help, SettingsTab::General, false, false, &shared_model, &idle_upd, None),
            ("settings_general.png", PopupView::Settings, SettingsTab::General, false, true, &model, &idle_upd, None),
            ("settings_update.png", PopupView::Settings, SettingsTab::General, false, true, &model, &avail_upd, None),
            ("settings_prefs.png", PopupView::Settings, SettingsTab::LolAndData, false, true, &model, &idle_upd, None),
        ];

        for (file, view, settings_tab, expanded, autostart_on, scene_model, upd_state, ip_notice) in cases {
            let w = BASE_CLIENT_W;
            let h = logical_client_height(view, expanded);
            unsafe {
                let screen_dc = GetDC(std::ptr::null_mut());
                let mem_dc = CreateCompatibleDC(screen_dc);
                let bmp = CreateCompatibleBitmap(screen_dc, w, h);
                let old_bmp = SelectObject(mem_dc, bmp as _);

                let scene = SceneData {
                    view,
                    settings_tab,
                    model: scene_model,
                    lcu_connected: true,
                    phase_label: "En lobby",
                    devices: &devices,
                    recent_activity: &activity,
                    log_expanded: expanded,
                    rescan_busy: false,
                    rescan_feedback: None,
                    firewall_feedback: None,
                    cache_feedback: None,
                    cache_size_bytes: 14_800_000,
                    data_dir_label: r"%LOCALAPPDATA%\KindredLink",
                    pairing_banner: None,
                    ip_change_notice: ip_notice,
                    autostart_on,
                    flash_slot: FlashSlot::F,
                    locale: "es_AR",
                    update_state: upd_state,
                    hovered: None,
                    pressed: None,
                    logo_icon: std::ptr::null_mut(),
                    now_ms: 81_000,
                    scale: 1.0,
                };
                let _ = render_scene(mem_dc, w, h, &scene);
                SelectObject(mem_dc, old_bmp);

                crate::ui::gdiplus::save_hbitmap_as_png(bmp as _, &dir.join(file)).unwrap();

                DeleteObject(bmp as _);
                DeleteDC(mem_dc);
                ReleaseDC(std::ptr::null_mut(), screen_dc);
            }
        }
    }
}
