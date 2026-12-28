// The battery's charge limit, which Steam sets with its own Battery Charge Limit slider (served to
// steamos-manager over remotes.d, like the power profiles). The RP6's battery firmware never takes
// an end threshold: the request times out. So the limit is kept the way LineageOS keeps it on these
// handhelds: once the battery is up to it, its charge current goes to 0, which leaves the charger
// running the handheld while the battery rests, and once the charge has fallen a little below it,
// the current goes back up.
//
// Only a battery whose driver takes a charge current (constant_charge_current, and its _max to go
// back to) can have a limit. While one is set, perfd hears of each change of the battery on a
// charger (61-steamling-power.rules), and the limit file is what tells udev to pass those on. A
// battery only rests while a charger is in: a charger too small for a game leaves it draining all
// the same, and perfd has to hear of that too, or it would drain until it's empty.
use crate::sys;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub const LIMIT_FILE: &str = "/var/lib/steamling/charge-limit";
const POWER_SUPPLY: &str = "/sys/class/power_supply";
/// The lowest limit Steam's slider offers.
pub const LOWEST: i32 = 50;
/// How far the charge falls below the limit before the battery charges again, so that a game on a
/// charger too small for it doesn't stop and start the charging at every percent.
const MARGIN: i32 = 5;

/// Whether the battery should rest: at or past the limit it does, well below it it charges, and in
/// between it stays as it is. Without a charger there's nothing to rest from.
pub fn rest(limit: Option<i32>, plugged: bool, capacity: i32, resting: bool) -> bool {
    match limit {
        None => false,
        Some(_) if !plugged => false,
        Some(l) if capacity >= l => true,
        Some(l) if capacity <= l - MARGIN => false,
        Some(_) => resting,
    }
}

/// Whether anything that could charge the battery is connected, however weak.
fn plugged_in(supplies: &Path) -> bool {
    sys::list(supplies)
        .iter()
        .map(|n| supplies.join(n))
        .any(|s| sys::read_or(s.join("type"), "Battery") != "Battery" && sys::read_or(s.join("online"), "0") == "1")
}

/// What Steam asks for, as the limit kept: -1 (or 0, or 100) is none.
pub fn limit_of(asked: i32) -> Option<i32> {
    (1..100).contains(&asked).then(|| asked.max(LOWEST))
}

pub struct Charge {
    supplies: PathBuf,
    file: PathBuf,
    limit: Option<i32>,
}

impl Charge {
    pub fn probe() -> Self {
        Self::at(Path::new(POWER_SUPPLY), Path::new(LIMIT_FILE))
    }

    fn at(supplies: &Path, file: &Path) -> Self {
        let limit = fs::read_to_string(file).ok().and_then(|l| l.trim().parse().ok()).and_then(limit_of);
        Charge { supplies: supplies.to_path_buf(), file: file.to_path_buf(), limit }
    }

    /// The battery's folder in /sys, if its charge current can be set. Looked for each time, since early
    /// in a boot it isn't there yet, or its driver still has no answers (`answers`).
    fn battery(&self) -> Option<PathBuf> {
        sys::battery(&self.supplies)
            .filter(|b| b.join("constant_charge_current").exists() && max_of(b).is_some_and(|m| m > 0))
    }

    /// Whether the power supplies can be read. The battery is looked after by firmware that comes up a
    /// few seconds into the boot. Until then its driver has nothing to say about it or a charger, and
    /// nothing tells when that changes.
    pub fn answers(&self) -> bool {
        sys::battery(&self.supplies).is_some_and(|b| sys::read(b.join("capacity")).is_ok())
    }

    pub fn available(&self) -> bool {
        self.battery().is_some()
    }

    pub fn limit(&self) -> Option<i32> {
        self.limit
    }

    /// Keeps a new limit, or none, and acts on it at once. One that doesn't take isn't kept.
    pub fn set_limit(&mut self, limit: Option<i32>) -> io::Result<()> {
        if !self.available() {
            return Err(io::Error::new(io::ErrorKind::Unsupported, "this battery's charge current can't be set"));
        }
        let old = self.limit;
        self.keep(limit)?;
        self.update().inspect_err(|_| {
            let _ = self.keep(old);
        })
    }

    fn keep(&mut self, limit: Option<i32>) -> io::Result<()> {
        match limit {
            Some(l) => sys::atomic_write(&self.file, &format!("{l}\n"))?,
            None => {
                // the battery charges again before the limit is forgotten
                self.release()?;
                match fs::remove_file(&self.file) {
                    Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
                    _ => {}
                }
            }
        }
        self.limit = limit;
        Ok(())
    }

    /// Stops or starts the charging as the battery's charge now calls for. Nothing is written when
    /// nothing changes, and without a limit only a rest this left behind is undone, never one of
    /// somebody else's.
    pub fn update(&mut self) -> io::Result<()> {
        let Some(battery) = self.battery() else { return Ok(()) };
        let current = battery.join("constant_charge_current");
        let resting = sys::read(&current)?.parse::<i64>().map_err(io::Error::other)? == 0;
        let capacity = sys::read(battery.join("capacity"))?.parse::<i32>().map_err(io::Error::other)?;
        let want = rest(self.limit, plugged_in(&self.supplies), capacity, resting);
        if want && !resting {
            fs::write(&current, "0")?;
        } else if !want && resting && self.limit.is_some() {
            fs::write(
                &current,
                max_of(&battery).ok_or_else(|| io::Error::other("no charge current to go back to"))?.to_string(),
            )?;
        }
        Ok(())
    }

    /// When perfd stops, whatever the reason: the battery charges again, so a limit never outlives
    /// the daemon that keeps it. Only a rest of the limit's is undone.
    pub fn release(&self) -> io::Result<()> {
        let Some(battery) = self.battery() else { return Ok(()) };
        if self.limit.is_none() || sys::read(battery.join("constant_charge_current"))? != "0" {
            return Ok(());
        }
        let max = max_of(&battery).ok_or_else(|| io::Error::other("no charge current to go back to"))?;
        fs::write(battery.join("constant_charge_current"), max.to_string())
    }

    pub fn status(&self) -> serde_json::Value {
        let Some(battery) = self.battery() else { return serde_json::Value::Null };
        let read = |a: &str| sys::read(battery.join(a)).ok();
        serde_json::json!({
            "limit": self.limit,
            "capacity": read("capacity").and_then(|c| c.parse::<i32>().ok()),
            "charge_current_ua": read("constant_charge_current").and_then(|c| c.parse::<i64>().ok()),
            "status": read("status"),
        })
    }
}

fn max_of(battery: &Path) -> Option<i64> {
    sys::read(battery.join("constant_charge_current_max")).ok()?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_rests_at_the_limit_and_charges_well_below_it() {
        assert!(!rest(None, true, 100, true));
        assert!(rest(Some(80), true, 80, false));
        assert!(rest(Some(80), true, 95, false));
        // between the two it stays as it was, either way
        assert!(rest(Some(80), true, 77, true));
        assert!(!rest(Some(80), true, 77, false));
        assert!(!rest(Some(80), true, 75, true));
        // off the charger it's ready for the next one
        assert!(!rest(Some(80), false, 90, true));
    }

    #[test]
    fn what_steam_asks_for() {
        assert_eq!([-1, 0, 100, 120].map(limit_of), [None; 4]);
        assert_eq!([80, 99, 20].map(limit_of), [Some(80), Some(99), Some(LOWEST)]);
    }

    #[test]
    fn a_battery_with_a_limit() {
        let root = std::env::temp_dir().join(format!("steamlingd-charge-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let (bat, file) = (root.join("psy/qcom-battmgr-bat"), root.join("state/charge-limit"));
        fs::create_dir_all(&bat).unwrap();
        fs::create_dir_all(root.join("psy/qcom-battmgr-usb")).unwrap();
        let put = |a: &str, v: &str| fs::write(bat.join(a), format!("{v}\n")).unwrap();
        let current = || fs::read_to_string(bat.join("constant_charge_current")).unwrap().trim().to_string();
        put("type", "Battery");
        put("capacity", "79");
        put("constant_charge_current", "3000000");
        put("constant_charge_current_max", "3000000");
        fs::write(root.join("psy/qcom-battmgr-usb/type"), "USB\n").unwrap();
        let plug = |on: &str| fs::write(root.join("psy/qcom-battmgr-usb/online"), format!("{on}\n")).unwrap();
        plug("1");

        let mut charge = Charge::at(&root.join("psy"), &file);
        assert!(charge.available() && charge.limit().is_none());
        charge.set_limit(Some(80)).unwrap();
        assert_eq!((current(), fs::read_to_string(&file).unwrap()), ("3000000".into(), "80\n".into()));
        put("capacity", "80");
        charge.update().unwrap();
        assert_eq!(current(), "0");
        // a new perfd finds the limit, and the rest, where they were
        let mut charge = Charge::at(&root.join("psy"), &file);
        assert_eq!(charge.limit(), Some(80));
        put("capacity", "76");
        charge.update().unwrap();
        assert_eq!(current(), "0");
        put("capacity", "75");
        charge.update().unwrap();
        assert_eq!(current(), "3000000");
        // unplugged at the limit, it's ready to charge at the next plug
        put("capacity", "80");
        charge.update().unwrap();
        assert_eq!(current(), "0");
        plug("0");
        charge.update().unwrap();
        assert_eq!(current(), "3000000");
        plug("1");
        // stopping leaves the battery charging, and so does turning the limit off
        put("capacity", "81");
        charge.update().unwrap();
        charge.release().unwrap();
        assert_eq!(current(), "3000000");
        charge.update().unwrap();
        assert_eq!(current(), "0");
        charge.set_limit(None).unwrap();
        assert_eq!(current(), "3000000");
        assert!(!file.exists());
        // without a limit, a rest that somebody else asked for stays
        put("constant_charge_current", "0");
        charge.update().unwrap();
        charge.release().unwrap();
        assert_eq!(current(), "0");
        // a battery that can't be held to a limit isn't offered one
        fs::remove_file(bat.join("constant_charge_current_max")).unwrap();
        let mut charge = Charge::at(&root.join("psy"), &file);
        assert!(!charge.available() && charge.set_limit(Some(80)).is_err());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_battery_that_comes_late_still_has_its_limit() {
        let root = std::env::temp_dir().join(format!("steamlingd-charge-late-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let (supplies, bat, file) = (root.join("psy"), root.join("psy/qcom-battmgr-bat"), root.join("charge-limit"));
        fs::create_dir_all(&supplies).unwrap();
        fs::write(&file, "80\n").unwrap();
        let mut charge = Charge::at(&supplies, &file);
        charge.update().unwrap();
        assert!(!charge.available() && !charge.answers());
        // its driver is there, and has no answers yet
        fs::create_dir_all(bat.join("capacity")).unwrap();
        fs::create_dir_all(bat.join("constant_charge_current_max")).unwrap();
        fs::write(bat.join("type"), "Battery\n").unwrap();
        fs::write(bat.join("constant_charge_current"), "3000000\n").unwrap();
        fs::create_dir_all(supplies.join("usb")).unwrap();
        fs::write(supplies.join("usb/type"), "USB\n").unwrap();
        fs::write(supplies.join("usb/online"), "1\n").unwrap();
        charge.update().unwrap();
        assert!(!charge.available() && !charge.answers());
        for (attr, value) in [("capacity", "90"), ("constant_charge_current_max", "3000000")] {
            fs::remove_dir(bat.join(attr)).unwrap();
            fs::write(bat.join(attr), format!("{value}\n")).unwrap();
        }
        assert!(charge.available() && charge.answers());
        charge.update().unwrap();
        assert_eq!(fs::read_to_string(bat.join("constant_charge_current")).unwrap(), "0");
        assert_eq!(charge.limit(), Some(80));
        // a limit that can't be acted on isn't kept
        fs::remove_file(bat.join("capacity")).unwrap();
        assert!(charge.set_limit(Some(60)).is_err());
        assert_eq!((charge.limit(), fs::read_to_string(&file).unwrap()), (Some(80), "80\n".into()));
        fs::remove_dir_all(root).unwrap();
    }
}
