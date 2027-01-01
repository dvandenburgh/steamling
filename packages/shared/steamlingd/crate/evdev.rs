// Reading keys from evdev nodes, shared by volumed and powerbuttond.
use std::fs;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};

pub const EV_KEY: u16 = 0x01;
const KEY_MAX: usize = 0x2ff;
pub const KEY_BYTES: usize = KEY_MAX / 8 + 1;
/// struct input_event on a 64-bit kernel: timeval (16), type u16, code u16, value i32.
pub const EVENT_SIZE: usize = 24;

// ioctl numbers: _IOC(_IOC_READ, 'E', nr, len)
pub const fn eviocg(nr: u32, len: usize) -> libc::c_ulong {
    ((2u32 << 30) | ((len as u32) << 16) | ((b'E' as u32) << 8) | nr) as libc::c_ulong
}

/// struct input_mask, with the bits' address as a number.
#[repr(C)]
struct Mask {
    kind: u32,
    len: u32,
    bits: u64,
}

const EVIOCSMASK: libc::c_ulong =
    ((1u32 << 30) | ((size_of::<Mask>() as u32) << 16) | ((b'E' as u32) << 8) | 0x93) as libc::c_ulong;

pub fn bit(bits: &[u8], code: u16) -> bool {
    bits.get(code as usize / 8).is_some_and(|b| b >> (code % 8) & 1 == 1)
}

// evdev's bits_from_user rejects a partial long, even for the event types where
// the only bit we need fits in a byte. An ignored type mask lets every stick motion through.
fn key_masks(codes: &[u16]) -> ([u8; size_of::<libc::c_ulong>()], [u8; KEY_BYTES]) {
    let types: libc::c_ulong = 1 << EV_KEY;
    let mut keys = [0u8; KEY_BYTES];
    for &code in codes {
        keys[code as usize / 8] |= 1 << (code % 8);
    }
    (types.to_ne_bytes(), keys)
}

pub struct Dev {
    pub fd: OwnedFd,
}

/// Listen before scanning. A new event node may only be readable after udev sets its permissions.
pub fn new_devices() -> Option<OwnedFd> {
    watch(c"/dev/input")
}

fn watch(dir: &std::ffi::CStr) -> Option<OwnedFd> {
    // SAFETY: takes flags only and returns a fresh descriptor or -1.
    let fd = unsafe { libc::inotify_init1(libc::IN_NONBLOCK | libc::IN_CLOEXEC) };
    if fd < 0 {
        return None;
    }
    // SAFETY: just opened and owned here.
    let fd = unsafe { OwnedFd::from_raw_fd(fd) };
    let events = libc::IN_CREATE | libc::IN_MOVED_TO | libc::IN_ATTRIB;
    // SAFETY: dir is terminated and valid for the call.
    (unsafe { libc::inotify_add_watch(fd.as_raw_fd(), dir.as_ptr(), events) } >= 0).then_some(fd)
}

pub fn drain_changes(fd: &OwnedFd) {
    let mut buf = [0u8; 4096];
    // SAFETY: reads at most the size of the buffer, until the nonblocking queue is empty.
    while unsafe { libc::read(fd.as_raw_fd(), buf.as_mut_ptr().cast(), buf.len()) } > 0 {}
}

impl Dev {
    pub fn open(path: &str) -> Option<Dev> {
        let c = std::ffi::CString::new(path).ok()?;
        // SAFETY: open returns a new descriptor or -1.
        let fd = unsafe { libc::open(c.as_ptr(), libc::O_RDONLY | libc::O_NONBLOCK | libc::O_CLOEXEC) };
        // SAFETY: fd is ours alone.
        (fd >= 0).then(|| Dev { fd: unsafe { OwnedFd::from_raw_fd(fd) } })
    }

    fn ioctl_bits(&self, req: libc::c_ulong) -> Option<[u8; KEY_BYTES]> {
        let mut bits = [0u8; KEY_BYTES];
        // SAFETY: the request names this buffer's length.
        let r = unsafe { libc::ioctl(self.fd.as_raw_fd(), req as _, bits.as_mut_ptr()) };
        (r >= 0).then_some(bits)
    }

    /// Whether the device can send any of `codes` (EVIOCGBIT(EV_KEY)).
    pub fn has_any_key(&self, codes: &[u16]) -> bool {
        self.ioctl_bits(eviocg(0x20 + EV_KEY as u32, KEY_BYTES)).is_some_and(|b| codes.iter().any(|&c| bit(&b, c)))
    }

    /// Has the kernel pass on only these keys, so nothing else wakes the reader. What's down can still
    /// be asked for every key.
    pub fn only_keys(&self, codes: &[u16]) {
        let (types, keys) = key_masks(codes);
        for (kind, bits) in [(0, &types[..]), (EV_KEY as u32, &keys[..])] {
            let mask = Mask { kind, len: bits.len() as u32, bits: bits.as_ptr() as u64 };
            // SAFETY: the mask and the bits it points at outlive the call.
            unsafe { libc::ioctl(self.fd.as_raw_fd(), EVIOCSMASK as _, &mask) };
        }
    }

    /// Whether `code` is down now (EVIOCGKEY); None if the device has gone.
    pub fn key_down(&self, code: u16) -> Option<bool> {
        self.ioctl_bits(eviocg(0x18, KEY_BYTES)).map(|b| bit(&b, code))
    }
}

/// Whether a sysfs capabilities/key bitmap has any of `codes`; true when there is none to read,
/// so the caller opens the device and asks it.
pub fn sysfs_has_any_key(words: Option<&str>, codes: &[u16]) -> bool {
    let Some(words) = words else { return true };
    // Hex words, most significant first, each a C long (64 bits here).
    let words: Vec<&str> = words.split_whitespace().collect();
    let n = words.len();
    let test = |code: u16| {
        let (w, b) = (code as usize / 64, code as u32 % 64);
        w < n && u64::from_str_radix(words[n - 1 - w], 16).is_ok_and(|v| v >> b & 1 == 1)
    };
    codes.iter().any(|&c| test(c))
}

/// Checks sysfs before opening an event node: opening a gamepad node tells KWin's game controller
/// plugin that a game took the pad (it pauses until the close).
pub fn may_have_any_key(name: &str, codes: &[u16]) -> bool {
    let caps = fs::read_to_string(format!("/sys/class/input/{name}/device/capabilities/key")).ok();
    sysfs_has_any_key(caps.as_deref(), codes)
}

/// The key events in a buffer read from an event node, as (code, value).
pub fn key_events(buf: &[u8]) -> impl Iterator<Item = (u16, i32)> + '_ {
    buf.chunks_exact(EVENT_SIZE).filter_map(|ev| {
        let typ = u16::from_ne_bytes([ev[16], ev[17]]);
        let code = u16::from_ne_bytes([ev[18], ev[19]]);
        let value = i32::from_ne_bytes([ev[20], ev[21], ev[22], ev[23]]);
        (typ == EV_KEY).then_some((code, value))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_masks_use_whole_kernel_words_and_only_the_requested_keys() {
        for codes in [&[114, 115][..], &[116], &[0x13a, 0x13b]] {
            let (types, keys) = key_masks(codes);
            for mask in [&types[..], &keys[..]] {
                assert_eq!(mask.len() % size_of::<libc::c_ulong>(), 0);
            }
            assert_eq!(libc::c_ulong::from_ne_bytes(types), 1 << EV_KEY);
            for code in 0..=KEY_MAX as u16 {
                assert_eq!(bit(&keys, code), codes.contains(&code));
            }
        }
    }

    #[test]
    fn input_watch_wakes_on_arrival_and_permission_changes() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("steamling-input-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let name = std::ffi::CString::new(dir.as_os_str().as_encoded_bytes()).unwrap();
        let fd = watch(&name).unwrap();
        let ready = || {
            let mut p = libc::pollfd { fd: fd.as_raw_fd(), events: libc::POLLIN, revents: 0 };
            // SAFETY: one valid pollfd.
            unsafe { libc::poll(&mut p, 1, 0) == 1 }
        };
        let node = dir.join("event0");
        fs::write(&node, "").unwrap();
        assert!(ready());
        drain_changes(&fd);
        assert!(!ready());
        fs::set_permissions(&node, fs::Permissions::from_mode(0o600)).unwrap();
        assert!(ready());
        fs::remove_dir_all(dir).unwrap();
        assert!(watch(&name).is_none());
    }

    #[test]
    fn ioctl_numbers() {
        // EVIOCGKEY(96) and EVIOCGBIT(EV_KEY, 96), as <linux/input.h> builds them
        assert_eq!(eviocg(0x18, 96), 0x8060_4518);
        assert_eq!(eviocg(0x21, 96), 0x8060_4521);
        assert_eq!(EVIOCSMASK, 0x4010_4593);
    }

    #[test]
    fn sysfs_bits() {
        const VOL: [u16; 2] = [115, 114];
        // KEY_VOLUMEUP (115) is bit 51 of the second word from the end, KEY_VOLUMEDOWN bit 50
        assert!(sysfs_has_any_key(Some("8000000000000 0"), &VOL));
        assert!(sysfs_has_any_key(Some("1 4000000000000 ffff"), &VOL));
        assert!(!sysfs_has_any_key(Some("8000000000000"), &VOL));
        assert!(!sysfs_has_any_key(Some("ffff 0"), &VOL));
        assert!(!sysfs_has_any_key(Some(""), &VOL));
        assert!(sysfs_has_any_key(None, &VOL));
        // KEY_POWER (116) is bit 52 of the second word from the end
        assert!(sysfs_has_any_key(Some("10000000000000 0"), &[116]));
        assert!(!sysfs_has_any_key(Some("8000000000000 0"), &[116]));
    }

    #[test]
    fn events() {
        let mut buf = Vec::new();
        for (typ, code, value) in [(1u16, 116u16, 1i32), (0, 0, 0), (1, 116, 0), (3, 0, 5)] {
            buf.extend_from_slice(&[0u8; 16]);
            buf.extend_from_slice(&typ.to_ne_bytes());
            buf.extend_from_slice(&code.to_ne_bytes());
            buf.extend_from_slice(&value.to_ne_bytes());
        }
        assert_eq!(key_events(&buf).collect::<Vec<_>>(), vec![(116, 1), (116, 0)]);
    }
}
