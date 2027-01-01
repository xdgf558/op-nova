use super::*;

impl Builder {
    // All reads are restricted to regular files from the verified source set.
    // The strings in a manifest are lookup keys, never paths to open directly.
    fn data(&mut self, lib: &Library, name: &str, limit: u64) -> Option<Vec<u8>> {
        let file = self.files.get(name)?;
        let data = read(lib, name, limit).and_then(|bytes| {
            ensure!(file.revision == digest(&bytes), "File changed during indexing");
            Ok(bytes)
        });
        match data {
            Ok(bytes) => Some(bytes),
            Err(e) => {
                self.report("error", "invalid", name, format!("{e:#}"));
                None
            }
        }
    }

    fn json(&mut self, lib: &Library, name: &str, limit: u64) -> Option<Value> {
        match serde_json::from_slice(&self.data(lib, name, limit)?) {
            Ok(value) => Some(value),
            Err(e) => {
                self.report("error", "invalid", name, e.to_string());
                None
            }
        }
    }

    fn register(&mut self, kind: Kind, key: &str, path: &str) {
        let old = self.aliases.insert((kind, key.into()), path.to_owned());
        if let Some(first) = old
            && path != first
        {
            self.report("warning", "ambiguous", path, format!("{key} · {first}"));
        }
    }

    fn battle(&mut self, from: &str, rules: &Value) {
        let mut actor = |object: &Value, who: &str| {
            for slot in ["model", "sprite", "background"] {
                if let Some(file) = object[slot].as_str() {
                    self.link(from, file, &format!("{who}.{slot}"));
                }
            }
        };
        actor(rules, "hero");
        for (i, wave) in array(&rules["waves"]).iter().enumerate() {
            actor(wave, &format!("waves[{i}]"));
        }
    }

    pub(super) fn relationships(&mut self, lib: &Library) {
        self.link(FILE, ENTRY, "entry");
        let mut scripts = BTreeSet::new();
        if let Some(doc) = self.json(lib, ENTRY, 2 * 1024 * 1024) {
            let game = &doc["game"];
            if let Some(script) = game["script"].as_str() {
                self.link(ENTRY, script, "script");
                if script == SCRIPT {
                    scripts.insert(script.to_owned());
                }
            }
            if let Some(map) = doc["art"].as_object() {
                for (role, file) in map {
                    if let Some(path) = file.as_str() {
                        self.link(ENTRY, path, &format!("art.{role}"));
                        if self.files.get(path).is_some_and(|r| r.kind == Kind::Image) {
                            self.register(Kind::Image, role, path);
                        }
                    }
                }
            }
            self.battle(ENTRY, &game["rules"]);
            for name in [battle::DRAFT, battle::LIVE] {
                if let Some(row) = self.files.get(name)
                    && doc["superseded"][name].as_str() != Some(row.revision.as_str())
                    && let Some(data) = self.json(lib, name, 100000)
                {
                    self.link(ENTRY, name, "battle");
                    self.battle(name, &data);
                }
            }
        }
        for name in ["web.json", "survival.json"] {
            if self.files.contains_key(name) {
                self.link(FILE, name, "runtime");
            }
        }
        for path in self.files.keys().cloned().collect::<Vec<_>>() {
            let Some((dir, name)) = path.split_once('/') else { continue };
            if name.contains('/') {
                continue;
            }
            let Some((stem, ext)) = name.rsplit_once('.') else { continue };
            let kind = match (dir, ext.to_ascii_lowercase().as_str()) {
                ("textures", "jpg" | "jpeg" | "png" | "webp") => Kind::Image,
                ("models", "glb") => Kind::Model,
                ("audio", "mp3" | "m4a" | "wav" | "ogg") => Kind::Audio,
                _ => continue,
            };
            self.register(kind, stem, &path);
        }
        if let Some(config) = self.json(lib, "web.json", 64 * 1024) {
            let mut packs = vec![];
            for (key, dir) in [("scripts", "web"), ("content", "content")] {
                for name in array(&config[key]).iter().filter_map(Value::as_str) {
                    let path = format!("{dir}/{name}");
                    self.link("web.json", &path, key);
                }
            }
            for (slot, kind) in [("images", Kind::Image), ("models", Kind::Model)] {
                for name in array(&config["preload"][slot]).iter().filter_map(Value::as_str) {
                    if let Some(path) = self.aliases.get(&(kind, name.into())).cloned() {
                        self.link("web.json", &path, &format!("preload.{slot}"));
                    } else {
                        self.report("error", "preload", "web.json", format!("{slot}.{name}"));
                    }
                }
            }
            // Validation answers whether the whole game can run. A broken
            // dependency should not erase links between unaffected sources.
            if let Err(e) = crate::portable::has_content(lib) {
                let message = format!("{e:#}");
                if !self
                    .issues
                    .iter()
                    .any(|i| i.file == "web.json" && i.code == "missing" && message.contains(&i.detail))
                {
                    self.report("error", "invalid", "web.json", message);
                }
            }
            scripts.extend(self.available(&config["scripts"], "web", Kind::Script, 128, 8 * 1024 * 1024));
            for path in self.available(&config["content"], "content", Kind::Content, 64, 2 * 1024 * 1024) {
                if let Some(pack) = self.json(lib, &path, 2 * 1024 * 1024) {
                    packs.push((path, pack));
                }
            }
            self.packs(&packs);
        }
        for path in scripts {
            if let Some(data) = self.data(lib, &path, 8 * 1024 * 1024) {
                self.script(&path, &data);
            }
        }
    }

    fn available(
        &self,
        names: &Value,
        dir: &str,
        kind: Kind,
        count: usize,
        mut budget: u64,
    ) -> BTreeSet<String> {
        let mut available = BTreeSet::new();
        for name in array(names).iter().take(count).filter_map(Value::as_str) {
            let path = format!("{dir}/{name}");
            if let Some(file) = self.files.get(&path)
                && file.kind == kind
                && file.bytes <= budget
                && available.insert(path)
            {
                budget -= file.bytes;
            }
        }
        available
    }

    fn packs(&mut self, packs: &[(String, Value)]) {
        let mut ids = BTreeMap::new();
        for (path, pack) in packs {
            for table in ["maps", "enemies", "rewards", "npcs", "weapons"] {
                for row in array(&pack[table]) {
                    if let Some(id) = row["id"].as_str() {
                        ids.insert((table, id), path);
                    }
                }
            }
        }
        for (path, pack) in packs {
            let mut find = |table: &str, field: &Value| {
                if let Some(id) = field.as_str()
                    && let Some(other) = ids.get(&(table, id))
                {
                    self.link(path, other, &format!("{table}.{id}"));
                }
            };
            for map in array(&pack["maps"]) {
                for point in array(&map["points"]) {
                    match point["kind"].as_str() {
                        Some("portal") => find("maps", &point["target"]),
                        Some("enemy") => find("enemies", &point["ref"]),
                        Some("loot") => find("rewards", &point["ref"]),
                        Some("npc") => find("npcs", &point["ref"]),
                        _ => (),
                    }
                }
            }
            for row in array(&pack["enemies"]) {
                find("rewards", &row["reward"]);
            }
            for row in array(&pack["rewards"]) {
                find("weapons", &row["weapon"]);
            }
        }
    }

    // Best effort for literal SDK calls only. Never count an unobserved file
    // as safe to delete: variable references, aliases and generated JS exist.
    fn script(&mut self, from: &str, code: &[u8]) {
        let mut i = 0;
        let mut dynamic = false;
        while i < code.len() {
            let tail = &code[i..];
            if tail.starts_with(b"//") {
                i += tail.iter().position(|b| *b == b'\n').unwrap_or(tail.len());
                continue;
            }
            if tail.starts_with(b"/*") {
                i += tail.windows(2).position(|w| w == b"*/").map_or(tail.len(), |n| n + 2);
                continue;
            }
            if matches!(code[i], b'\'' | b'"' | 96) {
                let quote = code[i];
                i += 1;
                while let Some(&ch) = code.get(i) {
                    i += 1;
                    if ch == quote {
                        break;
                    }
                    if ch == b'\\' {
                        i += 1;
                    }
                }
                continue;
            }
            i += 1;
            if !tail.starts_with(b"g.")
                || (i > 1 && (code[i - 2].is_ascii_alphanumeric() || b"._$".contains(&code[i - 2])))
            {
                continue;
            }
            let Some((method, kind)) = [
                ("sprite(", Kind::Image),
                ("imageReady(", Kind::Image),
                ("model(", Kind::Model),
                ("modelReady(", Kind::Model),
                ("bgm(", Kind::Audio),
                ("sfx(", Kind::Audio),
            ]
            .into_iter()
            .find(|(method, _)| tail[2..].starts_with(method.as_bytes())) else {
                continue;
            };
            let arg = tail[2 + method.len()..].trim_ascii_start();
            if method == "bgm(" && arg.first() == Some(&b')') {
                continue;
            }
            if let Some(&quote @ (b'\'' | b'"')) = arg.first()
                && let Some(end) = arg[1..].iter().take(255).position(|&b| b == quote)
                && !arg[1..1 + end].contains(&b'\\')
                && matches!(arg[end + 2..].trim_ascii_start().first(), Some(b',' | b')'))
                && let Ok(name) = std::str::from_utf8(&arg[1..1 + end])
            {
                if name.is_empty() {
                    continue;
                }
                if let Some(path) = self.aliases.get(&(kind, name.into())).cloned() {
                    self.link(from, &path, method.trim_end_matches('('));
                } else if !(matches!(method, "modelReady(" | "imageReady(")
                    || (method == "sfx(" && crate::audio::builtin(name)))
                {
                    self.report("info", "unresolvedLiteral", from, name);
                }
            } else {
                dynamic = true;
            }
        }
        if dynamic {
            self.report("info", "dynamic", from, "");
        }
    }
}

fn array(value: &Value) -> &[Value] {
    value.as_array().map(Vec::as_slice).unwrap_or_default()
}
