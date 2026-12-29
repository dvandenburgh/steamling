// Cemu's controller profile, looked at before each start of it (emulaunch.rs). Cemu binds it to one SDL
// GUID, and the pad differs per session: game mode gets Steam Input's virtual pad, desktop mode
// InputPlumber's xb360. This asks the SDL that Cemu links (GUIDs vary by SDL version) and rewrites
// only uuid and display_name, never the mappings. The profile's second controller is the handheld's
// motion sensor over DSU (steamlingd dsu), which neither pad has; a profile from before it gets it
// added once.
use crate::xml::{self, Element};
use std::collections::{HashMap, HashSet};
use std::ffi::{c_char, c_int, CStr};
use std::fs;
use std::path::Path;

const TEMPLATE: &str = "/usr/share/steamling-emulation/cemu-controller0.xml.in";

#[repr(C)]
#[derive(Clone, Copy)]
struct Guid([u8; 16]);

/// The connected pads as (GUID, name), as SDL lists them.
fn joysticks() -> Vec<(String, String)> {
    const SDL_INIT_JOYSTICK: u32 = 0x200;
    // Keeps the probe off the screen inside a launcher. The process is single-threaded here.
    if std::env::var_os("SDL_VIDEODRIVER").is_none() {
        std::env::set_var("SDL_VIDEODRIVER", "dummy");
    }
    // SAFETY: each symbol is cast to SDL2's own signature for it, and SDL is initialised before the
    // joystick calls and shut down after them. The name is copied before the next call.
    unsafe {
        let lib = libc::dlopen(c"libSDL2-2.0.so.0".as_ptr(), libc::RTLD_NOW | libc::RTLD_LOCAL);
        if lib.is_null() {
            return Vec::new();
        }
        macro_rules! sym {
            ($name:literal, $t:ty) => {{
                let p = libc::dlsym(lib, $name.as_ptr());
                if p.is_null() {
                    return Vec::new();
                }
                std::mem::transmute::<*mut libc::c_void, $t>(p)
            }};
        }
        let init = sym!(c"SDL_Init", unsafe extern "C" fn(u32) -> c_int);
        let quit = sym!(c"SDL_Quit", unsafe extern "C" fn());
        let count = sym!(c"SDL_NumJoysticks", unsafe extern "C" fn() -> c_int);
        let guid_of = sym!(c"SDL_JoystickGetDeviceGUID", unsafe extern "C" fn(c_int) -> Guid);
        let name_of = sym!(c"SDL_JoystickNameForIndex", unsafe extern "C" fn(c_int) -> *const c_char);
        if init(SDL_INIT_JOYSTICK) != 0 {
            return Vec::new();
        }
        let found = (0..count())
            .map(|i| {
                // SDL_JoystickGetGUIDString's own spelling: the 16 bytes in lower-case hex
                let guid: String = guid_of(i).0.iter().map(|b| format!("{b:02x}")).collect();
                let name = name_of(i);
                let name = if name.is_null() {
                    "Controller".to_string()
                } else {
                    CStr::from_ptr(name).to_string_lossy().into_owned()
                };
                (guid, name)
            })
            .collect();
        quit();
        found
    }
}

/// The GUIDs of the connected pads. Loads SDL, so it's for a process of its own.
pub fn guids() -> Vec<String> {
    joysticks().into_iter().map(|(guid, _)| guid).collect()
}

/// The pads as (Cemu's "<n>_<guid>", name), where n counts devices sharing a GUID.
fn numbered(pads: Vec<(String, String)>) -> Vec<(String, String)> {
    let mut seen: HashMap<String, u32> = HashMap::new();
    pads.into_iter()
        .map(|(guid, name)| {
            let n = seen.entry(guid.clone()).or_default();
            let id = format!("{n}_{guid}");
            *n += 1;
            (id, name)
        })
        .collect()
}

fn is_dsu(c: &Element) -> bool {
    c.tag == "controller" && c.findtext("api") == Some("DSUController")
}

/// Appends the template's DSU controller to a profile without one. True if it changed.
fn add_motion(root: &mut Element, template: &str) -> bool {
    if root.children.iter().any(is_dsu) {
        return false;
    }
    let dsu = xml::parse(template).ok().and_then(|t| t.children.into_iter().find(is_dsu));
    let found = dsu.is_some();
    root.children.extend(dsu);
    found
}

/// The profile to write for these pads, or None when the one there is right already.
fn updated(profile: Option<&str>, template: Option<&str>, pads: &[(String, String)]) -> Option<String> {
    let (uuid, name) = pads.first()?;
    let connected: HashSet<&str> = pads.iter().map(|(u, _)| u.as_str()).collect();
    if let Some(mut root) = profile.and_then(|p| xml::parse(p).ok()) {
        let own: Vec<usize> = (0..root.children.len()).filter(|&i| root.children[i].tag == "controller").collect();
        if let Some(&first) = own.first() {
            let bound = own.iter().any(|&i| connected.contains(root.children[i].findtext("uuid").unwrap_or("")));
            let mut changed = add_motion(&mut root, template.unwrap_or(""));
            if !bound {
                for (tag, value) in [("uuid", uuid), ("display_name", name)] {
                    let node = &mut root.children[first];
                    let at = node.children.iter().position(|c| c.tag == tag).unwrap_or_else(|| {
                        node.children.push(Element::new(tag));
                        node.children.len() - 1
                    });
                    node.children[at].text = Some(value.clone());
                }
                changed = true;
            }
            return changed.then(|| format!("<?xml version='1.0' encoding='UTF-8'?>\n{}", xml::tostring(&root)));
        }
    }
    let escaped = name.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    Some(template?.replace("__UUID__", uuid).replace("__DISPLAY_NAME__", &escaped))
}

pub fn run() -> i32 {
    let pads = numbered(joysticks());
    if pads.is_empty() {
        return 0;
    }
    let home = std::env::var("HOME").ok().filter(|h| !h.is_empty()).unwrap_or_else(crate::py::passwd_home);
    let path = Path::new(&home).join(".config/Cemu/controllerProfiles/controller0.xml");
    let profile = match fs::read_to_string(&path) {
        // it's there, so it isn't ours to write anew
        Err(e) if !matches!(e.kind(), std::io::ErrorKind::NotFound | std::io::ErrorKind::InvalidData) => {
            eprintln!("steamling: {}: {e}", path.display());
            return 1;
        }
        profile => profile.ok(),
    };
    if let Some(text) = updated(profile.as_deref(), fs::read_to_string(TEMPLATE).ok().as_deref(), &pads) {
        if let Err(e) = crate::sys::atomic_write(&path, &text) {
            eprintln!("steamling: {}: {e}", path.display());
            return 1;
        }
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEMPLATE: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<emulated_controller>\n\t<controller>\n\t\t<api>SDLController</api>\n\
        \t\t<uuid>__UUID__</uuid>\n\t\t<display_name>__DISPLAY_NAME__</display_name>\n\t</controller>\n\
        \t<controller>\n\t\t<api>DSUController</api>\n\t\t<uuid>0</uuid>\n\t</controller>\n</emulated_controller>\n";

    fn pads(list: &[(&str, &str)]) -> Vec<(String, String)> {
        numbered(list.iter().map(|(g, n)| (g.to_string(), n.to_string())).collect())
    }

    #[test]
    fn twins_are_numbered() {
        let ids: Vec<String> = pads(&[("aa", "x"), ("bb", "y"), ("aa", "z")]).into_iter().map(|(i, _)| i).collect();
        assert_eq!(ids, ["0_aa", "0_bb", "1_aa"]);
    }

    #[test]
    fn a_new_profile_comes_from_the_template() {
        let text = updated(None, Some(TEMPLATE), &pads(&[("aa", "Tom & <Jerry>")])).unwrap();
        assert!(text.contains("<uuid>0_aa</uuid>") && text.contains("Tom &amp; &lt;Jerry&gt;"));
        // a file that isn't a profile is replaced, and without a template nothing is written
        assert!(updated(Some("<broken"), Some(TEMPLATE), &pads(&[("aa", "x")])).is_some());
        assert!(updated(None, None, &pads(&[("aa", "x")])).is_none());
        assert!(updated(None, Some(TEMPLATE), &[]).is_none());
        // what it wrote needs no second write
        assert!(updated(Some(&text), Some(TEMPLATE), &pads(&[("aa", "x")])).is_none());
    }

    #[test]
    fn only_the_binding_moves_to_the_new_pad() {
        let old =
            "<emulated_controller><type>Wii U GamePad</type><controller><api>SDLController</api><uuid>0_old</uuid>\
                   <rumble>0.5</rumble></controller></emulated_controller>";
        let text = updated(Some(old), Some(TEMPLATE), &pads(&[("new", "Pad é")])).unwrap();
        assert!(
            text.starts_with("<?xml version='1.0' encoding='UTF-8'?>\n<emulated_controller><type>Wii U GamePad</type>")
        );
        assert!(text.contains("<uuid>0_new</uuid><rumble>0.5</rumble><display_name>Pad é</display_name>"));
        assert!(text.contains("DSUController"), "the motion sensor is added");
        // a profile bound to any connected pad keeps its binding, and only gains the sensor
        let text = updated(Some(old), Some(TEMPLATE), &pads(&[("new", "a"), ("old", "b")])).unwrap();
        assert!(text.contains("<uuid>0_old</uuid>") && text.contains("DSUController") && !text.contains("0_new"));
    }
}
