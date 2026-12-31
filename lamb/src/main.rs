#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod config;
mod core;
mod ddragon;
mod lcu;
mod transport;
mod ui;
mod updater;

use crate::core::engine::LambEngine;
use crate::ddragon::cache::DDragonCache;
use crate::lcu::client::LcuClient;
use crate::lcu::discovery::discover_lockfile;
use crate::lcu::openapi_extractor::extract_and_save_contracts;
use crate::lcu::probe::{run_probe, run_role_write_test, run_swiftplay_read};
use crate::transport::auth::AuthManager;
use crate::transport::lan::build_router;
use crate::transport::net_ip::list_lan_interfaces;
use crate::transport::TransportContext;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::{Arc, RwLock};
use tokio::net::TcpListener;
use tokio::sync::Notify;

fn main() -> ExitCode {
    updater::cleanup_old_binary();
    let args: Vec<String> = std::env::args().skip(1).collect();

    // Sin argumentos (doble clic en Windows) o con `--tray`: modo bandeja del sistema.
    if args.is_empty() || args[0] == "--tray" {
        let port_override = if args.len() > 1 {
            parse_u16_flag(&args[1..], "--port")
        } else {
            None
        };
        let (data_dir, mut cfg) = load_runtime_config();
        if let Some(p) = port_override {
            cfg.port = p;
        }
        return match run_tray_mode(data_dir, cfg) {
            Ok(()) => ExitCode::SUCCESS,
            Err(err) => {
                attach_parent_console_if_release();
                eprintln!("Error iniciando Lamb en bandeja del sistema: {err}");
                ExitCode::FAILURE
            }
        };
    }

    // En builds release (`windows_subsystem = "windows"`), adjuntar consola para modos CLI.
    attach_parent_console_if_release();

    let (data_dir, mut cfg) = load_runtime_config();

    if args.iter().any(|a| a == "--help" || a == "-h") {
        print_help();
        return ExitCode::SUCCESS;
    }

    let rt = match tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
    {
        Ok(rt) => rt,
        Err(err) => {
            eprintln!("Error inicializando runtime Tokio: {err}");
            return ExitCode::FAILURE;
        }
    };

    rt.block_on(async move {
        let custom_install = cfg.league_install_path.as_deref();

        match args[0].as_str() {
            "--serve" => {
                if let Some(port) = parse_u16_flag(&args[1..], "--port") {
                    cfg.port = port;
                }
                match run_serve(data_dir, cfg).await {
                    Ok(()) => ExitCode::SUCCESS,
                    Err(err) => {
                        eprintln!("Error en servidor LAN de Lamb: {err}");
                        ExitCode::FAILURE
                    }
                }
            }
            "--extract-openapi" => {
                let output_dir = args
                    .get(1)
                    .map(PathBuf::from)
                    .unwrap_or_else(default_contracts_dir);

                let (lockfile_path, creds) = match discover_lockfile(custom_install) {
                    Ok(found) => found,
                    Err(err) => {
                        eprintln!("Error: {err}");
                        return ExitCode::FAILURE;
                    }
                };
                println!("Lockfile encontrado en: {}", lockfile_path.display());

                let client = match LcuClient::from_credentials(&creds) {
                    Ok(c) => c,
                    Err(err) => {
                        eprintln!("Error: {err}");
                        return ExitCode::FAILURE;
                    }
                };

                match extract_and_save_contracts(&client, &output_dir).await {
                    Ok(summary) => {
                        println!("Contratos extraídos en: {}", output_dir.display());
                        println!("  Spec: {}", summary.spec_version);
                        println!("  Rutas MVP retenidas: {}", summary.kept_paths);
                        println!("  Esquemas retenidos: {}", summary.kept_schemas);
                        println!("  Eventos /Help MVP: {}", summary.kept_events);
                        println!(
                            "  Incluye position-preferences (Draft/Ranked): {}",
                            summary.has_position_preferences
                        );
                        println!(
                            "  Incluye player-slots (Swiftplay): {}",
                            summary.has_swiftplay_player_slots
                        );
                        ExitCode::SUCCESS
                    }
                    Err(err) => {
                        eprintln!("Error extrayendo contratos OpenAPI: {err}");
                        ExitCode::FAILURE
                    }
                }
            }
            "--probe" => {
                let listen_secs = parse_u64_flag(&args[1..], "--listen-secs").unwrap_or(15);

                let (lockfile_path, creds) = match discover_lockfile(custom_install) {
                    Ok(found) => found,
                    Err(err) => {
                        eprintln!("Error: {err}");
                        return ExitCode::FAILURE;
                    }
                };
                println!("Lockfile encontrado en: {}", lockfile_path.display());

                let client = match LcuClient::from_credentials(&creds) {
                    Ok(c) => c,
                    Err(err) => {
                        eprintln!("Error: {err}");
                        return ExitCode::FAILURE;
                    }
                };

                match run_probe(&creds, &client, listen_secs).await {
                    Ok(()) => ExitCode::SUCCESS,
                    Err(err) => {
                        eprintln!("Error en probe LCU: {err}");
                        ExitCode::FAILURE
                    }
                }
            }
            "--test-write-roles" => {
                if args.len() < 3 {
                    eprintln!(
                        "Uso: lamb --test-write-roles <PRIMER_ROL> <SEGUNDO_ROL> [--no-restore]"
                    );
                    return ExitCode::FAILURE;
                }
                let first = &args[1];
                let second = &args[2];
                let restore = !args[3..].iter().any(|a| a == "--no-restore");

                let (_, creds) = match discover_lockfile(custom_install) {
                    Ok(found) => found,
                    Err(err) => {
                        eprintln!("Error: {err}");
                        return ExitCode::FAILURE;
                    }
                };
                let client = match LcuClient::from_credentials(&creds) {
                    Ok(c) => c,
                    Err(err) => {
                        eprintln!("Error: {err}");
                        return ExitCode::FAILURE;
                    }
                };

                match run_role_write_test(&client, first, second, restore).await {
                    Ok(()) => ExitCode::SUCCESS,
                    Err(err) => {
                        eprintln!("Error en prueba de escritura de roles: {err}");
                        ExitCode::FAILURE
                    }
                }
            }
            "--test-read-swiftplay" => {
                let (_, creds) = match discover_lockfile(custom_install) {
                    Ok(found) => found,
                    Err(err) => {
                        eprintln!("Error: {err}");
                        return ExitCode::FAILURE;
                    }
                };
                let client = match LcuClient::from_credentials(&creds) {
                    Ok(c) => c,
                    Err(err) => {
                        eprintln!("Error: {err}");
                        return ExitCode::FAILURE;
                    }
                };

                match run_swiftplay_read(&client).await {
                    Ok(()) => ExitCode::SUCCESS,
                    Err(err) => {
                        eprintln!("Error leyendo lobby Swiftplay: {err}");
                        ExitCode::FAILURE
                    }
                }
            }
            other => {
                eprintln!("Comando desconocido: {other}\n");
                print_help();
                ExitCode::FAILURE
            }
        }
    })
}

fn load_runtime_config() -> (PathBuf, config::AppConfig) {
    match config::resolve_data_dir() {
        Ok(dir) => match config::load_or_default(&dir) {
            Ok(cfg) => (dir, cfg),
            Err(_) => (dir, config::AppConfig::default()),
        },
        Err(_) => (PathBuf::from("data"), config::AppConfig::default()),
    }
}

#[cfg(windows)]
struct SingleInstanceGuard(windows_sys::Win32::Foundation::HANDLE);

#[cfg(windows)]
impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                windows_sys::Win32::Foundation::CloseHandle(self.0);
            }
        }
    }
}

#[cfg(windows)]
fn acquire_single_instance_or_focus() -> Option<SingleInstanceGuard> {
    use windows_sys::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
    use windows_sys::Win32::System::Threading::CreateMutexW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{FindWindowW, PostMessageW};

    let mutex_name = ui::to_wide("Local\\KindredLinkLambSingleInstance");
    unsafe {
        let handle = CreateMutexW(std::ptr::null(), 0, mutex_name.as_ptr());
        if !handle.is_null() && GetLastError() == ERROR_ALREADY_EXISTS {
            let class_name = ui::to_wide(ui::tray::TRAY_CLASS_NAME);
            let existing = FindWindowW(class_name.as_ptr(), std::ptr::null());
            if !existing.is_null() {
                PostMessageW(existing, ui::tray::WM_BRING_TO_FRONT, 0, 0);
            }
            windows_sys::Win32::Foundation::CloseHandle(handle);
            return None;
        }
        Some(SingleInstanceGuard(handle))
    }
}

#[cfg(windows)]
fn run_tray_mode(data_dir: PathBuf, cfg: config::AppConfig) -> Result<(), String> {
    let Some(_instance_guard) = acquire_single_instance_or_focus() else {
        return Ok(());
    };

    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(|e| format!("no se pudo iniciar Tokio: {e}"))?;

    let port = cfg.port;
    let bind_addr = SocketAddr::from(([0, 0, 0, 0], port));
    let listener = match rt.block_on(TcpListener::bind(bind_addr)) {
        Ok(l) => l,
        Err(err) => {
            let msg = format!(
                "No se pudo iniciar Lamb en el puerto {port}.\n\nEs posible que ya haya otra instancia de Lamb ejecutándose o que el puerto esté ocupado por otro programa.\n\nDetalle: {err}"
            );
            show_error_dialog("Lamb — kindred-link", &msg);
            return Err(format!("no se pudo escuchar en {bind_addr}: {err}"));
        }
    };

    let ddragon = Arc::new(DDragonCache::new(&data_dir).map_err(|e| e.to_string())?);
    let auth = Arc::new(AuthManager::load(&data_dir));
    let engine = LambEngine::new(
        cfg.league_install_path.clone(),
        cfg.locale.clone(),
        cfg.flash_slot,
        Arc::clone(&ddragon),
    );
    let shutdown = Arc::new(Notify::new());
    let shared_cfg = Arc::new(RwLock::new(cfg));

    let supervisor_engine = Arc::clone(&engine);
    let supervisor_shutdown = Arc::clone(&shutdown);
    let server_engine = Arc::clone(&engine);
    let server_ddragon = Arc::clone(&ddragon);
    let server_auth = Arc::clone(&auth);
    let server_shutdown = Arc::clone(&shutdown);
    let server_cfg = Arc::clone(&shared_cfg);
    let server_data_dir = data_dir.clone();

    let rt_handle = rt.handle().clone();
    spawn_auth_activity_bridge(
        Arc::clone(&engine),
        Arc::clone(&auth),
        Arc::clone(&shutdown),
        &rt_handle,
    );
    rt_handle.spawn(async move {
        supervisor_engine
            .run_lcu_supervisor(supervisor_shutdown)
            .await;
    });

    rt_handle.spawn(async move {
        let app = build_router(TransportContext {
            engine: server_engine,
            ddragon: server_ddragon,
            auth: server_auth,
            config: server_cfg,
            data_dir: server_data_dir,
        });
        let _ = axum::serve(listener, app)
            .with_graceful_shutdown(async move {
                server_shutdown.notified().await;
            })
            .await;
    });

    let res = ui::tray::run_tray_app(
        engine,
        auth,
        data_dir,
        shared_cfg,
        port,
        Arc::clone(&shutdown),
        &rt_handle,
    );

    shutdown.notify_waiters();
    rt.shutdown_timeout(std::time::Duration::from_secs(2));
    res
}

fn spawn_auth_activity_bridge(
    engine: Arc<LambEngine>,
    auth: Arc<AuthManager>,
    shutdown: Arc<Notify>,
    rt_handle: &tokio::runtime::Handle,
) {
    use crate::core::activity::ActivityOutcome;
    use crate::transport::auth::AuthEvent;

    let mut rx = auth.subscribe();
    rt_handle.spawn(async move {
        loop {
            tokio::select! {
                _ = shutdown.notified() => break,
                ev = rx.recv() => {
                    match ev {
                        Ok(AuthEvent::Paired { device_name, already_paired: false }) => {
                            engine.record_activity(
                                format!("Dispositivo vinculado ({device_name})"),
                                ActivityOutcome::Info,
                            );
                        }
                        Ok(AuthEvent::Paired { device_name, already_paired: true }) => {
                            engine.record_activity(
                                format!("Dispositivo reconocido ({device_name})"),
                                ActivityOutcome::Info,
                            );
                        }
                        Ok(AuthEvent::Revoked) => {
                            engine.record_activity(
                                "Dispositivo desvinculado",
                                ActivityOutcome::Info,
                            );
                        }
                        Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {}
                        Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                    }
                }
            }
        }
    });
}

#[cfg(windows)]
fn show_error_dialog(title: &str, message: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK};
    let title_w = ui::to_wide(title);
    let msg_w = ui::to_wide(message);
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            msg_w.as_ptr(),
            title_w.as_ptr(),
            MB_OK | MB_ICONERROR,
        );
    }
}

#[cfg(not(windows))]
fn run_tray_mode(_data_dir: PathBuf, _cfg: config::AppConfig) -> Result<(), String> {
    Err("el modo bandeja del sistema solo está disponible en Windows".to_string())
}

#[cfg(all(windows, not(debug_assertions)))]
fn attach_parent_console_if_release() {
    use windows_sys::Win32::System::Console::{AttachConsole, ATTACH_PARENT_PROCESS};
    unsafe {
        let _ = AttachConsole(ATTACH_PARENT_PROCESS);
    }
}

#[cfg(any(not(windows), debug_assertions))]
fn attach_parent_console_if_release() {}

async fn run_serve(data_dir: PathBuf, cfg: config::AppConfig) -> Result<(), String> {
    let ddragon = Arc::new(DDragonCache::new(&data_dir).map_err(|e| e.to_string())?);
    let auth = Arc::new(AuthManager::load(&data_dir));
    let engine = LambEngine::new(
        cfg.league_install_path.clone(),
        cfg.locale.clone(),
        cfg.flash_slot,
        Arc::clone(&ddragon),
    );

    let shutdown = Arc::new(Notify::new());
    spawn_auth_activity_bridge(
        Arc::clone(&engine),
        Arc::clone(&auth),
        Arc::clone(&shutdown),
        &tokio::runtime::Handle::current(),
    );
    let supervisor_engine = Arc::clone(&engine);
    let supervisor_shutdown = Arc::clone(&shutdown);
    let supervisor_task = tokio::spawn(async move {
        supervisor_engine
            .run_lcu_supervisor(supervisor_shutdown)
            .await;
    });

    let challenge = auth.create_pairing_challenge();
    let interfaces = list_lan_interfaces(cfg.preferred_lan_ip.as_deref());

    let bind_addr = SocketAddr::from(([0, 0, 0, 0], cfg.port));
    let listener = TcpListener::bind(bind_addr)
        .await
        .map_err(|e| format!("no se pudo escuchar en {bind_addr}: {e}"))?;

    println!("Lamb (modo consola) iniciado en {bind_addr}");
    println!("  Carpeta de datos: {}", data_dir.display());
    println!("  Localización Data Dragon: {}", cfg.locale);
    println!(
        "  PIN temporal de vinculación (120s, un solo uso): {}",
        challenge.pin
    );

    if let Some(primary) = interfaces.first() {
        println!(
            "  URL principal LAN ({}): http://{}:{}/?pair={}",
            primary.name, primary.ip, cfg.port, challenge.pair_token
        );
        for extra in interfaces.iter().skip(1) {
            println!(
                "  URL alternativa LAN ({}): http://{}:{}/?pair={}",
                extra.name, extra.ip, cfg.port, challenge.pair_token
            );
        }
    } else {
        println!(
            "  Aviso: no se detectó interfaz LAN física; URL local: http://127.0.0.1:{}/?pair={}",
            cfg.port, challenge.pair_token
        );
    }

    println!("Presioná Ctrl+C para detener.");

    let shared_cfg = Arc::new(RwLock::new(cfg));
    let app = build_router(TransportContext {
        engine,
        ddragon,
        auth,
        config: shared_cfg,
        data_dir,
    });

    let server_shutdown = Arc::clone(&shutdown);
    axum::serve(listener, app)
        .with_graceful_shutdown(async move {
            let _ = tokio::signal::ctrl_c().await;
            server_shutdown.notify_waiters();
        })
        .await
        .map_err(|e| e.to_string())?;

    let _ = supervisor_task.await;
    Ok(())
}

fn default_contracts_dir() -> PathBuf {
    let relative = PathBuf::from("docs").join("lcu-contracts");
    if relative.exists() {
        return relative;
    }
    PathBuf::from("..").join("docs").join("lcu-contracts")
}

fn parse_u64_flag(args: &[String], flag: &str) -> Option<u64> {
    let prefix = format!("{flag}=");
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        if arg == flag {
            return iter.next()?.parse::<u64>().ok();
        }
        if let Some(rest) = arg.strip_prefix(&prefix) {
            return rest.parse::<u64>().ok();
        }
    }
    None
}

fn parse_u16_flag(args: &[String], flag: &str) -> Option<u16> {
    parse_u64_flag(args, flag).and_then(|v| u16::try_from(v).ok())
}

fn print_help() {
    println!(
        "lamb — Host nativo liviano para kindred-link

Uso:
  lamb [--tray] [--port N]
      Inicia en la bandeja del sistema con ventana nativa QR (modo por defecto).

  lamb --serve [--port N]
      Inicia el motor de estado, supervisor LCU, caché Data Dragon y servidor LAN en consola.

  lamb --extract-openapi [carpeta_destino]
      Extrae el subconjunto OpenAPI (o fallback POST /Help) y eventos MVP.

  lamb --probe [--listen-secs N]
      Lee estado básico de la LCU y escucha eventos WebSocket selectivos.

  lamb --test-write-roles <PRIMER_ROL> <SEGUNDO_ROL> [--no-restore]
      Prueba reversible de lectura/escritura en position-preferences (Draft/Ranked).

  lamb --test-read-swiftplay
      Inspecciona la estructura redactada del lobby y player-slots de Swiftplay.

  lamb --help
      Muestra esta ayuda."
    );
}
