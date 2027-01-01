use std::path::Path;

pub const FIREWALL_RULE_NAME: &str = "Kindred Link (Lamb)";

/// Construye los argumentos para `netsh.exe` creando la regla de entrada TCP exacta para `lamb.exe`.
pub fn build_firewall_netsh_args(exe_path: &Path, port: u16) -> String {
    format!(
        "advfirewall firewall add rule name=\"{FIREWALL_RULE_NAME}\" dir=in action=allow program=\"{}\" protocol=TCP localport={port} profile=private,public enable=yes",
        exe_path.display()
    )
}

/// URL local de autoprueba para verificar que Lamb responde en la propia PC.
pub fn local_test_url(port: u16) -> String {
    format!("http://127.0.0.1:{port}/")
}

/// Solicita elevación UAC estándar **únicamente bajo clic explícito del usuario**
/// para permitir `lamb.exe` en el Firewall de Windows (perfiles Privada y Pública).
#[cfg(windows)]
pub fn request_firewall_allow_rule(port: u16) -> Result<(), String> {
    use crate::ui::to_wide;
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_HIDE;

    let exe_path = std::env::current_exe()
        .map_err(|_| "No se pudo obtener la ruta de lamb.exe.".to_string())?;
    let args = build_firewall_netsh_args(&exe_path, port);
    let verb = to_wide("runas");
    let program = to_wide("netsh.exe");
    let params = to_wide(&args);

    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            program.as_ptr(),
            params.as_ptr(),
            std::ptr::null(),
            SW_HIDE,
        )
    };

    if result as isize > 32 {
        Ok(())
    } else {
        Err("Permiso cancelado o no disponible.".to_string())
    }
}

/// Abre `http://127.0.0.1:<puerto>/` en el navegador predeterminado para probar Lamb localmente.
#[cfg(windows)]
pub fn open_local_test_in_browser(port: u16) -> Result<(), String> {
    use crate::ui::to_wide;
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    let url = local_test_url(port);
    let verb = to_wide("open");
    let target = to_wide(&url);

    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            target.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    };

    if result as isize > 32 {
        Ok(())
    } else {
        Err("No se pudo abrir el navegador.".to_string())
    }
}

/// Abre una carpeta local en el Explorador de Windows (bajo clic explícito del usuario).
#[cfg(windows)]
pub fn open_directory_in_explorer(dir: &Path) -> Result<(), String> {
    use crate::ui::to_wide;
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    let _ = std::fs::create_dir_all(dir);
    let verb = to_wide("open");
    let target = to_wide(&dir.to_string_lossy());

    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            target.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    };

    if result as isize > 32 {
        Ok(())
    } else {
        Err("No se pudo abrir la carpeta de datos.".to_string())
    }
}

#[cfg(not(windows))]
pub fn request_firewall_allow_rule(_port: u16) -> Result<(), String> {
    Err("La regla de Firewall solo está disponible en Windows.".to_string())
}

#[cfg(not(windows))]
pub fn open_local_test_in_browser(_port: u16) -> Result<(), String> {
    Err("Abrir navegador local solo está disponible en Windows.".to_string())
}

#[cfg(not(windows))]
pub fn open_directory_in_explorer(_dir: &Path) -> Result<(), String> {
    Err("Abrir carpeta solo está disponible en Windows.".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_exact_netsh_firewall_rule_and_local_url() {
        let args = build_firewall_netsh_args(Path::new(r"D:\Programas\Kindred Link\lamb.exe"), 35190);
        assert!(args.contains(r#"name="Kindred Link (Lamb)""#));
        assert!(args.contains(r#"program="D:\Programas\Kindred Link\lamb.exe""#));
        assert!(args.contains("dir=in action=allow"));
        assert!(args.contains("protocol=TCP localport=35190"));
        assert!(args.contains("profile=private,public enable=yes"));
        assert_eq!(local_test_url(35190), "http://127.0.0.1:35190/");
    }
}
