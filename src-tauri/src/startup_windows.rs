use super::{Registration, ARGUMENT};
use crate::store::Result;
use std::{io, path::Path};
use winreg::{enums::*, types::ToRegValue, RegKey, RegValue};

const NAME: &str = "SuperClipboard";
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";

// Preserve both exact values, including an old portable executable path and a
// Task Manager override, if another part of Save preferences fails.
pub struct Snapshot {
    run: Option<RegValue>,
    approved: Option<RegValue>,
}

pub(crate) trait Values {
    fn read(&self, path: &str) -> io::Result<Option<RegValue>>;
    fn write(&self, path: &str, value: Option<&RegValue>) -> io::Result<()>;
}

#[derive(Default)]
pub(crate) struct UserRegistry;
impl Values for UserRegistry {
    fn read(&self, path: &str) -> io::Result<Option<RegValue>> {
        read(path)
    }
    fn write(&self, path: &str, value: Option<&RegValue>) -> io::Result<()> {
        write(path, value)
    }
}

pub(crate) struct WindowsRegistration<R = UserRegistry>(R);
impl Default for WindowsRegistration<UserRegistry> {
    fn default() -> Self {
        Self(UserRegistry)
    }
}
impl<R: Values> WindowsRegistration<R> {
    pub fn enabled(&self) -> Result<bool> {
        let state = self.snapshot()?;
        Ok(state.run.is_some() && state.approved.as_ref().map(approved).unwrap_or(true))
    }
}

fn approved(value: &RegValue) -> bool {
    // StartupApproved uses 2/6 for enabled and 3/7 for disabled entries.
    !matches!(value.bytes.first(), Some(3 | 7))
}

fn command(executable: &Path) -> Result<String> {
    let path = executable
        .to_str()
        .ok_or("The executable path is not valid Unicode.")?;
    if path.contains(['"', '\0']) {
        return Err("The executable path cannot be used for sign-in startup.".into());
    }
    let command = format!("\"{path}\" {ARGUMENT}");
    if command.encode_utf16().count() > 260 {
        return Err("The executable path is too long for Windows sign-in startup. Move the portable app to a shorter path and try again.".into());
    }
    Ok(command)
}

fn read(path: &str) -> io::Result<Option<RegValue>> {
    match RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(path, KEY_READ) {
        Ok(key) => match key.get_raw_value(NAME) {
            Ok(value) => Ok(Some(value)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error),
        },
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

fn write(path: &str, value: Option<&RegValue>) -> io::Result<()> {
    let root = RegKey::predef(HKEY_CURRENT_USER);
    if let Some(value) = value {
        root.create_subkey(path)?.0.set_raw_value(NAME, value)
    } else {
        match root
            .open_subkey_with_flags(path, KEY_SET_VALUE)
            .and_then(|key| key.delete_value(NAME))
        {
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
            result => result,
        }
    }
}

impl<R: Values> Registration for WindowsRegistration<R> {
    type Snapshot = Snapshot;
    fn snapshot(&self) -> Result<Snapshot> {
        Ok(Snapshot {
            run: self.0.read(RUN).map_err(|e| e.to_string())?,
            approved: self.0.read(APPROVED).map_err(|e| e.to_string())?,
        })
    }

    fn set_enabled(&self, enabled: bool) -> Result<()> {
        if enabled {
            let path = std::env::current_exe().map_err(|e| e.to_string())?;
            let value = command(&path)?.to_reg_value();
            self.0.write(RUN, Some(&value)).map_err(|e| e.to_string())?;
            let mut bytes = vec![0; 12];
            bytes[0] = 2;
            self.0
                .write(
                    APPROVED,
                    Some(&RegValue {
                        vtype: REG_BINARY,
                        bytes,
                    }),
                )
                .map_err(|e| e.to_string())
        } else {
            self.0.write(RUN, None).map_err(|e| e.to_string())?;
            self.0.write(APPROVED, None).map_err(|e| e.to_string())
        }
    }

    fn restore(&self, snapshot: &Snapshot) -> Result<()> {
        // Attempt both restorations even when the first one fails.
        let run = self.0.write(RUN, snapshot.run.as_ref());
        let approved = self.0.write(APPROVED, snapshot.approved.as_ref());
        match (run, approved) {
            (Ok(()), Ok(())) => Ok(()),
            (run, approved) => Err([run.err(), approved.err()]
                .into_iter()
                .flatten()
                .map(|e| e.to_string())
                .collect::<Vec<_>>()
                .join("; ")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        cell::{Cell, RefCell},
        collections::HashMap,
    };
    use winreg::types::FromRegValue;

    #[derive(Default)]
    struct Memory {
        entries: RefCell<HashMap<String, RegValue>>,
        fail_approval: Cell<bool>,
    }
    fn duplicate(value: &RegValue) -> RegValue {
        RegValue {
            bytes: value.bytes.clone(),
            vtype: value.vtype.clone(),
        }
    }
    impl Values for Memory {
        fn read(&self, path: &str) -> io::Result<Option<RegValue>> {
            Ok(self.entries.borrow().get(path).map(duplicate))
        }
        fn write(&self, path: &str, value: Option<&RegValue>) -> io::Result<()> {
            if path == APPROVED && self.fail_approval.replace(false) {
                return Err(io::Error::from(io::ErrorKind::PermissionDenied));
            }
            let mut entries = self.entries.borrow_mut();
            if let Some(value) = value {
                entries.insert(path.into(), duplicate(value));
            } else {
                entries.remove(path);
            }
            Ok(())
        }
    }

    fn old_copy() -> WindowsRegistration<Memory> {
        let registration = WindowsRegistration(Memory::default());
        registration
            .0
            .write(
                RUN,
                Some(&"\"C:\\Old Copy\\SuperClipboard-0.1.12.exe\" --autostart".to_reg_value()),
            )
            .unwrap();
        registration
            .0
            .write(
                APPROVED,
                Some(&RegValue {
                    vtype: REG_BINARY,
                    bytes: vec![3, 0, 0, 0, 23, 5, 8, 9, 0, 0, 0, 0],
                }),
            )
            .unwrap();
        registration
    }

    #[test]
    fn disabled_old_portable_entry_is_refreshed_and_removal_is_idempotent() {
        let registration = old_copy();
        assert!(!registration.enabled().unwrap());
        super::super::save(&registration, Some(true), || Ok(())).unwrap();
        assert!(registration.enabled().unwrap());
        let entry = registration.0.read(RUN).unwrap().unwrap();
        assert_eq!(
            String::from_reg_value(&entry).unwrap(),
            command(&std::env::current_exe().unwrap()).unwrap()
        );
        super::super::save(&registration, Some(false), || Ok(())).unwrap();
        assert!(!registration.enabled().unwrap());
        super::super::save(&registration, Some(false), || Ok(())).unwrap();
        assert!(registration.0.entries.borrow().is_empty());
    }

    #[test]
    fn failed_save_and_partial_write_restore_exact_old_path_and_task_manager_state() {
        for partial in [false, true] {
            let registration = old_copy();
            let before = registration.snapshot().unwrap();
            registration.0.fail_approval.set(partial);
            assert!(
                super::super::save(&registration, Some(true), || Err("database full".into()))
                    .is_err()
            );
            let after = registration.snapshot().unwrap();
            assert_eq!(before.run, after.run);
            assert_eq!(before.approved, after.approved);
        }
    }

    #[test]
    fn startup_command_quotes_spaces_and_preserves_unicode() {
        assert_eq!(
            command(Path::new(r"C:\My Apps\剪贴板\SuperClipboard-0.1.13.exe")).unwrap(),
            "\"C:\\My Apps\\剪贴板\\SuperClipboard-0.1.13.exe\" --autostart"
        );
        assert!(command(Path::new("bad\"path.exe")).is_err());
        assert!(command(Path::new(&format!("C:\\{}.exe", "a".repeat(250))))
            .unwrap_err()
            .contains("too long"));
    }

    #[test]
    fn task_manager_disabled_states_are_respected() {
        for state in [2, 3, 6, 7] {
            let value = RegValue {
                vtype: REG_BINARY,
                bytes: vec![state, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
            };
            assert_eq!(approved(&value), matches!(state, 2 | 6));
        }
    }
}
