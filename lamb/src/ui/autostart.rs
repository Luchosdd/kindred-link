use std::path::Path;

pub const AUTOSTART_VALUE_NAME: &str = "KindredLinkLamb";

/// Formatea la línea de comando entrecomillada para `HKCU\...\Run`.
pub fn format_run_command(exe_path: &Path) -> String {
    format!("\"{}\"", exe_path.display())
}

#[cfg(windows)]
pub fn is_autostart_enabled() -> bool {
    use crate::ui::to_wide;
    use windows_sys::Win32::Foundation::ERROR_SUCCESS;
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ,
    };

    let subkey = to_wide(r"Software\Microsoft\Windows\CurrentVersion\Run");
    let value_name = to_wide(AUTOSTART_VALUE_NAME);
    let mut hkey: HKEY = std::ptr::null_mut();

    unsafe {
        if RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_READ, &mut hkey)
            != ERROR_SUCCESS
        {
            return false;
        }
        let mut size: u32 = 0;
        let status = RegQueryValueExW(
            hkey,
            value_name.as_ptr(),
            std::ptr::null(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            &mut size,
        );
        RegCloseKey(hkey);
        status == ERROR_SUCCESS && size > 0
    }
}

#[cfg(windows)]
pub fn set_autostart_enabled(enabled: bool) -> Result<(), String> {
    use crate::ui::to_wide;
    use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER,
        KEY_SET_VALUE, REG_SZ,
    };

    let subkey = to_wide(r"Software\Microsoft\Windows\CurrentVersion\Run");
    let value_name = to_wide(AUTOSTART_VALUE_NAME);
    let mut hkey: HKEY = std::ptr::null_mut();

    unsafe {
        let open_status = RegOpenKeyExW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            0,
            KEY_SET_VALUE,
            &mut hkey,
        );
        if open_status != ERROR_SUCCESS {
            return Err(format!("no se pudo abrir HKCU\\...\\Run (código {open_status})"));
        }

        let res = if enabled {
            match std::env::current_exe() {
                Ok(exe_path) => {
                    let cmd = format_run_command(&exe_path);
                    let cmd_wide = to_wide(&cmd);
                    let byte_len = (cmd_wide.len() * std::mem::size_of::<u16>()) as u32;
                    let status = RegSetValueExW(
                        hkey,
                        value_name.as_ptr(),
                        0,
                        REG_SZ,
                        cmd_wide.as_ptr() as *const u8,
                        byte_len,
                    );
                    if status == ERROR_SUCCESS {
                        Ok(())
                    } else {
                        Err(format!("no se pudo escribir valor de inicio automático (código {status})"))
                    }
                }
                Err(e) => Err(format!("no se pudo obtener la ruta de lamb.exe: {e}")),
            }
        } else {
            let status = RegDeleteValueW(hkey, value_name.as_ptr());
            if status == ERROR_SUCCESS || status == ERROR_FILE_NOT_FOUND {
                Ok(())
            } else {
                Err(format!("no se pudo quitar el inicio automático (código {status})"))
            }
        };

        RegCloseKey(hkey);
        res
    }
}

#[cfg(not(windows))]
pub fn is_autostart_enabled() -> bool {
    false
}

#[cfg(not(windows))]
pub fn set_autostart_enabled(_enabled: bool) -> Result<(), String> {
    Err("inicio con Windows solo está disponible en Windows".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quotes_executable_path_for_run_key() {
        let cmd = format_run_command(Path::new(r"C:\Program Files\Kindred Link\lamb.exe"));
        assert_eq!(cmd, r#""C:\Program Files\Kindred Link\lamb.exe""#);
    }
}
