// rt-ladder - realtime goes to the kernel threads that move frames and audio, not to the
// compositor: GPU submit and display commit RR 99, audio/video irq threads RR 80 (rtkit's
// PipeWire ceiling). Matched by name: irq numbers change across boots. The soundwire irqs only
// appear once the ADSP has booted, and a new irq thread sets itself FIFO 50 on its first run,
// overwriting an earlier setting: so every pass re-applies, for the whole window, with no early
// exit. irq work goes to the small cores, the ones games are not pinned to.
use crate::board::Board;
use crate::sys::{self, Result};
use std::fs;
use std::time::Duration;

const PASSES: u32 = 90;
const KTHREADS: [&str; 4] = ["gpu-worker", "crtc_event:", "card0-crtc", "atomic-worker-"];
const IRQS: [&str; 3] = ["soundwire", "swr", "iris"];
const SCHED_RR: i64 = 2;
/// The pid every kernel thread has for its parent.
const KTHREADD: &str = "2";

/// comm, rt_priority and policy from /proc/<pid>/stat (fields 2, 40 and 41), of a kernel thread: any
/// program can go by a name like theirs, but only those are children of kthreadd.
fn parse_stat(text: &str) -> Option<(&str, i64, i64)> {
    let (open, close) = (text.find('(')?, text.rfind(')')?);
    let fields: Vec<&str> = text.get(close + 1..)?.split_whitespace().collect();
    // fields[0] is field 3 (state), so the parent is fields[1], field 40 fields[37] and field 41 fields[38]
    if fields.get(1) != Some(&KTHREADD) {
        return None;
    }
    Some((text.get(open + 1..close)?, fields.get(37)?.parse().ok()?, fields.get(38)?.parse().ok()?))
}

/// The priority a thread gets, and its irq number when it is an irq thread.
fn wanted(comm: &str) -> Option<(i64, Option<u32>)> {
    if KTHREADS.iter().any(|k| comm.starts_with(k)) {
        return Some((99, None));
    }
    let (num, name) = comm.strip_prefix("irq/")?.split_once('-')?;
    let irq = num.parse().ok().filter(|_| num.bytes().all(|b| b.is_ascii_digit()))?;
    IRQS.iter().any(|i| name.starts_with(i)).then_some((80, Some(irq)))
}

fn pass(small: &str) {
    for pid in sys::list("/proc").into_iter().filter(|n| n.bytes().all(|b| b.is_ascii_digit())) {
        let Ok(text) = fs::read_to_string(format!("/proc/{pid}/stat")) else { continue };
        let Some((comm, prio, policy)) = parse_stat(&text) else { continue };
        let Some((want, irq)) = wanted(comm) else { continue };
        if policy == SCHED_RR && prio == want {
            continue;
        }
        let param = libc::sched_param { sched_priority: want as libc::c_int };
        // SAFETY: sched_setscheduler reads the param it is handed.
        unsafe { libc::sched_setscheduler(pid.parse().unwrap_or(0), libc::SCHED_RR, &param) };
        if let (Some(irq), false) = (irq, small.is_empty()) {
            let _ = fs::write(format!("/proc/irq/{irq}/smp_affinity_list"), small);
        }
    }
}

pub fn run() -> Result<()> {
    // The board's small cores, the ones the game and emulator pins leave out.
    let small = Board::read().small_cores();
    let small = small.iter().map(usize::to_string).collect::<Vec<_>>().join(",");
    sys::catch_stop();
    for _ in 0..PASSES {
        if sys::stopping() {
            break;
        }
        pass(&small);
        sys::sleep_unless_stopped(Duration::from_secs(1));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stat_fields() {
        let line = "1234 (irq/215-soundwire) S 2 0 0 0 -1 2129984 0 0 0 0 0 0 0 0 -51 0 1 0 50 0 0 \
                    18446744073709551615 0 0 0 0 0 0 0 2147483647 0 0 0 0 0 4 50 1 0 0 0 0 0 0 0 0 0 0 0\n";
        assert_eq!(parse_stat(line), Some(("irq/215-soundwire", 50, 1)));
        assert_eq!(parse_stat("1 (odd) name) S"), None);
        // a program that calls itself that
        assert_eq!(parse_stat(&line.replace(" S 2 ", " S 1200 ")), None);
    }

    #[test]
    fn which_threads() {
        assert_eq!(wanted("gpu-worker"), Some((99, None)));
        assert_eq!(wanted("crtc_event:111"), Some((99, None)));
        assert_eq!(wanted("atomic-worker-0"), Some((99, None)));
        assert_eq!(wanted("irq/215-soundwire"), Some((80, Some(215))));
        assert_eq!(wanted("irq/30-swr_ctrl"), Some((80, Some(30))));
        assert_eq!(wanted("irq/200-iris"), Some((80, Some(200))));
        assert_eq!(wanted("irq/7-msm_dpu"), None);
        assert_eq!(wanted("irq/x-iris"), None);
        assert_eq!(wanted("kworker/0:1"), None);
    }
}
