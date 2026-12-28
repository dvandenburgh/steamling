// steamling-storage: the I/O scheduler, readahead and DMA flushing for the handheld's own storage
// (UFS and the microSD card; USB drives are left alone). The defaults live in
// /usr/share/steamling/storage.conf, your choices in /etc/steamling/storage.conf, and
// 60-steamling-storage.rules applies them to each disk as it appears. udev lets the disk's
// partitions come only after that, so it can't take long.
use crate::board::plain_value;
use crate::sys::{atomic_write, list, read, read_or};
use std::collections::HashMap;
use std::ffi::CString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

const HELP: &str = "\
steamling-storage                     what each disk uses now, and what's set
sudo steamling-storage scheduler X    mq-deadline, adios, kyber, bfq or none
sudo steamling-storage readahead N    in KB, e.g. 128 (the kernel's own) or 256
sudo steamling-storage dma X          lazy, or strict (from the next boot)
sudo steamling-storage reset          back to Steamling's defaults
steamling-storage apply <disk>        what the udev rule runs";

struct Storage {
    /// /sys/block
    blocks: PathBuf,
    defaults: PathBuf,
    local: PathBuf,
}

/// To the journal: udev keeps what its programs print to itself.
fn warn(text: &str) {
    if let Ok(text) = CString::new(text) {
        // SAFETY: both strings are NUL-terminated and outlive the calls; the format takes one %s.
        unsafe {
            libc::openlog(c"steamling-storage".as_ptr(), 0, libc::LOG_USER);
            libc::syslog(libc::LOG_WARNING, c"%s".as_ptr(), text.as_ptr());
        }
    }
}

fn set(file: &Path, value: &str) {
    if let Err(e) = fs::write(file, format!("{value}\n")) {
        warn(&format!("{} not set to {value}: {e}", file.display()));
    }
}

impl Storage {
    /// What's set, the user's choices over the defaults.
    fn settings(&self) -> HashMap<String, String> {
        let files = [&self.defaults, &self.local].map(|f| fs::read_to_string(f).unwrap_or_default());
        let lines = files.iter().flat_map(|f| f.lines()).filter_map(|l| l.trim().split_once('='));
        lines.filter_map(|(k, v)| Some((k.to_string(), plain_value(v)?))).collect()
    }

    /// The handheld's own: UFS shows up as sd*, the microSD card as mmcblk*, and so may a USB drive.
    fn disks(&self) -> Vec<String> {
        let ours = |name: &String| {
            let card = name.strip_prefix("mmcblk").is_some_and(|n| n.len() == 1 && n.as_bytes()[0].is_ascii_digit());
            let dir = self.blocks.join(name);
            let usb = fs::canonicalize(&dir).is_ok_and(|d| {
                d.iter().filter_map(|c| c.to_str()?.strip_prefix("usb")?.parse::<u32>().ok()).count() > 0
            });
            (card || name.starts_with("sd")) && dir.join("queue/scheduler").exists() && !usb
        };
        list(&self.blocks).into_iter().filter(ours).collect()
    }

    /// How the disk's controller flushes the IOMMU, as the kernel's own file: "DMA" (strict) or
    /// "DMA-FQ" (lazy). The controller is a parent of the disk, so this walks up to it.
    fn dma_file(&self, disk: &str) -> Option<PathBuf> {
        let device = fs::canonicalize(self.blocks.join(disk).join("device")).ok()?;
        device.ancestors().map(|d| d.join("iommu_group/type")).find(|f| f.exists())
    }

    fn apply(&self, disk: &str) {
        let queue = self.blocks.join(disk).join("queue");
        if disk.is_empty() || disk.contains('/') || !queue.is_dir() {
            return;
        }
        let settings = self.settings();
        let setting = |key: &str| settings.get(key).map(String::as_str).filter(|v| !v.is_empty());
        // Only a scheduler this kernel has: the list in the file is what it can take. The one that's
        // in use is in brackets there, and needs nothing.
        if let Some(name) = setting("SCHEDULER") {
            let has = read_or(queue.join("scheduler"), "");
            if has.split_whitespace().any(|s| s == name) {
                set(&queue.join("scheduler"), name);
            }
        }
        if let Some(kb) = setting("READAHEAD_KB") {
            set(&queue.join("read_ahead_kb"), kb);
        }
        // only mq-deadline has it
        let batch = queue.join("iosched/fifo_batch");
        if let Some(writes) = setting("CARD_WRITE_BATCH").filter(|_| disk.starts_with("mmcblk") && batch.exists()) {
            set(&batch, writes);
        }
        // The kernel lets a controller in use go from strict to lazy, not back. The UFS's disks share
        // one controller, so all but the first find it done.
        if setting("DMA_FLUSH") == Some("lazy") {
            if let Some(dma) = self.dma_file(disk).filter(|f| read_or(f, "") == "DMA") {
                set(&dma, "DMA-FQ");
            }
        }
    }

    fn choose(&self, key: &str, value: &str) -> io::Result<()> {
        let old = match fs::read_to_string(&self.local) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
            old => old.unwrap_or_default(),
        };
        let kept = old.lines().filter(|l| !l.starts_with(&format!("{key}=")));
        let text: String = kept.map(|l| format!("{l}\n")).collect();
        atomic_write(&self.local, &format!("{text}{key}={value}\n"))
    }

    fn status(&self) -> String {
        let settings = self.settings();
        let set = |key: &str| settings.get(key).filter(|v| !v.is_empty()).map_or("kernel default", String::as_str);
        let (scheduler, ahead, dma) = (set("SCHEDULER"), set("READAHEAD_KB"), set("DMA_FLUSH"));
        let mut out = format!("set: scheduler {scheduler}, readahead {ahead} KB, DMA flushing {dma}");
        if self.local.exists() {
            out += &format!(" (your choices in {})", self.local.display());
        }
        for disk in self.disks() {
            let queue = |file: &str| read_or(self.blocks.join(&disk).join("queue").join(file), "");
            let dma = match self.dma_file(&disk).and_then(|f| read(f).ok()).as_deref() {
                Some("DMA") => "strict",
                Some("DMA-FQ") => "lazy",
                _ => "-",
            };
            let (scheduler, ahead) = (queue("scheduler"), queue("read_ahead_kb"));
            out += &format!("\n{disk:<10} scheduler {scheduler:<40} readahead {ahead} KB  DMA flushing {dma}");
        }
        out
    }

    fn run(&self, args: &[&str], root: bool) -> i32 {
        let usage = |text: &str| {
            eprintln!("{text}");
            2
        };
        let choice = match args {
            [] | ["status"] => None,
            ["apply", disk] => {
                self.apply(disk);
                return 0;
            }
            ["reset"] => Some(None),
            ["scheduler", x @ ("mq-deadline" | "adios" | "kyber" | "bfq" | "none")] => Some(Some(("SCHEDULER", *x))),
            ["scheduler", ..] => return usage("usage: steamling-storage scheduler mq-deadline|adios|kyber|bfq|none"),
            ["readahead", kb] if !kb.is_empty() && kb.bytes().all(|b| b.is_ascii_digit()) => {
                Some(Some(("READAHEAD_KB", *kb)))
            }
            ["readahead", ..] => return usage("usage: steamling-storage readahead <KB>"),
            ["dma", x @ ("lazy" | "strict")] => Some(Some(("DMA_FLUSH", *x))),
            ["dma", ..] => return usage("usage: steamling-storage dma lazy|strict"),
            _ => return usage(HELP),
        };
        if let Some(choice) = choice {
            if !root {
                eprintln!("steamling-storage: run it with sudo");
                return 1;
            }
            let done = match choice {
                Some((key, value)) => self.choose(key, value),
                None => fs::remove_file(&self.local).or_else(|e| match e.kind() {
                    io::ErrorKind::NotFound => Ok(()),
                    _ => Err(e),
                }),
            };
            if let Err(e) = done {
                eprintln!("steamling-storage: {}: {e}", self.local.display());
                return 1;
            }
            self.disks().iter().for_each(|d| self.apply(d));
        }
        println!("{}", self.status());
        if choice == Some(Some(("DMA_FLUSH", "strict"))) {
            println!("strict takes effect at the next boot");
        }
        0
    }
}

pub fn run(args: &[&str]) -> i32 {
    let storage = Storage {
        blocks: "/sys/block".into(),
        defaults: "/usr/share/steamling/storage.conf".into(),
        local: "/etc/steamling/storage.conf".into(),
    };
    // SAFETY: geteuid can't fail.
    storage.run(args, unsafe { libc::geteuid() } == 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    const SHIPPED: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../steamling-bsp-common/steamling-storage.conf");

    /// A handheld with its UFS, a card in, and a drive on its USB port.
    fn handheld(name: &str) -> (PathBuf, Storage) {
        let dir = std::env::temp_dir().join(format!("steamling-storage-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let blocks = dir.join("block");
        fs::create_dir_all(&blocks).unwrap();
        for (disk, on) in
            [("sda", "soc/1d84000.ufshc"), ("mmcblk0", "soc/8804000.mmc"), ("sdb", "soc/a600000.usb/usb1/1-1")]
        {
            let (controller, device) = (dir.join(on), dir.join(on).join("host0/target"));
            let block = device.join("block").join(disk);
            fs::create_dir_all(block.join("queue/iosched")).unwrap();
            fs::create_dir_all(controller.join("iommu_group")).unwrap();
            fs::write(controller.join("iommu_group/type"), "DMA\n").unwrap();
            fs::write(block.join("queue/scheduler"), "none [mq-deadline] kyber adios bfq\n").unwrap();
            fs::write(block.join("queue/read_ahead_kb"), "128\n").unwrap();
            fs::write(block.join("queue/iosched/fifo_batch"), "16\n").unwrap();
            symlink(&device, block.join("device")).unwrap();
            symlink(&block, blocks.join(disk)).unwrap();
        }
        // the card's own boot partitions aren't disks to set up
        fs::create_dir_all(blocks.join("mmcblk0boot0/queue")).unwrap();
        fs::write(blocks.join("mmcblk0boot0/queue/scheduler"), "[none]\n").unwrap();
        let local = dir.join("etc/steamling/storage.conf");
        (dir, Storage { blocks, defaults: SHIPPED.into(), local })
    }

    impl Storage {
        fn of(&self, disk: &str, file: &str) -> String {
            read(self.blocks.join(disk).join("queue").join(file)).unwrap()
        }

        /// Shows the scheduler that was written as the kernel does.
        fn settle(&self, disk: &str) -> String {
            let file = self.blocks.join(disk).join("queue/scheduler");
            let now = read(&file).unwrap();
            if !now.contains('[') {
                let all = ["none", "mq-deadline", "kyber", "adios", "bfq"];
                let list = all.map(|s| if s == now { format!("[{s}]") } else { s.into() });
                fs::write(&file, list.join(" ") + "\n").unwrap();
            }
            now
        }

        fn dma(&self, disk: &str) -> String {
            read(self.dma_file(disk).unwrap()).unwrap()
        }
    }

    #[test]
    fn the_card_serves_a_read_after_every_write() {
        let (dir, storage) = handheld("card");
        assert_eq!(storage.run(&["apply", "mmcblk0"], true), 0);
        let of = |file| storage.of("mmcblk0", file);
        assert_eq!(
            (of("scheduler"), of("read_ahead_kb"), of("iosched/fifo_batch")),
            ("none [mq-deadline] kyber adios bfq".into(), "256".into(), "1".into())
        );
        assert_eq!((storage.dma("mmcblk0"), storage.dma("sda")), ("DMA-FQ".into(), "DMA".into()));
        // the handheld's own storage keeps the kernel's batch
        storage.apply("sda");
        assert_eq!(
            (storage.of("sda", "read_ahead_kb"), storage.of("sda", "iosched/fifo_batch")),
            ("256".into(), "16".into())
        );
        // another scheduler has no such thing, and a disk may be gone again
        fs::remove_dir_all(storage.blocks.join("mmcblk0/queue/iosched")).unwrap();
        storage.apply("mmcblk0");
        storage.apply("sdq");
        assert!(!storage.blocks.join("mmcblk0/queue/iosched").exists() && !storage.blocks.join("sdq").exists());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn your_choices_go_over_the_defaults() {
        let (dir, storage) = handheld("choices");
        fs::create_dir_all(storage.local.parent().unwrap()).unwrap();
        fs::write(&storage.local, "# mine\nREADAHEAD_KB=\"512\"  # big\nSCHEDULER=bfq\n").unwrap();
        storage.apply("sda");
        assert_eq!((storage.of("sda", "scheduler"), storage.of("sda", "read_ahead_kb")), ("bfq".into(), "512".into()));
        assert_eq!(storage.settle("sda"), "bfq");
        assert_eq!(storage.run(&["scheduler", "adios"], false), 1);
        assert_eq!(storage.run(&["scheduler", "adios"], true), 0);
        assert_eq!(
            fs::read_to_string(&storage.local).unwrap(),
            "# mine\nREADAHEAD_KB=\"512\"  # big\nSCHEDULER=adios\n"
        );
        assert_eq!(
            (storage.of("sda", "scheduler"), storage.of("mmcblk0", "scheduler")),
            ("adios".into(), "adios".into())
        );
        // the USB drive stays as the kernel has it
        assert_eq!((storage.of("sdb", "read_ahead_kb"), storage.dma("sdb")), ("128".into(), "DMA".into()));
        // one this kernel doesn't have
        fs::write(storage.blocks.join("sda/queue/scheduler"), "[none] mq-deadline\n").unwrap();
        storage.apply("sda");
        assert_eq!(storage.of("sda", "scheduler"), "[none] mq-deadline");
        assert_eq!(storage.run(&["reset"], true), 0);
        assert!(!storage.local.exists());
        assert_eq!((storage.run(&["reset"], true), storage.of("sda", "read_ahead_kb")), (0, "256".into()));
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn strict_waits_for_a_boot() {
        let (dir, storage) = handheld("dma");
        assert_eq!(storage.run(&["dma", "strict"], true), 0);
        assert_eq!(storage.dma("sda"), "DMA");
        assert_eq!(storage.run(&["dma", "lazy"], true), 0);
        assert_eq!(
            (storage.dma("sda"), storage.dma("mmcblk0"), storage.dma("sdb")),
            ("DMA-FQ".into(), "DMA-FQ".into(), "DMA".into())
        );
        for bad in [&["dma"][..], &["dma", "x"], &["readahead", "12k"], &["scheduler"], &["apply"], &["help"]] {
            assert_eq!(storage.run(bad, true), 2, "{bad:?}");
        }
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn says_what_is_what() {
        let (dir, storage) = handheld("status");
        storage.apply("sda");
        let said = storage.status();
        let mut lines = said.lines();
        assert_eq!(lines.next(), Some("set: scheduler mq-deadline, readahead 256 KB, DMA flushing lazy"));
        assert_eq!(
            lines.next().map(|l| l.split_whitespace().collect::<Vec<_>>().join(" ")).as_deref(),
            Some("mmcblk0 scheduler none [mq-deadline] kyber adios bfq readahead 128 KB DMA flushing strict")
        );
        assert_eq!(
            lines.next().map(|l| l.split_whitespace().collect::<Vec<_>>().join(" ")).as_deref(),
            Some("sda scheduler none [mq-deadline] kyber adios bfq readahead 256 KB DMA flushing lazy")
        );
        assert_eq!(lines.next(), None);
        fs::remove_dir_all(&dir).unwrap();
    }
}
