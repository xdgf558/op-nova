//! Local-only retrieval. A development brief is the only input to the search.
//! Use the scanner's eligible paths, never open a path from a prompt or an import.
use super::{change::Base, scan::Item};
use crate::i18n::tr;
use anyhow::{Result, ensure};
use std::collections::{BTreeMap, BTreeSet};

pub const MAX_FILES: usize = 8;
pub const MAX_BYTES: usize = 512 * 1024;
const SCAN_FILES: usize = 512;
const SCAN_BYTES: usize = 16 * 1024 * 1024;

#[derive(Clone)]
enum Reason {
    Named,
    Path,
    Content(String),
    Import(String),
    Manual,
}
#[derive(Clone)]
pub struct Choice {
    pub edit: bool,
    reason: Reason,
}
impl Choice {
    pub fn reason(&self) -> String {
        match &self.reason {
            Reason::Named => tr("需求中点名", "Named in request").into(),
            Reason::Path => tr("文件路径匹配", "Matching path").into(),
            Reason::Content(word) => tr_format!("代码含「{word}」", "Code contains “{word}”"),
            Reason::Import(name) => tr_format!("{name} 直接引用", "Imported by {name}"),
            Reason::Manual => tr("手动选择", "Selected manually").into(),
        }
    }
}
#[derive(Default, Clone)]
pub struct Scope {
    pub choices: BTreeMap<String, Choice>,
    pub partial: bool,
    pub skipped: usize,
}
impl Scope {
    pub fn editable(&self, key: &str) -> bool {
        self.choices.get(key).is_some_and(|c| c.edit)
    }
    pub fn can_edit(&self) -> bool {
        self.choices.values().any(|c| c.edit)
    }
    pub fn paths(&self, edit: bool) -> Vec<&str> {
        self.choices.iter().filter_map(|(p, c)| (c.edit == edit).then_some(p.as_str())).collect()
    }
    pub fn toggle(&mut self, path: &str, edit: bool) -> Result<()> {
        if self.choices.get(path).is_some_and(|c| c.edit == edit) {
            self.choices.remove(path);
        } else {
            ensure!(
                self.choices.contains_key(path) || self.choices.len() < MAX_FILES,
                tr("最多选择 8 份文件", "Select up to 8 files")
            );
            self.choices.insert(path.into(), Choice { edit, reason: Reason::Manual });
        }
        Ok(())
    }
}

// Keep the same no-edit vocabulary for inspection, both sides of a
// filename, recommendations and the last permission check before consent.
pub(super) const NO_EDIT: &[&str] = &[
    "不要修改",
    "不要改",
    "不要动",
    "别改",
    "别动",
    "不改",
    "禁止修改",
    "不允许修改",
    "do not modify",
    "do not edit",
    "do not change",
    "don't change",
    "don't edit",
    "don't modify",
    "don’t change",
    "don’t edit",
    "don’t modify",
];
fn reference_terms() -> impl Iterator<Item = &'static str> {
    NO_EDIT.iter().copied().chain([
        "仅作只读参考",
        "只读参考",
        "只读",
        "仅供参考",
        "参考",
        "read-only reference",
        "read only reference",
        "read-only",
        "read only",
        "reference",
    ])
}

fn trim_clause(clause: &str) -> &str {
    clause.trim_end_matches([' ', '.', '!', '！']).trim_matches(|c: char| {
        c.is_whitespace()
            || matches!(
                c,
                ':' | '：' | '"' | '\u{60}' | '\'' | '“' | '”' | '(' | ')' | '（' | '）' | '!' | '！'
            )
    })
}

// Only continued development can distinguish an explicit reference to an
// indexed file from a request to inspect the whole project locally.
fn reference_clause(clause: &str) -> Option<&str> {
    let clause = trim_clause(clause);
    for role in reference_terms() {
        if let Some(name) = clause.strip_prefix(role).or_else(|| clause.strip_suffix(role)) {
            let name = trim_clause(name);
            if super::scan::allowed(name) {
                return Some(name);
            }
        }
    }
    None
}
fn declaration_matches(name: &str, path: &str) -> bool {
    path == name || path.rsplit('/').next() == Some(name)
}
fn clauses(brief: &str) -> impl Iterator<Item = &str> {
    brief.split(['，', '。', ',', ';', '；', '\n'])
}
fn general_request(brief: &str, is_reference: impl Fn(&str) -> bool) -> bool {
    if !super::inspection(brief) {
        return false;
    }
    let lower = brief.to_lowercase();
    let mut rest = vec![];
    let mut scoped = false;
    for part in clauses(&lower) {
        if reference_clause(part).is_some_and(&is_reference) { scoped = true } else { rest.push(part) }
    }
    let rest = rest.join(" ");
    !scoped
        || super::inspection(&rest)
        || ![
            "修复",
            "修改",
            "增加",
            "调整",
            "新增",
            "添加",
            "完善",
            "优化",
            "fix ",
            "change ",
            "add ",
            "update ",
            "implement ",
            "modify ",
            "edit ",
        ]
        .iter()
        .any(|v| rest.contains(v))
}
pub fn local_only(brief: &str, items: &[Item]) -> bool {
    general_request(brief, |name| {
        items.iter().any(|item| declaration_matches(name, &item.path.to_lowercase()))
    })
}
impl Scope {
    pub(super) fn local_only(&self, brief: &str) -> bool {
        general_request(brief, |name| {
            let mut matched = false;
            for (path, choice) in &self.choices {
                if declaration_matches(name, &path.to_lowercase()) {
                    if choice.edit {
                        return false;
                    }
                    matched = true;
                }
            }
            matched
        })
    }
}

// Each group can contribute only once. A repeated word in a large file
// should not outrank a component with a directly matching name.
const TERMS: &[&[&str]] = &[
    &["背包", "物品栏", "库存", "inventory", "backpack", "bag"],
    &["道具", "物品", "item", "items"],
    &["装备", "武器", "equipment", "equip", "weapon"],
    &["战斗", "战场", "battle", "combat"],
    &["伤害", "攻击", "damage", "attack"],
    &["血量", "生命值", "血条", "health", "hitpoints", "hp"],
    &["敌人", "怪物", "敌军", "enemy", "enemies", "monster"],
    &["玩家", "主角", "player", "hero"],
    &["角色", "武将", "character", "general"],
    &["技能", "招式", "skill", "ability"],
    &["冷却", "cooldown"],
    &["移动", "行走", "movement", "move", "walk"],
    &["速度", "移速", "speed", "velocity"],
    &["跳跃", "二段跳", "jump"],
    &["任务", "委托", "quest", "mission", "task"],
    &["对话", "剧情", "dialogue", "dialog", "story"],
    &["地图", "地形", "map", "terrain"],
    &["关卡", "副本", "level", "stage", "dungeon"],
    &["商店", "商铺", "商城", "shop", "storefront"],
    &["存档", "保存进度", "save", "persistence"],
    &["读档", "加载进度", "loadgame", "restore"],
    &["登录", "登陆", "login", "signin"],
    &["网络", "联网", "联机", "network", "multiplayer", "socket"],
    &["镜头", "摄像机", "相机", "camera"],
    &["音乐", "配乐", "music", "bgm"],
    &["音效", "声音", "音频", "sound", "audio", "sfx"],
    &["动画", "动作", "animation", "animate"],
    &["按键", "键盘", "摇杆", "输入", "input", "keyboard", "joystick"],
    &["字体", "字号", "font", "typography"],
    &["布局", "排版", "layout"],
    &["按钮", "button"],
    &["菜单", "menu"],
    &["暂停", "pause"],
    &["设置", "选项", "settings", "options"],
    &["界面", "面板", "panel", "hud", "ui"],
    &["排序", "sort"],
    &["分页", "翻页", "pagination", "pager"],
    &["奖励", "掉落", "reward", "loot"],
    &["金钱", "金币", "gold", "coin"],
    &["抽卡", "招募", "gacha", "recruit"],
    &["阵容", "布阵", "formation", "lineup"],
    &["建筑", "城池", "building", "city"],
    &["兵种", "士兵", "troop", "soldier"],
    &["回合", "turn", "round"],
    &["排行榜", "排名", "leaderboard", "ranking"],
    &["锻造", "合成", "craft", "forge"],
    &["升级", "经验", "levelup", "experience", "xp"],
];
fn hit(text: &str, word: &str) -> bool {
    if word.is_ascii() && word.len() <= 3 {
        return text.split(|c: char| !c.is_ascii_alphanumeric()).any(|s| s == word);
    }
    text.contains(word)
}
struct Query<'a> {
    groups: Vec<&'static [&'static str]>,
    words: BTreeSet<&'a str>,
    brief: &'a str,
}
impl<'a> Query<'a> {
    fn new(brief: &'a str) -> Self {
        let groups = TERMS.iter().copied().filter(|g| g.iter().any(|w| hit(brief, w))).take(12).collect();
        let ignore = "play main assets scripts index html typescript javascript change from with into should need this that game update make when only files file please implement support show other read modify reference instead also more code existing increase decrease without using about after before want their help allow keep project";
        let mut words: BTreeSet<_> = brief
            .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
            .filter(|w| {
                w.len() >= 4
                    && w.len() <= 64
                    && !ignore.split_whitespace().any(|v| v == *w)
                    && !TERMS.iter().any(|g| g.contains(w))
            })
            .take(16)
            .collect();
        for quoted in
            brief.split(['"', '\u{201c}', '\u{201d}', '「', '」', '\u{60}']).skip(1).step_by(2).take(4)
        {
            if (2..=32).contains(&quoted.chars().count()) && !quoted.contains(['\r', '\n']) {
                words.insert(quoted);
            }
        }
        Self { groups, words, brief }
    }
    fn matches<'b>(&'b self, text: &str) -> impl Iterator<Item = &'b str> {
        let mut hits = vec![];
        for group in &self.groups {
            if let Some(word) = group.iter().find(|w| hit(text, w)) {
                hits.push(*word);
            }
        }
        for &word in &self.words {
            if text.contains(word) {
                hits.push(word)
            }
        }
        hits.into_iter()
    }

    fn rank(&self, path: &str) -> Option<(usize, bool, bool)> {
        let leaf = path.rsplit('/').next().unwrap();
        let (folder, _) = path.rsplit_once('/').unwrap_or(("", ""));
        let name = leaf.rsplit_once('.').map_or(leaf, |(stem, _)| stem);
        let Intent { exact, read, elsewhere } = intent(self.brief, path)?;
        if elsewhere && !exact {
            return None;
        }
        let literal = !name.is_ascii() && name.chars().count() >= 2 && self.brief.contains(name);
        let score = usize::from(exact) * 1000
            + usize::from(literal) * 40
            + self.matches(name).count() * 35
            + self.matches(folder).count() * 15;
        Some((score, read, exact))
    }
}
#[derive(Default)]
struct Intent {
    exact: bool,
    read: bool,
    elsewhere: bool,
}

// None means the user explicitly excluded this file. A name mentioned in
// another folder suppresses automatic matches, without blocking manual ones.
fn intent(brief: &str, path: &str) -> Option<Intent> {
    let leaf = path.rsplit('/').next().unwrap();
    let name = leaf.rsplit_once('.').map_or(leaf, |(stem, _)| stem);
    let mut rule = Intent::default();
    for clause in clauses(brief) {
        let local = mentions(clause, path) || mentions(clause, leaf);
        if local
            && [
                "不要上传",
                "不要发送",
                "排除",
                "不要读取",
                "不要读",
                "别发",
                "exclude",
                "don't send",
                "do not send",
                "do not read",
                "don't read",
                "do not upload",
                "don't upload",
                "don’t read",
                "don’t send",
                "don’t upload",
            ]
            .iter()
            .any(|k| clause.contains(k))
        {
            return None;
        }
        if reference_clause(clause).is_some_and(|name| declaration_matches(name, path)) {
            rule.exact = true;
            rule.read = true;
            continue;
        }
        rule.exact |= local;
        rule.elsewhere |= !local && clause.contains(leaf);
        if local && reference_terms().any(|v| trim_clause(clause).ends_with(v)) {
            rule.read = true;
        }
        if let Some((before, after)) = reference_terms()
            .filter_map(|key| clause.split_once(key))
            .min_by_key(|(b, _)| b.len())
            .filter(|(_, after)| !after.is_empty())
        {
            let direct = mentions(before, path) || mentions(before, leaf);
            let topic =
                TERMS.iter().any(|g| g.iter().any(|w| hit(after, w)) && g.iter().any(|w| hit(name, w)));
            rule.read |= !direct && (local || topic);
        }
    }
    Some(rule)
}

pub(super) fn check_access(brief: &str, path: &str, edit: bool) -> Result<()> {
    let rule = intent(&brief.to_lowercase(), &path.to_lowercase());
    ensure!(
        rule.is_some(),
        tr_format!("需求已排除 {path}，请先调整需求", "Request excludes {path}. Edit the request first.")
    );
    ensure!(
        !edit || !rule.is_some_and(|r| r.read),
        tr_format!(
            "需求指定 {path} 只读，请先调整需求",
            "Request marks {path} read-only. Edit the request first."
        )
    );
    Ok(())
}

fn mentions(clause: &str, path: &str) -> bool {
    let boundary = |c: char| !c.is_ascii_alphanumeric() && !matches!(c, '_' | '-' | '.' | '/' | '\\');
    clause.match_indices(path).any(|(i, _)| {
        let end = &clause[i + path.len()..];
        clause[..i].chars().next_back().is_none_or(boundary)
            && (end == "." || end.chars().next().is_none_or(boundary))
    })
}

struct Candidate {
    path: String,
    text: String,
    score: usize,
    reference: bool,
    exact: bool,
    reason: Reason,
}

// Recognize simple quoted local imports and web script / stylesheet links.
// Do not open or resolve arbitrary paths on disk. Match only indexed files.
fn imports(file: &Candidate) -> BTreeSet<String> {
    let mut paths = BTreeSet::new();
    for line in file.text.lines().take(4000) {
        for (i, ch) in line.match_indices(['\'', '"']) {
            let prefix = line[..i].trim_end();
            if !["from", "import", "require(", "import(", "src=", "href=", "#include", "preload("]
                .iter()
                .any(|key| prefix.ends_with(key))
            {
                continue;
            }
            let Some((value, _)) = line[i + 1..].split_once(ch) else { continue };
            if value.len() > 300 || value.contains([':', '\\']) || value.starts_with('/') {
                continue;
            }
            let mut parts = file.path.split('/').collect::<Vec<_>>();
            parts.pop();
            let mut inside = true;
            for part in value.split('/') {
                match part {
                    "" | "." => (),
                    ".." => {
                        if parts.pop().is_none() {
                            inside = false;
                            break;
                        }
                    }
                    _ => parts.push(part),
                }
            }
            if inside && !parts.is_empty() {
                let rel = parts.join("/");
                if !parts.last().unwrap().contains('.') {
                    for ext in ["ts", "js", "tsx", "jsx"] {
                        paths.insert(format!("{rel}.{ext}"));
                    }
                } else {
                    paths.insert(rel);
                }
            }
            if paths.len() >= 64 {
                return paths;
            }
        }
    }
    paths
}

pub fn recommend(base: &Base, items: &[Item], brief: &str, partial: bool) -> Result<Scope> {
    base.check()?;
    ensure!(!brief.trim().is_empty() && !local_only(brief, items), "Expected a development request");
    let lower = brief.to_lowercase();
    let query = Query::new(&lower);
    let mut order = items
        .iter()
        .filter_map(|item| {
            let path = item.path.to_lowercase();
            let (score, read, exact) = query.rank(&path)?;
            Some((item, score, read, exact))
        })
        .collect::<Vec<_>>();
    order.sort_by_key(|(_, score, ..)| std::cmp::Reverse(*score));
    let mut scope = Scope { partial, ..Scope::default() };
    let mut pool = vec![];
    let mut scanned = 0;
    for (i, (item, name_score, read, exact)) in order.into_iter().enumerate() {
        if i >= SCAN_FILES || scanned >= SCAN_BYTES {
            scope.partial = true;
            break;
        }
        if item.bytes as usize > SCAN_BYTES - scanned {
            scope.partial = true;
            continue;
        }
        let path = &item.path;
        if path.to_ascii_lowercase().ends_with(".md") && !exact {
            continue;
        }
        scanned += item.bytes as usize;
        let Ok(text) = base.source(path) else {
            scope.skipped += 1;
            continue;
        };
        scanned += text.len().saturating_sub(item.bytes as usize);
        if scanned > SCAN_BYTES {
            scope.partial = true;
            break;
        }
        let normalized = text.to_lowercase();
        let mut matched = query.matches(&normalized);
        let keyword = matched.next().unwrap_or_default();
        let hits = (!keyword.is_empty()) as usize + matched.take(5).count();
        let is_test = path.split('/').any(|s| matches!(s, "tests" | "test" | "spec"))
            || path.contains(".test.")
            || path.contains(".spec.");
        let reference = read || (!exact && (is_test || path.ends_with(".md")));
        let reason = if exact {
            Reason::Named
        } else if name_score > 0 {
            Reason::Path
        } else {
            Reason::Content(keyword.into())
        };
        pool.push(Candidate {
            path: path.clone(),
            text,
            score: name_score + hits * 5,
            reference,
            exact,
            reason,
        });
    }
    base.check()?;
    pool.sort_by(|a, b| b.score.cmp(&a.score).then(a.path.cmp(&b.path)));
    let mut used = 0;
    let mut import_paths = BTreeMap::new();
    let targeted = pool.iter().any(|f| f.exact && !f.reference);
    let best = pool.iter().find(|f| !f.reference).map_or(0, |f| f.score);
    for file in &pool {
        if file.reference || file.score == 0 || (!file.exact && (targeted || file.score * 2 < best)) {
            continue;
        }
        if scope.choices.len() >= 3 && !file.exact {
            scope.partial = true;
            break;
        }
        if scope.choices.len() == MAX_FILES || used + file.text.len() > MAX_BYTES {
            scope.partial = true;
            continue;
        }
        used += file.text.len();
        scope.choices.insert(file.path.clone(), Choice { edit: true, reason: file.reason.clone() });
        for imported in imports(file) {
            import_paths.entry(imported).or_insert_with(|| file.path.clone());
        }
    }
    if scope.can_edit() {
        pool.sort_by_key(|file| (!file.exact, !import_paths.contains_key(&file.path)));
        for file in &pool {
            if scope.choices.contains_key(&file.path) {
                continue;
            }
            let linked = import_paths.contains_key(&file.path);
            if !linked
                && !file.exact
                && (targeted || file.score == 0 || (!file.reference && file.score < 10))
            {
                continue;
            }
            if scope.choices.len() == MAX_FILES
                || scope.paths(false).len() >= 3
                || used + file.text.len() > MAX_BYTES
            {
                scope.partial = true;
                continue;
            }
            used += file.text.len();
            let reason = import_paths
                .get(&file.path)
                .map_or_else(|| file.reason.clone(), |p| Reason::Import(p.clone()));
            scope.choices.insert(file.path.clone(), Choice { edit: false, reason });
        }
    }
    Ok(scope)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restrictions_apply_on_either_side_of_a_path() {
        for term in reference_terms() {
            for clause in [format!("{term} play/physics.js"), format!("play/physics.js ({term}).")] {
                let brief = format!("fix play/game.js, {clause}");
                let q = Query::new(&brief);
                assert!(q.rank("play/physics.js").is_some_and(|(_, read, named)| read && named), "{brief}");
                assert!(check_access(&brief, "play/physics.js", true).is_err(), "{brief}");
                assert!(check_access(&brief, "play/physics.js", false).is_ok(), "{brief}");
                assert!(check_access(&brief, "play/game.js", true).is_ok(), "{brief}");
            }
        }
    }

    #[test]
    fn explicit_folder_disambiguates_same_filename() {
        let q = Query::new("修改 play/game.js，参考 play/combat.js，不要上传 play/music.js");
        assert!(q.rank("play/game.js").is_some_and(|(_, read, exact)| exact && !read));
        assert!(q.rank("archive/game.js").is_none());
        assert!(q.rank("game.js").is_none());
        assert!(q.rank("play/combat.js").is_some_and(|(_, read, exact)| exact && read));
        assert!(q.rank("play/music.js").is_none());
    }

    #[test]
    fn recommendation_limits_survive_manual_changes() -> Result<()> {
        let mut scope = Scope::default();
        for i in 0..MAX_FILES {
            scope.toggle(&format!("level{i}.ts"), false)?;
        }
        assert!(!scope.can_edit());
        assert!(scope.toggle("extra.ts", true).is_err());
        scope.toggle("level2.ts", true)?;
        assert_eq!(scope.paths(true), ["level2.ts"]);
        assert_eq!(scope.paths(false).len(), MAX_FILES - 1);
        scope.toggle("level2.ts", true)?;
        assert!(!scope.can_edit());
        Ok(())
    }
}
