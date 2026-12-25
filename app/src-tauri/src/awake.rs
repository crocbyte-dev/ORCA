//! "Stay awake for my phone": while phone access and this switch are on and the computer is plugged in, the system
//! does not go to sleep by itself. The screen may still switch off and lock, and closing the lid or choosing Sleep
//! does what your system says. The system drops the request by itself when Yeacrew closes, also after a crash.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};

const LOOK: Duration = Duration::from_secs(15); // how often to see whether the charger is in

#[derive(Default)]
pub struct Awake {
    wake: Mutex<Option<Sender<()>>>,
    pub holding: AtomicBool,
}

/// One thread for the whole run: Windows ties the request to the thread that made it.
pub fn start(app: &AppHandle) {
    let (tx, rx) = mpsc::channel();
    *app.state::<Awake>().wake.lock().unwrap() = Some(tx);
    let app = app.clone();
    std::thread::spawn(move || {
        let mut hold = None;
        loop {
            let c = crate::remote::load();
            let want = wanted(c.enabled, c.awake, plugged_in());
            if want && hold.is_none() {
                hold = system::hold();
            } else if !want {
                if let Some(h) = hold.take() {
                    system::release(h);
                }
            }
            if app.state::<Awake>().holding.swap(hold.is_some(), Ordering::Relaxed) != hold.is_some() {
                let _ = app.emit("remote-changed", ());
            }
            if rx.recv_timeout(LOOK) == Err(mpsc::RecvTimeoutError::Disconnected) {
                return;
            }
        }
    });
}

/// A setting changed: look now instead of in a few seconds.
pub fn look(app: &AppHandle) {
    if let Some(tx) = app.state::<Awake>().wake.lock().unwrap().as_ref() {
        let _ = tx.send(());
    }
}

fn wanted(phone: bool, awake: bool, plugged: bool) -> bool {
    phone && awake && plugged
}

/// `supplies` = (type, online) of every power supply. A computer without a battery is always plugged in.
#[cfg_attr(windows, allow(dead_code))]
fn plugged(supplies: &[(String, bool)]) -> bool {
    supplies.iter().any(|(t, on)| *on && t != "Battery") || !supplies.iter().any(|(t, _)| t == "Battery")
}

#[cfg(not(windows))]
pub fn plugged_in() -> bool {
    let read = |p: std::path::PathBuf| std::fs::read_to_string(p).unwrap_or_default().trim().to_owned();
    let list: Vec<_> = std::fs::read_dir("/sys/class/power_supply")
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| read(p.join("scope")) != "Device") // the battery of a mouse or headset
        .map(|p| (read(p.join("type")), read(p.join("online")) == "1"))
        .collect();
    plugged(&list)
}

#[cfg(windows)]
pub fn plugged_in() -> bool {
    use windows_sys::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    let mut s: SYSTEM_POWER_STATUS = unsafe { std::mem::zeroed() };
    unsafe { GetSystemPowerStatus(&mut s) != 0 && s.ACLineStatus == 1 }
}

#[cfg(target_os = "linux")]
mod system {
    use gtk::gio;
    use gtk::glib::{ToVariant, Variant};

    const WHY: &str = "Staying awake for your phone";
    const SUSPEND: u32 = 4;
    // GNOME, Cinnamon, MATE … and then KDE, Xfce
    const GNOME: [&str; 3] = ["org.gnome.SessionManager", "/org/gnome/SessionManager", "org.gnome.SessionManager"];
    const OTHER: [&str; 3] = ["org.freedesktop.PowerManagement", "/org/freedesktop/PowerManagement/Inhibit", "org.freedesktop.PowerManagement.Inhibit"];

    pub struct Hold(gio::DBusConnection, [&'static str; 3], &'static str, u32);

    fn call(bus: &gio::DBusConnection, to: [&str; 3], method: &str, args: &Variant) -> Option<Variant> {
        bus.call_sync(Some(to[0]), to[1], to[2], method, Some(args), None, gio::DBusCallFlags::NONE, 3000, gio::Cancellable::NONE).ok()
    }
    pub fn hold() -> Option<Hold> {
        let bus = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE).ok()?;
        let cookie = |v: Variant| v.child_value(0).get::<u32>();
        if let Some(c) = call(&bus, GNOME, "Inhibit", &("yeacrew", 0u32, WHY, SUSPEND).to_variant()).and_then(cookie) {
            return Some(Hold(bus, GNOME, "Uninhibit", c));
        }
        let c = call(&bus, OTHER, "Inhibit", &("Yeacrew", WHY).to_variant()).and_then(cookie)?;
        Some(Hold(bus, OTHER, "UnInhibit", c))
    }
    pub fn release(Hold(bus, to, method, cookie): Hold) {
        call(&bus, to, method, &(cookie,).to_variant());
    }
}

#[cfg(windows)]
mod system {
    use windows_sys::Win32::System::Power::{SetThreadExecutionState, ES_CONTINUOUS, ES_SYSTEM_REQUIRED};
    pub struct Hold;
    pub fn hold() -> Option<Hold> {
        (unsafe { SetThreadExecutionState(ES_CONTINUOUS | ES_SYSTEM_REQUIRED) } != 0).then_some(Hold)
    }
    pub fn release(_: Hold) {
        unsafe { SetThreadExecutionState(ES_CONTINUOUS) };
    }
}

#[cfg(not(any(windows, target_os = "linux")))]
mod system {
    pub struct Hold;
    pub fn hold() -> Option<Hold> {
        None
    }
    pub fn release(_: Hold) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_awake_when_asked_and_plugged_in() {
        assert!(wanted(true, true, true));
        assert!(!wanted(false, true, true) && !wanted(true, false, true) && !wanted(true, true, false));
    }
    #[test]
    fn knows_when_the_charger_is_in() {
        let s = |l: &[(&str, bool)]| plugged(&l.iter().map(|(t, o)| (t.to_string(), *o)).collect::<Vec<_>>());
        assert!(s(&[("Mains", true), ("Battery", false)]));
        assert!(!s(&[("Mains", false), ("Battery", false)]));
        assert!(s(&[("USB", true), ("Mains", false), ("Battery", false)])); // charging over USB-C
        assert!(s(&[])); // a desktop computer
    }
}
