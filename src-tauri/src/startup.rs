use crate::store::Result;

pub const ARGUMENT: &str = "--autostart";

pub fn from_login(args: impl IntoIterator<Item = impl AsRef<std::ffi::OsStr>>) -> bool {
    args.into_iter().any(|arg| arg.as_ref() == ARGUMENT)
}

pub trait Registration {
    type Snapshot;
    fn snapshot(&self) -> Result<Self::Snapshot>;
    fn set_enabled(&self, enabled: bool) -> Result<()>;
    fn restore(&self, snapshot: &Self::Snapshot) -> Result<()>;
}

#[cfg(windows)]
#[path = "startup_windows.rs"]
pub mod windows;

#[cfg(all(feature = "desktop", not(windows)))]
impl Registration for tauri_plugin_autostart::AutoLaunchManager {
    type Snapshot = bool;
    fn snapshot(&self) -> Result<bool> {
        self.is_enabled().map_err(|error| error.to_string())
    }

    fn set_enabled(&self, enabled: bool) -> Result<()> {
        if enabled {
            self.enable()
        } else {
            self.disable()
        }
        .map_err(|error| error.to_string())
    }

    fn restore(&self, enabled: &bool) -> Result<()> {
        if *enabled || self.is_enabled().map_err(|error| error.to_string())? {
            self.set_enabled(*enabled)?;
        }
        Ok(())
    }
}

// A startup change belongs to this Save, rather than to the history database.
// Restore it if applying the change or saving the remaining preferences fails.
pub fn save(
    registration: &impl Registration,
    requested: Option<bool>,
    preferences: impl FnOnce() -> Result<()>,
) -> Result<()> {
    let Some(requested) = requested else {
        return preferences();
    };
    let previous = registration
        .snapshot()
        .map_err(|error| format!("Could not read the sign-in startup setting: {error}"))?;
    let result = registration
        .set_enabled(requested)
        .map_err(|error| format!("Could not change the sign-in startup setting: {error}"))
        .and_then(|()| preferences());
    if let Err(error) = result {
        return match registration.restore(&previous) {
            Ok(()) => Err(error),
            Err(rollback) => Err(format!("{error} Restoring the previous startup setting also failed: {rollback}. Check your system's startup settings.")),
        };
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};

    struct Fake {
        enabled: Cell<bool>,
        unreadable: bool,
        fail: Option<bool>,
        writes: RefCell<Vec<bool>>,
    }
    impl Fake {
        fn new(enabled: bool) -> Self {
            Self {
                enabled: Cell::new(enabled),
                unreadable: false,
                fail: None,
                writes: RefCell::new(vec![]),
            }
        }
    }
    impl Registration for Fake {
        type Snapshot = bool;
        fn snapshot(&self) -> Result<bool> {
            if self.unreadable {
                Err("access denied".into())
            } else {
                Ok(self.enabled.get())
            }
        }
        fn set_enabled(&self, enabled: bool) -> Result<()> {
            self.writes.borrow_mut().push(enabled);
            self.enabled.set(enabled);
            if self.fail == Some(enabled) {
                Err("access denied".into())
            } else {
                Ok(())
            }
        }
        fn restore(&self, previous: &bool) -> Result<()> {
            self.set_enabled(*previous)
        }
    }

    #[test]
    fn only_the_exact_autostart_argument_hides_windows() {
        assert!(from_login(["SuperClipboard.exe", ARGUMENT]));
        assert!(!from_login(["SuperClipboard.exe", "--autostart=false"]));
        assert!(!from_login(["C:\\autostart\\SuperClipboard.exe"]));
    }

    #[test]
    fn enabling_and_disabling_are_applied_before_preferences() {
        let registration = Fake::new(false);
        save(&registration, Some(true), || {
            assert!(registration.enabled.get());
            Ok(())
        })
        .unwrap();
        save(&registration, Some(false), || {
            assert!(!registration.enabled.get());
            Ok(())
        })
        .unwrap();
        assert_eq!(*registration.writes.borrow(), [true, false]);
    }

    #[test]
    fn unrelated_saves_do_not_read_or_rewrite_system_startup() {
        let mut registration = Fake::new(false);
        registration.unreadable = true;
        save(&registration, None, || Ok(())).unwrap();
        assert!(registration.writes.borrow().is_empty());
        registration.unreadable = false;
        save(&registration, Some(false), || Ok(())).unwrap();
        assert_eq!(*registration.writes.borrow(), [false]);
    }

    #[test]
    fn failed_preferences_restore_previous_registration_in_both_directions() {
        for previous in [false, true] {
            let registration = Fake::new(previous);
            assert_eq!(
                save(&registration, Some(!previous), || Err(
                    "database full".into()
                )),
                Err("database full".into())
            );
            assert_eq!(registration.enabled.get(), previous);
            assert_eq!(*registration.writes.borrow(), [!previous, previous]);
        }
    }

    #[test]
    fn registration_failure_never_saves_preferences_and_attempts_rollback() {
        let mut registration = Fake::new(false);
        registration.fail = Some(true);
        let error = save(&registration, Some(true), || panic!("must not persist")).unwrap_err();
        assert!(error.contains("Could not change"));
        assert!(!registration.enabled.get());
        assert_eq!(*registration.writes.borrow(), [true, false]);
    }

    #[test]
    fn read_and_rollback_failures_are_reported() {
        let mut registration = Fake::new(false);
        registration.unreadable = true;
        assert!(
            save(&registration, Some(true), || panic!("must not persist"))
                .unwrap_err()
                .contains("Could not read")
        );
        assert!(registration.writes.borrow().is_empty());
        registration.unreadable = false;
        registration.fail = Some(false);
        let error = save(&registration, Some(true), || Err("database full".into())).unwrap_err();
        assert!(error.contains("database full"));
        assert!(error.contains("Restoring the previous startup setting also failed"));
    }
}
