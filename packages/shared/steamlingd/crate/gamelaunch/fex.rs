// steamling-game-launch, the FEX part: the x86-on-arm translator's per-game config and profiles,
// where it keeps the code it translated, and exact x87 maths for installers that need it.
use super::*;

impl Launch {
    pub(super) fn load_fex_contract(&self) -> Result<Value, String> {
        let contract = read_json(&self.sys.fex_profiles)?;
        let Value::Object(c) = &contract else {
            return Err(format!("'{}' object has no attribute 'get'", type_name(&contract)));
        };
        let invalid = || "invalid FEX profile contract".to_string();
        let profiles = c.get("profiles").and_then(Value::as_object).ok_or_else(invalid)?;
        if !c.get("defaults").is_some_and(Value::is_object) || !profiles.contains_key("default") {
            return Err(invalid());
        }
        if profiles.values().any(|p| !p.get("config").is_some_and(Value::is_object)) {
            return Err(invalid());
        }
        Ok(contract)
    }

    fn fex_config_dir(&self) -> String {
        // pressure-vessel shares $HOME into the container but not XDG_RUNTIME_DIR, and FEX
        // silently skips an FEX_APP_CONFIG it cannot see.
        py::pjoin(&self.cache_home(), "steamling-fex")
    }

    fn steam_fex_values(&self) -> Map<String, Value> {
        // Our FEX_APP_CONFIG stops Proton writing its own, which carried Steam's per-game TSO and
        // Multiblock (appinfo, STEAM_FEX_*) and a FEX pick made in Steam (STEAM_COMPAT_FEX_CONFIG).
        // Under the Default profile they count, read the way Proton reads them; a Governor
        // profile pick still wins over both.
        let mut values = Map::new();
        for (key, env) in [("TSOEnabled", "STEAM_FEX_TSOENABLED"), ("Multiblock", "STEAM_FEX_MULTIBLOCK")] {
            let v = self.env.get_or(env);
            if v == "0" || v == "1" {
                values.insert(key.into(), v.into());
            }
        }
        let picked = self.env.get_or("STEAM_COMPAT_FEX_CONFIG");
        if !picked.is_empty() {
            values.insert("TSOEnabled".into(), if picked.contains("TSOEnabled:1") { "1" } else { "0" }.into());
            values.insert("Multiblock".into(), if picked.contains("Multiblock:1") { "1" } else { "0" }.into());
        }
        values
    }

    fn proton_fex_overrides(tool: Option<&str>, steam_game_id: Option<&str>) -> Map<String, Value> {
        // Proton's own per-game FEX fixes (fex_application_profiles in its proton script, e.g.
        // exact x87 for The Witcher 3's setup), which went with Proton's config. Read from the
        // Proton that runs the game, so they follow its updates; only a plain dict literal is taken.
        let mut out = Map::new();
        if let Some(Lit::Dict(entry)) = Self::proton_table(tool, "fex_application_profiles", steam_game_id) {
            for (k, v) in entry {
                if let Lit::Dict(inner) = v {
                    let values: Map<String, Value> =
                        inner.iter().map(|(a, b)| (a.str(), Value::String(b.str()))).collect();
                    out.insert(k.str(), Value::Object(values));
                }
            }
        }
        out
    }

    pub(super) fn apply_fex(
        &mut self,
        settings: &Map<String, Value>,
        game_id: Option<&str>,
        profiles: &Map<String, Value>,
        tool: Option<&str>,
    ) -> Result<(), String> {
        let (profile, is_default) = match settings.get("fexProfile") {
            Some(Value::String(id)) if profiles.contains_key(id) => (&profiles[id], id == "default"),
            _ => (&profiles["default"], true),
        };
        // Valve's FEX compat tool (x86 tools, native x86 games) reads this string; Steam exports it
        // empty, so empty counts as unset. "default" equals Valve's own defaults: nothing to say.
        let steam = py::setting(profile.get("steam"));
        if !steam.is_empty() && !is_default && self.env.get_or("STEAM_COMPAT_FEX_CONFIG").is_empty() {
            self.env.set("STEAM_COMPAT_FEX_CONFIG", &steam)?;
        }
        // What goes to FEX from here outranks its own files for single games (exact x87 for Assassin's
        // Creed, say), so a value that the FEX it goes to has anyway stays out.
        let arm = is_arm(tool);
        let theirs = match tool {
            Some(t) if arm => py::pjoin(t, "files/share/fex-emu/Config.json"),
            _ => self.sys.fex_config.clone(),
        };
        let theirs = read_json(&theirs).unwrap_or_default();
        let mut cfg = profile["config"].as_object().cloned().unwrap_or_default();
        cfg.retain(|k, v| theirs["Config"].get(k) != Some(v));
        if !arm {
            // Valve's FEX reads Steam's values by itself.
            if is_default && tool.is_some() {
                cfg.extend(self.steam_fex_values());
            }
            // The system's FEX and Valve's each have files of their own, and both read this. Valve's
            // knows nothing of split locks.
            cfg.insert("StrictInProcessSplitLocks".into(), "1".into());
            for (key, value) in &cfg {
                self.env.setdefault(&format!("FEX_{}", key.to_uppercase()), py::setting(Some(value)))?;
            }
            return Ok(());
        }
        // Proton points its FEX at its own share/fex-emu (FEX_APP_CONFIG_LOCATION), whose
        // Config.json holds Valve's tuning for ARM Proton, a 500-instruction block limit among
        // it, and this file is layered over that. So it carries only what we decide: the
        // profile, Steam's per-game values and Proton's per-game overrides. Copying the system
        // FEX config in as well, as this used to, overrode that tuning with FEX's generic
        // defaults in every game.
        if is_default {
            cfg.extend(self.steam_fex_values());
        }
        // Proton's own file lets FEX log into the Proton log when one is being written.
        if !matches!(self.env.get_or("PROTON_LOG").as_str(), "" | "0") {
            cfg.insert("SilentLog".into(), "0".into());
        }
        if self.env.has("FEX_APP_CONFIG") {
            return Ok(()); // the user has a file of their own
        }
        let sid = self.env.get("SteamGameId").filter(|s| !s.is_empty()).or(game_id.map(String::from));
        let overrides = Self::proton_fex_overrides(tool, sid.as_deref());
        let mut config = Map::new();
        config.insert("Config".into(), Value::Object(cfg));
        if !overrides.is_empty() {
            config.insert("AppOverrides".into(), Value::Object(overrides));
        }
        let dir = self.fex_config_dir();
        py::mkdir(&dir, 0o700, true, true).map_err(|e| e.to_string())?;
        // Each launch writes <game>.<pid>.json and FEX re-reads it in every process the game
        // starts, so a file goes only once the launch that wrote it is gone; a session running
        // past a day used to lose its config for anything it started after that.
        for old in glob(&dir, ".json") {
            let name = name_of(&old);
            let stem = match name.rfind('.') {
                Some(i) if i > 0 => &name[..i],
                _ => name,
            };
            let pid = stem.rsplit('.').next().unwrap_or(stem);
            let alive = py::isdigit(pid) && Path::new(&format!("/proc/{pid}")).exists();
            if !alive && mtime(&old).is_ok_and(|m| m < now() - 3600.0) {
                let _ = fs::remove_file(&old);
            }
        }
        let name = format!("{}.{}.json", game_id.unwrap_or("global"), self.pid);
        let target = py::join(&dir, &name);
        let tmp = py::join(&dir, &format!(".{name}.tmp"));
        let written = fs::write(&tmp, dump(&Value::Object(config), 2))
            .at(&tmp)
            .and_then(|()| fs::rename(&tmp, &target).map_err(|e| py::oserr(e, &tmp, Some(&target))));
        let _ = py::unlink_missing_ok(&tmp);
        written.map_err(|e| e.to_string())?;
        self.env.set("FEX_APP_CONFIG", &target)
    }

    pub(super) fn apply_x86_code_cache(&mut self, tool: Option<&str>) -> Result<(), String> {
        // An x86 Proton runs under the system's FEX, whose code cache is off, so each launch
        // translated the whole game and Wine again and hitched wherever new code came up. Valve's
        // FEX, for ARM Proton and native x86 games, keeps its translations; this does the same,
        // with one cache per game among Steam's others: FEX reads a cache's index whenever a
        // process starts, so one for everything would slow every small x86 program down. FEX
        // deletes folders it doesn't know beside its own, so the cache has a folder to itself,
        // and the path has to end in a slash. FEX_DISKCACHE=0 in a game's launch options wins.
        let shaders = self.env.get_or("STEAM_COMPAT_SHADER_PATH");
        let shaders = py::strip(&shaders).trim_end_matches('/').to_string();
        if tool.is_none() || is_arm(tool) || !shaders.starts_with('/') {
            return Ok(());
        }
        self.env.setdefault("FEX_DISKCACHE", "1")?;
        self.env.setdefault("FEX_DISKCACHEPATH", format!("{shaders}/fex-x86/"))
    }

    pub(super) fn apply_installer(
        &mut self,
        args: &[OsString],
        game_id: Option<&str>,
        tool: Option<&str>,
    ) -> Result<(), String> {
        // Installers made with Inno Setup, as all of GOG's are, copy memory through the x87
        // registers. With reduced precision the copies lose bits, and the installer stops at a path
        // it can't find. GE-Proton looks for them too, but only when it's an ARM one, and Valve's
        // Proton doesn't. Only a game that was added to Steam by hand can be one, and Steam gives
        // those the upper half of its ids. The installer hands the setting on to its second half.
        if tool.is_none() || !game_id.and_then(small_int).is_some_and(|id| id > i32::MAX as u64) {
            return Ok(());
        }
        let exe = args.iter().map(|a| a.to_string_lossy()).find(|a| a.to_lowercase().ends_with(".exe"));
        let mut head = Vec::new();
        let Some(Ok(file)) = exe.map(|e| fs::File::open(&*e)) else { return Ok(()) };
        file.take(4 << 20).read_to_end(&mut head).map_err(|e| e.to_string())?;
        // Newer installers carry the first anywhere in them; older ones have their mark at the start.
        if head.windows(6).any(|w| w == b"rDlPtS") || head.get(0x30..0x34) == Some(b"Inno") {
            self.env.setdefault("FEX_X87REDUCEDPRECISION", "0")?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gamelaunch::testkit::*;

    // ------------------------------------------------------------------ FEX

    #[test]
    fn steam_values_count_and_a_pick_in_steam_wins() {
        let t = Tmp::new("fexvalues");
        let l = launch(&t, &[("STEAM_FEX_TSOENABLED", "0"), ("STEAM_FEX_MULTIBLOCK", "1")]);
        assert_eq!(Value::Object(l.steam_fex_values()), json!({"TSOEnabled": "0", "Multiblock": "1"}));
        let l = launch(&t, &[("STEAM_FEX_TSOENABLED", "1"), ("STEAM_COMPAT_FEX_CONFIG", "TSOEnabled:0,Multiblock:1")]);
        assert_eq!(Value::Object(l.steam_fex_values()), json!({"TSOEnabled": "0", "Multiblock": "1"}));
        assert!(launch(&t, &[("STEAM_COMPAT_FEX_CONFIG", "")]).steam_fex_values().is_empty());
    }

    #[test]
    fn protons_own_fex_fixes_are_read_from_the_running_proton() {
        let t = Tmp::new("fexoverrides");
        let tool = arm_proton(&t);
        assert_eq!(
            Value::Object(Launch::proton_fex_overrides(Some(&tool), Some("292030"))),
            json!({"setup*": {"X87ReducedPrecision": "0"}})
        );
        assert!(Launch::proton_fex_overrides(Some(&tool), Some("613830")).is_empty());
        fs::write(py::pjoin(&tool, "proton"), "this is not python (").unwrap();
        assert!(Launch::proton_fex_overrides(Some(&tool), Some("292030")).is_empty());
        assert!(Launch::proton_fex_overrides(None, Some("292030")).is_empty());
    }

    fn written_config(t: &Tmp, profile: &str, env: &[(&str, &str)]) -> Value {
        let tool = arm_proton(t);
        let profiles = settings(json!({
            "default": {"config": {"TSOEnabled": "1", "Multiblock": "1"}, "steam": "TSOEnabled:1,Multiblock:1"},
            "fast": {"config": {"TSOEnabled": "0", "Multiblock": "1"}, "steam": "TSOEnabled:0,Multiblock:1"},
        }));
        let cache = t.p("cache");
        let mut all = vec![("XDG_CACHE_HOME", cache.as_str())];
        all.extend_from_slice(env);
        let mut l = launch(t, &all);
        l.apply_fex(&settings(json!({"fexProfile": profile})), Some("292030"), &profiles, Some(&tool)).unwrap();
        let file = env_of(&l, "FEX_APP_CONFIG").unwrap();
        let text = fs::read_to_string(&file).unwrap();
        assert!(text.ends_with("}\n") && text.contains("\n  \""), "indent=2, sort_keys, a line end");
        serde_json::from_str(&text).unwrap()
    }

    #[test]
    fn the_written_fex_config() {
        let t = Tmp::new("fexconfig");
        // the Default profile takes Steam's values and Proton's overrides
        let c = written_config(&t, "default", &[("STEAM_FEX_TSOENABLED", "0"), ("SteamGameId", "292030")]);
        assert_eq!(c["Config"]["TSOEnabled"], "0");
        assert_eq!(c["AppOverrides"], json!({"setup*": {"X87ReducedPrecision": "0"}}));
        // a Governor pick wins over Steam
        let c = written_config(&t, "fast", &[("STEAM_FEX_TSOENABLED", "1"), ("SteamGameId", "292030")]);
        assert_eq!(c["Config"]["TSOEnabled"], "0");
        assert!(c.get("AppOverrides").is_some());
        // only the profile's keys go in: Proton's MaxInst and the system FEX's RootFS stay out
        assert_eq!(written_config(&t, "default", &[])["Config"], json!({"TSOEnabled": "1", "Multiblock": "1"}));
        // FEX logs into a Proton log
        assert_eq!(written_config(&t, "default", &[("PROTON_LOG", "1")])["Config"]["SilentLog"], "0");
        assert!(written_config(&t, "default", &[("PROTON_LOG", "0")])["Config"].get("SilentLog").is_none());
        // what Proton's own file says already stays out, so that FEX's files for single games count
        t.write(
            "Proton 11.0 (ARM64)/files/share/fex-emu/Config.json",
            r#"{"Config": {"TSOEnabled": "1", "Multiblock": "0"}}"#,
        );
        assert_eq!(written_config(&t, "default", &[])["Config"], json!({"Multiblock": "1"}));
        assert_eq!(written_config(&t, "fast", &[])["Config"], json!({"TSOEnabled": "0", "Multiblock": "1"}));
        let steam = written_config(&t, "default", &[("STEAM_FEX_TSOENABLED", "1")]);
        assert_eq!(steam["Config"]["TSOEnabled"], "1");
    }

    #[test]
    fn x86_protons_and_games_get_the_preset_too() {
        let t = Tmp::new("fexx86");
        t.write(
            "fex-emu/Config.json",
            r#"{"Config": {"RootFS": "/r", "X87ReducedPrecision": "1", "StrictInProcessSplitLocks": "1"}}"#,
        );
        let tool = t.mkdir("Proton 11.0");
        let profiles = settings(json!({
            "default": {"config": {"X87ReducedPrecision": "1", "StrictInProcessSplitLocks": "1"}},
            "compatible": {"config": {"X87ReducedPrecision": "0", "Multiblock": "0"}, "steam": "TSOEnabled:1,Multiblock:0"},
        }));
        let run = |profile: &str, tool: Option<&str>, env: &[(&str, &str)]| {
            let mut l = launch(&t, env);
            l.apply_fex(&settings(json!({"fexProfile": profile})), Some("1"), &profiles, tool).unwrap();
            assert_eq!(env_of(&l, "FEX_APP_CONFIG"), None);
            ["X87REDUCEDPRECISION", "MULTIBLOCK", "STRICTINPROCESSSPLITLOCKS"]
                .map(|k| env_of(&l, &format!("FEX_{k}")).unwrap_or("-".into()))
                .join(" ")
        };
        assert_eq!(run("default", Some(&tool), &[]), "- - 1");
        assert_eq!(run("compatible", Some(&tool), &[]), "0 0 1");
        assert_eq!(run("compatible", None, &[]), "0 0 1");
        // one in the game's launch options stays
        assert_eq!(run("compatible", None, &[("FEX_MULTIBLOCK", "1")]), "0 1 1");
        // what Steam has for the game counts with a Proton, if nothing was picked in Governor
        let steam = [("STEAM_FEX_MULTIBLOCK", "0")];
        assert_eq!(run("default", Some(&tool), &steam), "- 0 1");
        assert_eq!(run("default", None, &steam), "- - 1");
        assert_eq!(run("compatible", Some(&tool), &[("STEAM_FEX_MULTIBLOCK", "1")]), "0 0 1");
    }

    #[test]
    fn installers_get_exact_x87() {
        let t = Tmp::new("inno");
        let tool = arm_proton(&t);
        let run = |name: &str, content: &[u8], id: &str| {
            let exe = t.p(name);
            fs::write(&exe, content).unwrap();
            let args = ["AppId=1", "/x/proton", "waitforexitandrun", &exe].map(OsString::from);
            let mut l = launch(&t, &[]);
            l.apply_installer(&args, Some(id), Some(&tool)).unwrap();
            env_of(&l, "FEX_X87REDUCEDPRECISION")
        };
        let now = [&[0u8; 5000][..], b"rDlPtS\xcd\xe6\xd7\x7b\x0b\x2a"].concat();
        let old = [&[0u8; 0x30][..], b"Inno"].concat();
        assert_eq!(run("setup_a_game.exe", &now, "3000000000").as_deref(), Some("0"));
        assert_eq!(run("SETUP.EXE", &old, "3000000000").as_deref(), Some("0"));
        assert_eq!(run("game.exe", b"MZ", "3000000000"), None);
        // a game from Steam isn't looked at
        assert_eq!(run("setup_a_game.exe", &now, "613830"), None);
    }
}
