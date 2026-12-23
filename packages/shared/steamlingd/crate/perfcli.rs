// steamling-perf - command-line client for steamling-perfd.
use zbus::zvariant::{OwnedValue, Value};
use zbus::{Connection, Proxy};

const USAGE: &str = "usage: steamling-perf status|profiles|factory|capabilities|reload|profile [id]|gpu auto|gpu <MHz>";
const BUS: &str = "org.steamling.Perf";
const OBJ: &str = "/org/steamling/Perf";
const NATIVE: &str = "org.steamling.Perf1";
const GPU: &str = "com.steampowered.SteamOSManager1.GpuPerformanceLevel1";

/// The JSON perfd returns, laid out one space per level, as the Python client printed it.
/// serde_json indents two spaces per level and never breaks a line inside a string, so halving
/// each line's indent gives that layout.
fn pretty(json: &str) -> Result<String, String> {
    let v: serde_json::Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
    let two = serde_json::to_string_pretty(&v).map_err(|e| e.to_string())?;
    Ok(two
        .lines()
        .map(|l| {
            let indent = l.len() - l.trim_start_matches(' ').len();
            format!("{}{}", " ".repeat(indent / 2), &l[indent..])
        })
        .collect::<Vec<_>>()
        .join("\n"))
}

async fn proxy<'a>(conn: &Connection, iface: &'a str) -> zbus::Result<Proxy<'a>> {
    Proxy::new(conn, BUS, OBJ, iface).await
}

async fn run_async(args: &[&str]) -> Result<Option<String>, String> {
    let conn = Connection::system().await.map_err(|e| e.to_string())?;
    let native = proxy(&conn, NATIVE).await.map_err(|e| e.to_string())?;
    let method = match args {
        ["status"] => Some("GetStatus"),
        ["profiles"] => Some("GetProfiles"),
        ["factory"] => Some("GetFactoryProfiles"),
        ["capabilities"] => Some("GetCapabilities"),
        ["reload"] => Some("Reload"),
        _ => None,
    };
    if let Some(m) = method {
        let json: String = native.call(m, &()).await.map_err(|e| e.to_string())?;
        return pretty(&json).map(Some);
    }
    match args {
        ["profile", rest @ ..] if rest.len() <= 1 => {
            if let Some(id) = rest.first() {
                native.set_property("Profile", *id).await.map_err(|e| e.to_string())?;
            }
            let v: OwnedValue = native.get_property("Profile").await.map_err(|e| e.to_string())?;
            Ok(Some(match &*v {
                Value::Str(s) => s.to_string(),
                other => other.to_string(),
            }))
        }
        ["gpu", level] => {
            let gpu = proxy(&conn, GPU).await.map_err(|e| e.to_string())?;
            if *level == "auto" {
                gpu.set_property("GpuPerformanceLevel", "auto").await.map_err(|e| e.to_string())?;
            } else {
                let mhz: u32 = level.parse().map_err(|_| USAGE.to_string())?;
                gpu.set_property("GpuPerformanceLevel", "manual").await.map_err(|e| e.to_string())?;
                gpu.set_property("ManualGpuClock", mhz).await.map_err(|e| e.to_string())?;
            }
            Ok(None)
        }
        _ => Err(USAGE.to_string()),
    }
}

pub fn run(args: &[&str]) -> i32 {
    let valid = matches!(args, ["status" | "profiles" | "factory" | "capabilities" | "reload"] | ["gpu", _])
        || (args.first() == Some(&"profile") && args.len() <= 2);
    if !valid {
        eprintln!("{USAGE}");
        return 1;
    }
    crate::sys::give_up_after(std::time::Duration::from_secs(25), "steamling-perf");
    match zbus::block_on(run_async(args)) {
        Ok(Some(out)) => {
            println!("{out}");
            0
        }
        Ok(None) => 0,
        Err(e) if e == USAGE => {
            eprintln!("{USAGE}");
            1
        }
        Err(e) => {
            eprintln!("steamling-perf: {e}");
            1
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn json_like_python() {
        // json.dumps(json.loads(s), indent=1)
        let out = super::pretty(r#"{"profile":"balanced","caps":[1,2],"x":{}}"#).unwrap();
        assert_eq!(out, "{\n \"profile\": \"balanced\",\n \"caps\": [\n  1,\n  2\n ],\n \"x\": {}\n}");
    }
}
