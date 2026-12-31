use std::io;

pub fn set_autostart(enabled: bool) -> io::Result<()> {
    #[cfg(target_os = "linux")]
    {
        set_linux_autostart(enabled)
    }
    #[cfg(target_os = "windows")]
    {
        set_windows_autostart(enabled)
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        let _ = enabled;
        Ok(())
    }
}

#[cfg(target_os = "linux")]
fn set_linux_autostart(enabled: bool) -> io::Result<()> {
    use directories::BaseDirs;
    use std::fs;

    let Some(base) = BaseDirs::new() else {
        return Ok(());
    };
    let autostart_dir = base.config_dir().join("autostart");
    let desktop_file = autostart_dir.join("io.github.Ghostyshka.Snowdrift.desktop");

    if !enabled {
        if desktop_file.exists() {
            fs::remove_file(desktop_file)?;
        }
        return Ok(());
    }

    fs::create_dir_all(&autostart_dir)?;

    let exec_cmd = if std::env::var_os("FLATPAK_ID").is_some() {
        "flatpak run io.github.Ghostyshka.Snowdrift".to_string()
    } else {
        std::env::current_exe()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|_| "snowdrift".to_string())
    };

    let content = format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name=Snowdrift\n\
         Comment=Desktop snowfall overlay\n\
         Exec={exec_cmd}\n\
         Icon=io.github.Ghostyshka.Snowdrift\n\
         Terminal=false\n\
         Categories=Utility;\n\
         X-GNOME-Autostart-enabled=true\n"
    );
    fs::write(desktop_file, content)
}

#[cfg(target_os = "windows")]
fn set_windows_autostart(enabled: bool) -> io::Result<()> {
    use std::ptr::null_mut;
    use windows_sys::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, KEY_SET_VALUE, REG_SZ, RegCloseKey, RegDeleteValueW,
        RegOpenKeyExW, RegSetValueExW,
    };

    let subkey: Vec<u16> = "Software\\Microsoft\\Windows\\CurrentVersion\\Run\0"
        .encode_utf16()
        .collect();
    let value_name: Vec<u16> = "Snowdrift\0".encode_utf16().collect();

    unsafe {
        let mut hkey: HKEY = null_mut();
        let status = RegOpenKeyExW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            0,
            KEY_SET_VALUE,
            &mut hkey,
        );
        if status != 0 {
            return Err(io::Error::from_raw_os_error(status as i32));
        }

        let result = if enabled {
            let exe = std::env::current_exe()?;
            let quoted = format!("\"{}\"\0", exe.display());
            let wide: Vec<u16> = quoted.encode_utf16().collect();
            let byte_len = (wide.len() * 2) as u32;
            let set_status = RegSetValueExW(
                hkey,
                value_name.as_ptr(),
                0,
                REG_SZ,
                wide.as_ptr().cast::<u8>(),
                byte_len,
            );
            if set_status == 0 {
                Ok(())
            } else {
                Err(io::Error::from_raw_os_error(set_status as i32))
            }
        } else {
            let _ = RegDeleteValueW(hkey, value_name.as_ptr());
            Ok(())
        };

        RegCloseKey(hkey);
        result
    }
}
