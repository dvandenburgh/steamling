// power-log - every 10 s, one line of what the handheld is drawing and how hot it runs, into
// /var/log/steamling/power/<date>.tsv: battery current and voltage, the hottest CPU and GPU
// thermal zones, every CPU cluster's clock, the GPU clock, and the process that used the most CPU
// since the last line. Each boot starts with a header naming the kernel and the clusters' top
// clocks. steamling-power-report turns it into per-session figures. /var/log is its own
// subvolume, so the log survives a rollback. Thirty days are kept. The format is the one the
// Python version wrote, column for column.
use crate::sys::{self, read_int, read_or, Result};
use std::collections::HashMap;
use std::fs::{self, File, OpenOptions};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

const INTERVAL: Duration = Duration::from_secs(10);
const KEEP_DAYS: u64 = 30;
const LOG_DIR: &str = "/var/log/steamling/power";
const FLUSH_EVERY: u32 = 6; // lines: one write a minute, not one every sample

fn zones() -> (Vec<PathBuf>, Vec<PathBuf>) {
    let (mut cpu, mut gpu) = (Vec::new(), Vec::new());
    for z in sys::list_paths("/sys/devices/virtual/thermal", |n| n.starts_with("thermal_zone")) {
        let t = read_or(z.join("type"), "");
        if t.starts_with("cpu") {
            cpu.push(z.join("temp"));
        } else if t.starts_with("gpu") {
            gpu.push(z.join("temp"));
        }
    }
    (cpu, gpu)
}

fn policies() -> Vec<PathBuf> {
    let mut ps: Vec<(u32, PathBuf)> = sys::list("/sys/devices/system/cpu/cpufreq")
        .into_iter()
        .filter_map(|n| {
            let num = n.strip_prefix("policy")?.parse().ok()?;
            Some((num, Path::new("/sys/devices/system/cpu/cpufreq").join(n)))
        })
        .collect();
    ps.sort_by_key(|(n, _)| *n);
    ps.into_iter().map(|(_, p)| p).collect()
}

/// pid -> (comm, utime + stime in ticks)
fn cpu_times(buf: &mut String) -> HashMap<i32, (String, u64)> {
    use std::io::Read;
    let mut out = HashMap::new();
    let Ok(rd) = fs::read_dir("/proc") else { return out };
    for e in rd.flatten() {
        let name = e.file_name();
        let Some(pid) = name.to_str().and_then(|s| s.parse::<i32>().ok()) else { continue };
        buf.clear();
        let ok = File::open(e.path().join("stat")).and_then(|mut f| f.read_to_string(buf)).is_ok();
        if !ok {
            continue;
        }
        if let Some((name, ticks)) = process_time(buf) {
            out.insert(pid, (name.to_string(), ticks));
        }
    }
    out
}

/// Stop after utime and stime. The command name can itself contain spaces and parentheses.
fn process_time(stat: &str) -> Option<(&str, u64)> {
    let (_, rest) = stat.split_once('(')?;
    let (name, times) = rest.rsplit_once(')')?;
    let mut fields = times.split_ascii_whitespace();
    let user = fields.nth(11)?.parse::<u64>().ok()?;
    let system = fields.next()?.parse::<u64>().ok()?;
    Some((name, user.checked_add(system)?))
}

fn prune() {
    let cutoff = SystemTime::now() - Duration::from_secs(KEEP_DAYS * 86400);
    for p in sys::list_paths(LOG_DIR, |n| n.ends_with(".tsv")) {
        if fs::metadata(&p).and_then(|m| m.modified()).map(|t| t < cutoff).unwrap_or(false) {
            let _ = fs::remove_file(&p);
        }
    }
}

/// The busiest process since the last sample and its share of one CPU, in percent.
pub fn top(
    prev: &HashMap<i32, (String, u64)>,
    cur: &HashMap<i32, (String, u64)>,
    me: i32,
    hz: f64,
    elapsed: f64,
) -> (String, i64) {
    let (mut top, mut top_ticks, mut winner) = ("-", 0u64, i32::MAX);
    // Ties go to the lowest pid, so the pick doesn't depend on the map's order.
    for (pid, (comm, ticks)) in cur {
        if *pid == me {
            continue;
        }
        let Some((_, before)) = prev.get(pid) else { continue };
        let d = ticks.saturating_sub(*before);
        if d > top_ticks || (d != 0 && d == top_ticks && *pid < winner) {
            top = comm;
            top_ticks = d;
            winner = *pid;
        }
    }
    let pct = (100.0 * top_ticks as f64 / hz / elapsed.max(1.0)).round_ties_even() as i64;
    (top.to_string(), pct)
}

pub fn run() -> Result<()> {
    sys::catch_stop();
    fs::create_dir_all(LOG_DIR)?;
    prune();
    // its driver can come up after this does
    let find_battery = || sys::battery(Path::new("/sys/class/power_supply"));
    let mut bat = find_battery();
    let (cpu_zones, gpu_zones) = zones();
    let pols = policies();
    let gpu = sys::list_paths("/sys/class/devfreq", |n| n.contains("gpu")).into_iter().next();
    // SAFETY: sysconf takes no pointers.
    let hz = unsafe { libc::sysconf(libc::_SC_CLK_TCK) }.max(1) as f64;
    let me = std::process::id() as i32;
    let maxes: Vec<String> =
        pols.iter().map(|p| (read_int(p.join("cpuinfo_max_freq"), 0) / 1000).to_string()).collect();
    let header = format!(
        "# boot {} kernel {} cluster_max_mhz {}\n# time\tstatus\tmA\tmV\tcpu_c\tgpu_c\tcluster_mhz\tgpu_mhz\ttop\ttop_pct\n",
        read_or("/proc/sys/kernel/random/boot_id", ""), sys::kernel_release(), maxes.join(","));

    let mut day = String::new();
    let mut out: Option<BufWriter<File>> = None;
    let mut pending = 0;
    let mut buf = String::with_capacity(512);
    let (mut prev, mut prev_t) = (cpu_times(&mut buf), sys::monotonic());
    loop {
        sys::sleep_unless_stopped(INTERVAL);
        if sys::stopping() {
            // systemd stops it at shutdown: keep the lines still buffered
            if let Some(mut f) = out.take() {
                let _ = f.flush();
            }
            return Ok(());
        }
        let now = sys::unix_now();
        let today = sys::local_date(now as i64);
        if today != day {
            if let Some(mut f) = out.take() {
                let _ = f.flush();
            }
            prune();
            day = today;
            // every file this boot opens starts with the boot's header: a new day, or the first
            // line after a reboot into a day that already has a file
            let mut f = BufWriter::new(
                OpenOptions::new().create(true).append(true).open(Path::new(LOG_DIR).join(format!("{day}.tsv")))?,
            );
            f.write_all(header.as_bytes())?;
            out = Some(f);
            pending = 0;
        }
        let (cur, cur_t) = (cpu_times(&mut buf), sys::monotonic());
        let (top_comm, top_pct) = top(&prev, &cur, me, hz, (cur_t - prev_t).as_secs_f64());
        prev = cur;
        prev_t = cur_t;
        bat = bat.or_else(find_battery);
        // div_euclid floors as Python's // did: the current is negative while discharging.
        let (status, ma, mv) = match &bat {
            Some(b) => (
                read_or(b.join("status"), "-"),
                read_int(b.join("current_now"), 0).div_euclid(1000),
                read_int(b.join("voltage_now"), 0).div_euclid(1000),
            ),
            None => ("-".to_string(), 0, 0),
        };
        let hottest = |zs: &[PathBuf]| zs.iter().map(|z| read_int(z, 0)).max().unwrap_or(0).div_euclid(1000);
        let clusters: Vec<String> =
            pols.iter().map(|p| read_int(p.join("scaling_cur_freq"), 0).div_euclid(1000).to_string()).collect();
        let gpu_mhz = gpu.as_ref().map(|g| read_int(g.join("cur_freq"), 0).div_euclid(1_000_000)).unwrap_or(0);
        let f = out.as_mut().expect("opened above");
        writeln!(
            f,
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            now as i64,
            status,
            ma,
            mv,
            hottest(&cpu_zones),
            hottest(&gpu_zones),
            clusters.join(","),
            gpu_mhz,
            top_comm,
            top_pct
        )?;
        pending += 1;
        if pending >= FLUSH_EVERY {
            f.flush()?;
            pending = 0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_only_the_two_cpu_times_and_breaks_ties_by_pid() {
        let line = "12 (game (main)) S 1 2 3 4 5 6 7 8 9 10 11 12 999";
        assert_eq!(process_time(line), Some(("game (main)", 23)));
        assert_eq!(process_time("12 (game) S 1"), None);
        let prev = [(9, ("a".into(), 1)), (2, ("b".into(), 3))].into();
        let cur = [(9, ("a".into(), 11)), (2, ("b".into(), 13))].into();
        assert_eq!(top(&prev, &cur, 1, 100.0, 1.0), ("b".into(), 10));
        assert_eq!(top(&cur, &cur, 1, 100.0, 1.0), ("-".into(), 0));
    }

    #[test]
    fn top_skips_itself_and_new_pids() {
        let prev: HashMap<i32, (String, u64)> =
            [(1, ("a".into(), 10)), (2, ("me".into(), 0)), (3, ("b".into(), 5))].into();
        let cur: HashMap<i32, (String, u64)> =
            [(1, ("a".into(), 30)), (2, ("me".into(), 500)), (3, ("b".into(), 6)), (4, ("new".into(), 900))].into();
        assert_eq!(top(&prev, &cur, 2, 100.0, 10.0), ("a".to_string(), 2));
        assert_eq!(top(&prev, &HashMap::new(), 2, 100.0, 10.0), ("-".to_string(), 0));
    }

    #[test]
    fn pct_rounds_half_to_even_like_python() {
        let prev: HashMap<i32, (String, u64)> = [(1, ("a".into(), 0))].into();
        let cur: HashMap<i32, (String, u64)> = [(1, ("a".into(), 25))].into();
        // 100 * 25 / 100 / 10 = 2.5 -> 2, as Python's round()
        assert_eq!(top(&prev, &cur, 9, 100.0, 10.0).1, 2);
    }
}
