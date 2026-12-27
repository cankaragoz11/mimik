//! "Start with Windows": one value under the current user's Run key. No admin
//! rights, and the uninstaller removes the value together with the app.

/// Passed by Windows at sign-in, so the app knows nobody clicked it open.
pub const FLAG: &str = "--autostart";

pub fn launched_at_sign_in() -> bool {
    std::env::args().any(|a| a == FLAG)
}

#[cfg(windows)]
mod imp {
    use windows::core::{Error, HSTRING, PCWSTR};
    use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, WIN32_ERROR};
    use windows::Win32::System::Registry::{
        RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ,
        RRF_RT_REG_BINARY, RRF_RT_REG_SZ,
    };

    /// Must match `productName`: the uninstaller deletes the value by that name.
    const NAME: &str = "Mimik";

    /// The two registry keys involved; tests use throwaway ones.
    pub struct Keys {
        pub run: String,
        pub approved: String,
    }

    impl Default for Keys {
        fn default() -> Self {
            let base = r"Software\Microsoft\Windows\CurrentVersion";
            Self {
                run: format!(r"{base}\Run"),
                // Task Manager's "Startup apps" page keeps its on/off switch here.
                approved: format!(r"{base}\Explorer\StartupApproved\Run"),
            }
        }
    }

    fn check(r: WIN32_ERROR) -> Result<(), String> {
        r.ok().map_err(|e: Error| e.message())
    }

    fn delete(key: &str) -> Result<(), String> {
        let r = unsafe {
            RegDeleteKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(key), &HSTRING::from(NAME))
        };
        // Nothing there is what we wanted.
        if r == ERROR_FILE_NOT_FOUND {
            return Ok(());
        }
        check(r)
    }

    impl Keys {
        pub fn enabled(&self) -> bool {
            let name = HSTRING::from(NAME);
            let exists = unsafe {
                RegGetValueW(
                    HKEY_CURRENT_USER,
                    &HSTRING::from(self.run.as_str()),
                    &name,
                    RRF_RT_REG_SZ,
                    None,
                    None,
                    None,
                )
            }
            .is_ok();
            exists && !self.blocked_in_task_manager(&name)
        }

        /// First byte odd = switched off by the user; no value = never touched.
        fn blocked_in_task_manager(&self, name: &HSTRING) -> bool {
            let mut data = [0u8; 12];
            let mut len = data.len() as u32;
            let r = unsafe {
                RegGetValueW(
                    HKEY_CURRENT_USER,
                    &HSTRING::from(self.approved.as_str()),
                    name,
                    RRF_RT_REG_BINARY,
                    None,
                    Some(data.as_mut_ptr().cast()),
                    Some(&mut len),
                )
            };
            r.is_ok() && len > 0 && data[0] & 1 == 1
        }

        pub fn set(&self, on: bool, exe: &str) -> Result<(), String> {
            if !on {
                return delete(&self.run);
            }
            let command = HSTRING::from(format!("\"{exe}\" {}", super::FLAG));
            // The stored length includes the closing NUL.
            let bytes = (command.len() + 1) * 2;
            check(unsafe {
                RegSetKeyValueW(
                    HKEY_CURRENT_USER,
                    &HSTRING::from(self.run.as_str()),
                    &HSTRING::from(NAME),
                    REG_SZ.0,
                    Some(PCWSTR(command.as_ptr()).0.cast()),
                    bytes as u32,
                )
            })?;
            // Asking for it here is a clear yes: drop an old "off" from Task Manager.
            delete(&self.approved)
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use windows::Win32::System::Registry::{RegDeleteTreeW, REG_BINARY};

        struct Sandbox(Keys, String);

        impl Sandbox {
            fn new() -> Self {
                let root = format!(r"Software\MimikTest_{}", std::process::id());
                let keys = Keys {
                    run: format!(r"{root}\Run"),
                    approved: format!(r"{root}\Approved"),
                };
                Self(keys, root)
            }

            fn task_manager(&self, first_byte: u8) {
                let mut data = [0u8; 12];
                data[0] = first_byte;
                let r = unsafe {
                    RegSetKeyValueW(
                        HKEY_CURRENT_USER,
                        &HSTRING::from(self.0.approved.as_str()),
                        &HSTRING::from(NAME),
                        REG_BINARY.0,
                        Some(data.as_ptr().cast()),
                        12,
                    )
                };
                assert!(r.is_ok());
            }

            fn command(&self) -> String {
                let mut buf = [0u16; 260];
                let mut len = 520;
                let r = unsafe {
                    RegGetValueW(
                        HKEY_CURRENT_USER,
                        &HSTRING::from(self.0.run.as_str()),
                        &HSTRING::from(NAME),
                        RRF_RT_REG_SZ,
                        None,
                        Some(buf.as_mut_ptr().cast()),
                        Some(&mut len),
                    )
                };
                assert!(r.is_ok());
                String::from_utf16_lossy(&buf[..len as usize / 2 - 1])
            }
        }

        impl Drop for Sandbox {
            fn drop(&mut self) {
                let _ =
                    unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, &HSTRING::from(self.1.as_str())) };
            }
        }

        #[test]
        fn turns_on_and_off() {
            let s = Sandbox::new();
            assert!(!s.0.enabled());
            s.0.set(false, "x").unwrap(); // already off is fine
            s.0.set(true, r"C:\Program Files\Mimik\mimik.exe").unwrap();
            assert!(s.0.enabled());
            assert_eq!(
                s.command(),
                r#""C:\Program Files\Mimik\mimik.exe" --autostart"#
            );

            // Switched off, then on again, in Task Manager.
            s.task_manager(3);
            assert!(!s.0.enabled());
            s.task_manager(2);
            assert!(s.0.enabled());

            // Turning it on in Mimik wins over an old "off".
            s.task_manager(3);
            s.0.set(true, "mimik.exe").unwrap();
            assert!(s.0.enabled());
            s.0.set(false, "mimik.exe").unwrap();
            assert!(!s.0.enabled());
        }
    }
}

#[tauri::command]
pub fn autostart_enabled() -> bool {
    #[cfg(windows)]
    return imp::Keys::default().enabled();
    #[cfg(not(windows))]
    false
}

#[tauri::command]
pub fn autostart_set(enabled: bool) -> Result<(), String> {
    #[cfg(windows)]
    {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        imp::Keys::default().set(enabled, &exe.to_string_lossy())
    }
    #[cfg(not(windows))]
    {
        let _ = enabled;
        Err("only available on Windows".into())
    }
}

#[tauri::command]
pub fn started_by_windows() -> bool {
    launched_at_sign_in()
}
