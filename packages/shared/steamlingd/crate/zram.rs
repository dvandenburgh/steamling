//! The quarter-hour timer moves pages still idle since its last pass from lz4 to zstd.
use crate::board::{self, Board};
use crate::sys;
use std::fs;
use std::path::Path;

pub fn run() -> sys::Result<()> {
    pass(Path::new("/sys/block/zram0"), || board::pin(&Board::read().small_cores()))
}

fn pass(z: &Path, pin: impl FnOnce()) -> sys::Result<()> {
    // Both sysfs writes walk the slot table, even on an empty device. The second
    // mm_stat field is compressed bytes. Same-filled pages don't need a compressor.
    let stats = sys::read_or(z.join("mm_stat"), "");
    if stats.split_whitespace().nth(1) == Some("0") {
        return Ok(());
    }
    if !sys::read_or(z.join("recomp_algorithm"), "").split_whitespace().any(|s| s == "[zstd]") {
        return Ok(());
    }
    pin();
    // Name the algorithm explicitly in case another one has the first priority.
    // If the pass fails, keep the old marks and let systemd report the error.
    fs::write(z.join("recompress"), "type=idle algo=zstd\n")?;
    fs::write(z.join("idle"), "all\n")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skip_empty_swap_and_only_mark_after_a_successful_pass() {
        let dir = std::env::temp_dir().join(format!("steamling-zram-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let algo = dir.join("recomp_algorithm");
        let stats = dir.join("mm_stat");
        let work = dir.join("recompress");
        let idle = dir.join("idle");
        fs::write(&algo, "#1: lz4 [zstd]\n").unwrap();
        fs::write(&stats, "4096 0 0 0").unwrap();
        pass(&dir, || panic!("empty")).unwrap();
        fs::write(&stats, "4096 1024 4096 0").unwrap();
        fs::write(&algo, "#1: [lz4] zstd\n").unwrap();
        pass(&dir, || panic!("zstd unavailable")).unwrap();
        assert!(!work.exists() && !idle.exists());
        fs::write(&algo, "#1: [lz4] zstd\n#2: lz4 [zstd]\n").unwrap();
        fs::create_dir(&work).unwrap();
        assert!(pass(&dir, || {}).is_err());
        assert!(!idle.exists());
        fs::remove_dir(&work).unwrap();
        let mut pinned = false;
        pass(&dir, || pinned = true).unwrap();
        assert!(pinned);
        assert_eq!(sys::read(&work).unwrap(), "type=idle algo=zstd");
        assert_eq!(sys::read(&idle).unwrap(), "all");
        fs::remove_dir_all(dir).unwrap();
    }
}
