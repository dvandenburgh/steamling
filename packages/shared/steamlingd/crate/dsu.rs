// dsu - the handheld's motion sensor for emulators, over the cemuhook (DSU) protocol on
// 127.0.0.1:26760. Cemu, Azahar and Dolphin read motion this way; through Steam they only see
// Steam's virtual pad, which has none.
//
// The motion comes from InputPlumber's virtual Steam Deck controller (28de:1205), the same reports
// Steam reads, so the axes match what Steam's own gyro settings see and gyro.conf corrects both.
// hidraw lets several readers share a device, so Steam is never disturbed.
//
// Nothing is read while no emulator is asking: the hidraw node is only open while a client has
// asked for data in the last DSU_TIMEOUT, so an idle handheld pays nothing for this.
use crate::sys::{self, Result};
use std::collections::HashMap;
use std::fs;
use std::net::{SocketAddr, UdpSocket};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::time::Duration;

const ADDR: &str = "127.0.0.1:26760";
const PROTOCOL: u16 = 1001;
const DSU_TIMEOUT: Duration = Duration::from_secs(5); // the protocol's own: a client re-asks every second or so
const MSG_VERSION: u32 = 0x100000;
const MSG_INFO: u32 = 0x100001;
const MSG_DATA: u32 = 0x100002;

// Steam Deck input report (64 bytes): 01 00 09 40, then a u32 frame counter, then at byte 24 the
// accelerometer and at byte 30 the gyro, three little-endian s16 each, in the Deck's own axes:
// right-to-left, top-to-bottom, front-to-back. 16384 per g; +/-2000 deg/s over the s16 range.
const ACCEL_PER_G: f32 = 16384.0;
const GYRO_PER_DPS: f32 = 32768.0 / 2000.0;
const DECK_VID: u32 = 0x28DE;
const DECK_PID: u32 = 0x1205;

pub(crate) fn crc32(data: &[u8]) -> u32 {
    // Work out the eight shifts for each possible byte once at compile time.
    const TABLE: [u32; 256] = {
        let mut table = [0; 256];
        let mut i = 0;
        while i < table.len() {
            let mut v = i as u32;
            let mut bits = 8;
            while bits > 0 {
                v = if v & 1 != 0 { (v >> 1) ^ 0xEDB8_8320 } else { v >> 1 };
                bits -= 1;
            }
            table[i] = v;
            i += 1;
        }
        table
    };
    let mut crc = u32::MAX;
    for &b in data {
        crc = (crc >> 8) ^ TABLE[(crc as u8 ^ b) as usize];
    }
    !crc
}

/// /dev/hidrawN of the virtual Steam Deck controller, or None.
fn find_deck_hidraw() -> Option<String> {
    for name in sys::list("/sys/class/hidraw") {
        let Ok(uevent) = fs::read_to_string(format!("/sys/class/hidraw/{name}/device/uevent")) else { continue };
        for line in uevent.lines() {
            let Some(id) = line.strip_prefix("HID_ID=") else { continue };
            let parts: Vec<&str> = id.split(':').collect();
            if parts.len() == 3
                && u32::from_str_radix(parts[1], 16).ok() == Some(DECK_VID)
                && u32::from_str_radix(parts[2], 16).ok() == Some(DECK_PID)
            {
                return Some(format!("/dev/{name}"));
            }
        }
    }
    None
}

pub fn packet(server_id: u32, msg_type: u32, payload: &[u8]) -> Vec<u8> {
    let mut body = msg_type.to_le_bytes().to_vec();
    body.extend_from_slice(payload);
    let mut p = Vec::with_capacity(16 + body.len());
    p.extend_from_slice(b"DSUS");
    p.extend_from_slice(&PROTOCOL.to_le_bytes());
    p.extend_from_slice(&(body.len() as u16).to_le_bytes());
    p.extend_from_slice(&0u32.to_le_bytes()); // CRC, over the packet with this field zero
    p.extend_from_slice(&server_id.to_le_bytes());
    p.extend_from_slice(&body);
    checksum(&mut p);
    p
}

fn checksum(p: &mut [u8]) {
    p[8..12].fill(0);
    let crc = crc32(p);
    p[8..12].copy_from_slice(&crc.to_le_bytes());
}

/// slot, state (2 = connected), model (2 = full gyro), connection (1 = USB), MAC, battery
pub fn slot_header(slot: u8, connected: bool) -> Vec<u8> {
    if connected {
        vec![slot, 2, 2, 1, 0, 0, 0, 0, 0, 1, 0x05]
    } else {
        vec![slot, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]
    }
}

/// Buttons, sticks (centred), analog buttons and both touches are left neutral: emulators use
/// the pad they already have for those, and this server only for motion.
fn motion_packet(server_id: u32) -> Vec<u8> {
    let mut payload = [0; 80];
    payload[..11].copy_from_slice(&slot_header(0, true));
    payload[11] = 1;
    payload[20..24].fill(128);
    packet(server_id, MSG_DATA, &payload)
}

/// The header, slot and controls stay the same for the life of the server.
fn update_motion(packet: &mut [u8], number: u32, ts_us: u64, accel: [f32; 3], gyro: [f32; 3]) {
    let payload = &mut packet[20..];
    payload[12..16].copy_from_slice(&number.to_le_bytes());
    payload[48..56].copy_from_slice(&ts_us.to_le_bytes());
    for (dst, v) in payload[56..].chunks_exact_mut(4).zip(accel.iter().chain(&gyro)) {
        dst.copy_from_slice(&v.to_le_bytes());
    }
    checksum(packet);
}

/// (accel xyz in g, gyro pitch/yaw/roll in deg/s) in DSU's axes, from a Deck report.
pub fn motion_from_report(r: &[u8]) -> ([f32; 3], [f32; 3]) {
    let s = |i: usize| i16::from_le_bytes([r[24 + 2 * i], r[25 + 2 * i]]) as f32;
    let (a_rl, a_tb, a_fb, g_rl, g_tb, g_fb) = (s(0), s(1), s(2), s(3), s(4), s(5));
    (
        [-a_rl / ACCEL_PER_G, -a_fb / ACCEL_PER_G, a_tb / ACCEL_PER_G],
        [g_rl / GYRO_PER_DPS, -g_fb / GYRO_PER_DPS, g_tb / GYRO_PER_DPS],
    )
}

fn open_hid(path: &str) -> Option<OwnedFd> {
    let c = std::ffi::CString::new(path).ok()?;
    // SAFETY: open returns a new descriptor or -1.
    let fd = unsafe { libc::open(c.as_ptr(), libc::O_RDONLY | libc::O_NONBLOCK | libc::O_CLOEXEC) };
    // SAFETY: fd is ours alone.
    (fd >= 0).then(|| unsafe { OwnedFd::from_raw_fd(fd) })
}

fn random_u32() -> u32 {
    let mut b = [0u8; 4];
    // SAFETY: getrandom fills the buffer it is handed.
    unsafe { libc::getrandom(b.as_mut_ptr().cast(), 4, 0) };
    u32::from_le_bytes(b)
}

pub fn run() -> Result<()> {
    let sock = UdpSocket::bind(ADDR)?;
    let server_id = random_u32();
    let mut clients: HashMap<SocketAddr, Duration> = HashMap::new(); // addr -> time of its last data request
    let mut hid: Option<OwnedFd> = None; // the Deck hidraw while someone is listening
    let mut number: u32 = 0;
    let mut next_scan = Duration::ZERO;
    let mut msg = [0u8; 1024];
    let mut report = [0u8; 64];
    let mut data = motion_packet(server_id);

    loop {
        let now = sys::monotonic();
        clients.retain(|_, t| now.saturating_sub(*t) < DSU_TIMEOUT);
        if !clients.is_empty() && hid.is_none() && now >= next_scan {
            hid = find_deck_hidraw().and_then(|p| open_hid(&p));
            next_scan = now + Duration::from_secs(1);
        }
        if clients.is_empty() {
            hid = None;
        }

        // poll ignores a negative descriptor while the sensor is closed.
        let mut fds = [
            libc::pollfd { fd: sock.as_raw_fd(), events: libc::POLLIN, revents: 0 },
            libc::pollfd { fd: hid.as_ref().map_or(-1, AsRawFd::as_raw_fd), events: libc::POLLIN, revents: 0 },
        ];
        let timeout = if clients.is_empty() { -1 } else { 1000 };
        // SAFETY: fds is a valid array of pollfd for its length.
        let n = unsafe { libc::poll(fds.as_mut_ptr(), fds.len() as _, timeout) };
        if n < 0 {
            continue; // EINTR
        }

        if fds[0].revents & libc::POLLIN != 0 {
            if let Ok((len, addr)) = sock.recv_from(&mut msg) {
                let m = &msg[..len];
                if len >= 20 && &m[..4] == b"DSUC" {
                    let kind = u32::from_le_bytes(m[16..20].try_into().unwrap());
                    if kind == MSG_VERSION {
                        let _ = sock.send_to(&packet(server_id, MSG_VERSION, &PROTOCOL.to_le_bytes()), addr);
                    } else if kind == MSG_INFO && len >= 24 {
                        let count = i32::from_le_bytes(m[20..24].try_into().unwrap()).clamp(0, 4) as usize;
                        for &slot in m[24..].iter().take(count) {
                            let connected = slot == 0 && (hid.is_some() || find_deck_hidraw().is_some());
                            let mut payload = slot_header(slot, connected);
                            payload.push(0);
                            let _ = sock.send_to(&packet(server_id, MSG_INFO, &payload), addr);
                        }
                    } else if kind == MSG_DATA {
                        clients.insert(addr, sys::monotonic());
                    }
                }
            }
        }

        if fds[1].revents != 0 {
            let fd = fds[1].fd;
            // SAFETY: reads into a buffer of the length given.
            let r = unsafe { libc::read(fd, report.as_mut_ptr().cast(), report.len()) };
            if r < 0 && std::io::Error::last_os_error().kind() != std::io::ErrorKind::WouldBlock {
                // InputPlumber restarted or the target went away: look for it again.
                hid = None;
                continue;
            }
            if fds[1].revents & (libc::POLLHUP | libc::POLLERR | libc::POLLNVAL) != 0 && r <= 0 {
                hid = None;
                continue;
            }
            let r = r.max(0) as usize;
            if r >= 36 && report[0] == 0x01 && report[2] == 0x09 {
                let (accel, gyro) = motion_from_report(&report[..r]);
                number = number.wrapping_add(1);
                let ts_us = sys::monotonic().as_micros() as u64;
                update_motion(&mut data, number, ts_us, accel, gyro);
                clients.retain(|addr, _| sock.send_to(&data, addr).is_ok());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crc_matches_zlib() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
    }

    #[test]
    fn sizes_match_the_protocol() {
        assert_eq!(slot_header(0, true).len(), 11);
        // 11 slot + 1 connected + 4 number + 4 buttons + 4 sticks + 12 analog + 12 touch + 8 ts + 24 motion
        assert_eq!(motion_packet(7).len(), 20 + 80);
        let p = packet(7, MSG_VERSION, &PROTOCOL.to_le_bytes());
        assert_eq!(&p[..4], b"DSUS");
        assert_eq!(u16::from_le_bytes([p[6], p[7]]) as usize, p.len() - 16);
        let mut z = p.clone();
        z[8..12].copy_from_slice(&[0; 4]);
        assert_eq!(u32::from_le_bytes(p[8..12].try_into().unwrap()), crc32(&z));
    }

    #[test]
    fn reusing_a_motion_packet_matches_a_fresh_one() {
        let mut data = motion_packet(7);
        for n in [u32::MAX, 0, 42] {
            let ts = u64::from(n) << 24;
            let accel = [n as f32, -0.5, 0.25];
            let gyro = [5.0, -6.0, 7.0];
            update_motion(&mut data, n, ts, accel, gyro);
            let mut body = slot_header(0, true);
            body.push(1);
            body.extend(n.to_le_bytes());
            body.extend([0; 4]);
            body.extend([128; 4]);
            body.extend([0; 24]);
            body.extend(ts.to_le_bytes());
            for v in accel.into_iter().chain(gyro) {
                body.extend(v.to_le_bytes());
            }
            assert_eq!(data, packet(7, MSG_DATA, &body));
        }
    }

    #[test]
    fn axes() {
        let mut r = [0u8; 64];
        for (i, v) in [16384i16, 0, 0, 0, 0, 16].iter().enumerate() {
            r[24 + 2 * i..26 + 2 * i].copy_from_slice(&v.to_le_bytes());
        }
        let (a, g) = motion_from_report(&r);
        assert_eq!(a, [-1.0, -0.0, 0.0]);
        assert_eq!(g[1], -16.0 / GYRO_PER_DPS);
    }
}
