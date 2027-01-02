//! Local routing only. Never send a directory of other rules to a provider.
use super::Rule;
use std::collections::BTreeSet;

#[derive(Clone, Copy)]
pub enum Task<'a> {
    Model,
    Image,
    Battle,
    Game(&'a str),
    Brief,
}
impl<'a> Task<'a> {
    pub fn generation(kind: usize, preference: &'a str) -> Self {
        match kind {
            1 => Self::Image,
            2 => Self::Model,
            3 => Self::Battle,
            4 => Self::Game(preference),
            _ => Self::Brief,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Topic {
    Model,
    Animation,
    Art,
    Interface,
    Audio,
    Battle,
    Game,
    Story,
    Network,
    Save,
    Motion,
    Inventory,
    Levels,
    Economy,
    Performance,
    Code,
}
use Topic::*;

const VOCABULARY: &[(Topic, &[&str])] = &[
    (
        Model,
        &[
            "建模",
            "三维模型",
            "模型制作",
            "模型规范",
            "模型要求",
            "角色模型",
            "模型设计",
            "三角面",
            "面片",
            "3d model",
            "3d models",
            "3d asset",
            "3d assets",
            "polygonal",
            "lowpoly",
            "geometry",
            "sculpting",
            "skeleton",
            "retopology",
            "shader",
            "模型导出",
            "3d模型",
            "3d 模型",
            "3d 资产",
            "3d资产",
            "模型面数",
            "网格",
            "拓扑",
            "多边形",
            "面数",
            "低模",
            "高模",
            "材质",
            "法线",
            "贴图",
            "骨骼",
            "蒙皮",
            "绑骨",
            "骨架",
            "blender",
            "mesh",
            "meshes",
            "polygon",
            "polygons",
            "topology",
            "glb",
            "gltf",
            "fbx",
            "uv",
            "pbr",
            "modeling",
            "modelling",
            "rig",
            "rigging",
            "skinning",
            "low poly",
            "low-poly",
            "material",
            "materials",
            "texture",
            "textures",
        ],
    ),
    (
        Animation,
        &[
            "动画",
            "关键帧",
            "动作捕捉",
            "待机动作",
            "animation",
            "animations",
            "animate",
            "keyframes",
            "mocap",
        ],
    ),
    (
        Art,
        &[
            "图片",
            "生图",
            "图像",
            "插画",
            "原画",
            "立绘",
            "精灵图",
            "像素画",
            "图标",
            "绘制",
            "绘画",
            "画风",
            "透明背景",
            "image",
            "images",
            "artwork",
            "portrait",
            "illustration",
            "sprites",
            "sprite",
            "icon",
            "icons",
            "pixel art",
        ],
    ),
    (
        Interface,
        &[
            "界面",
            "菜单",
            "面板",
            "按钮",
            "分页",
            "翻页",
            "滚动",
            "横竖屏",
            "排版",
            "布局",
            "字号",
            "字体",
            "弹窗",
            "控件",
            "交互",
            "ui",
            "ux",
            "hud",
            "interface",
            "menu",
            "menus",
            "pagination",
            "scroll",
            "layout",
            "panel",
            "panels",
            "button",
            "buttons",
            "typography",
            "font",
        ],
    ),
    (
        Audio,
        &[
            "音效",
            "音频",
            "声音",
            "音乐",
            "配乐",
            "配音",
            "混音",
            "音量",
            "audio",
            "sound",
            "sounds",
            "music",
            "sfx",
            "bgm",
            "soundtrack",
        ],
    ),
    (
        Battle,
        &[
            "战斗",
            "攻击",
            "伤害",
            "生命值",
            "血量",
            "技能",
            "冷却",
            "数值平衡",
            "平衡性",
            "回合制",
            "战场",
            "combat",
            "battle",
            "damage",
            "attack",
            "health",
            "hp",
            "cooldown",
            "skill",
            "skills",
            "balance",
            "balancing",
        ],
    ),
    (
        Game,
        &["游戏设计", "游戏策划", "玩法", "核心循环", "胜负条件", "game design", "gameplay", "core loop"],
    ),
    (
        Story,
        &[
            "剧情",
            "剧本",
            "世界观",
            "对白",
            "对话",
            "台词",
            "叙事",
            "文案",
            "story",
            "dialogue",
            "dialog",
            "narrative",
            "lore",
        ],
    ),
    (
        Network,
        &[
            "联网",
            "联机",
            "网络",
            "服务器",
            "多人同步",
            "服务端",
            "登录",
            "network",
            "multiplayer",
            "server",
            "networking",
            "login",
            "socket",
        ],
    ),
    (Save, &["存档", "读档", "保存进度", "持久化", "存盘", "save", "saves", "persistence", "checkpoint"]),
    (
        Motion,
        &[
            "移动", "移速", "速度", "操控", "按键", "键盘", "跳跃", "摇杆", "手柄", "镜头", "相机",
            "movement", "speed", "input", "keyboard", "camera", "joystick", "controls", "jump",
        ],
    ),
    (Inventory, &["背包", "物品栏", "库存", "道具", "装备栏", "inventory", "backpack", "items"]),
    (Levels, &["地图", "关卡", "地形", "副本", "map", "levels", "level design", "terrain", "dungeon"]),
    (
        Economy,
        &[
            "经济系统",
            "商店",
            "商城",
            "金币",
            "货币",
            "抽卡",
            "付费",
            "economy",
            "shop",
            "coins",
            "currency",
            "gacha",
        ],
    ),
    (Performance, &["性能", "内存", "帧率", "卡顿", "performance", "fps", "memory"]),
    (
        Code,
        &[
            "代码规范",
            "代码风格",
            "编码规范",
            "单元测试",
            "重构",
            "coding standards",
            "unit tests",
            "refactor",
        ],
    ),
];

// In particular, "ui" must not match "build" and "rig" must not match "trigger".
fn mentions(text: &str, term: &str) -> bool {
    if !term.is_ascii() {
        return text.contains(term);
    }
    text.match_indices(term).any(|(start, _)| {
        !text[..start].ends_with(|c: char| c.is_ascii_alphanumeric())
            && !text[start + term.len()..].starts_with(|c: char| c.is_ascii_alphanumeric())
    })
}

fn add_dimension(topics: &mut BTreeSet<Topic>, text: &str) {
    if mentions(text, "3d") || text.contains("三维") {
        topics.insert(Model);
    }
    if mentions(text, "2d") || text.contains("二维") {
        topics.insert(Art);
    }
}

fn topics(text: &str) -> BTreeSet<Topic> {
    let mut found: BTreeSet<_> = VOCABULARY
        .iter()
        .filter_map(|(topic, words)| words.iter().any(|w| mentions(text, w)).then_some(*topic))
        .collect();
    // "3D 游戏的菜单" describes the game, not a request to model anything.
    if found.iter().all(|t| *t == Game) {
        add_dimension(&mut found, text);
    }
    found
}

fn request_text(text: &str) -> String {
    let text = text.to_lowercase();
    let exclusions = [
        "不要动",
        "不要改",
        "不要调整",
        "不要涉及",
        "别改",
        "不用修改",
        "不动",
        "不要加",
        "不做",
        "不修改",
        "不用改",
        "不需要",
        "不要做",
        "无需",
        "不涉及",
        "不改",
        "不要生成",
        "without ",
        "except ",
        "do not change",
        "don't change",
    ];
    text.split(['，', ',', '。', '；', ';', '\n'])
        .map(|part| {
            let end = exclusions.iter().filter_map(|term| part.find(term)).min().unwrap_or(part.len());
            &part[..end]
        })
        .collect::<Vec<_>>()
        .join(" ")
}

// Use specific shared words for project terminology outside the fixed vocabulary.
fn keywords(text: &str) -> BTreeSet<String> {
    const IGNORE: &str = "about apply create change develop existing first should design game games implement improve make model please project requirements rules that their these this update using with build";
    let mut terms = BTreeSet::new();
    for word in text.split(|c: char| !c.is_ascii_alphanumeric()) {
        if (4..=48).contains(&word.len()) && !IGNORE.split_whitespace().any(|w| w == word) {
            terms.insert(word.to_owned());
        }
    }
    for word in text.split(|c| !('\u{3400}'..='\u{9fff}').contains(&c)) {
        let chars: Vec<_> = word.chars().collect();
        for chunk in chars.windows(3) {
            let term: String = chunk.iter().collect();
            if ![
                "所有项",
                "有项目",
                "帮我把",
                "帮我做",
                "的要求",
                "的设计",
                "的游戏",
                "个游戏",
                "一个新",
                "做一个",
                "设计要",
                "计要求",
                "开发要",
                "发要求",
            ]
            .contains(&term.as_str())
            {
                terms.insert(term);
            }
        }
    }
    terms
}

pub(super) fn select(rules: &[Rule], task: Task<'_>, prompt: &str) -> Vec<usize> {
    if rules.is_empty() {
        return Vec::new();
    }
    let request = request_text(prompt);
    let mut wanted = topics(&request);
    // The actual output type wins over incidental subjects such as a warrior
    // for an inventory screen. Do not match against project files or templates.
    match task {
        Task::Model => {
            wanted.retain(|t| *t == Animation);
            wanted.insert(Model);
        }
        Task::Image => {
            wanted.retain(|t| *t == Interface);
            wanted.insert(Art);
        }
        Task::Battle => {
            wanted.clear();
            wanted.insert(Battle);
        }
        Task::Game(preference) => {
            wanted.insert(Game);
            match preference {
                "3D" => {
                    wanted.insert(Model);
                }
                "2D" => {
                    wanted.insert(Art);
                }
                // A new game can specify both its dimension and gameplay in one
                // sentence. An existing game's UI-only edit stays UI-only.
                _ => add_dimension(&mut wanted, &request),
            }
        }
        Task::Brief => {}
    }
    let terms = keywords(&request);
    rules
        .iter()
        .enumerate()
        .filter_map(|(i, rule)| {
            if rule.always {
                return Some(i);
            }
            let text = rule.text.trim_start().to_lowercase();
            let heading = text.split(['\n', '：', ':']).next().unwrap_or_default();
            let mut tags = topics(heading);
            if tags.is_empty() && heading.len() != text.len() {
                tags = topics(&text);
            }
            if !tags.is_empty() {
                return (!tags.is_disjoint(&wanted)).then_some(i);
            }
            let sample: String = text.chars().take(240).collect();
            (!keywords(&sample).is_disjoint(&terms)).then_some(i)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn examples() -> Vec<Rule> {
        [
            "1,3D建模总体要求：\n为战斗场景的主角建立低模，不能把 UI 烘焙进材质。",
            "UI design\nUse fixed panels. Show 3D previews with sound.",
            "背景音乐与音效",
            "战斗数值和技能",
            "角色规范\nExport a clean mesh with UVs in GLB.",
            "像素画和立绘",
            "网络同步",
            "骨骼动画",
            "行星仪必须保留刻度",
            "存档要兼容旧版",
        ]
        .iter()
        .map(|text| Rule { text: text.to_string(), enabled: true, always: false })
        .collect()
    }

    #[test]
    fn applied_per_asset_even_when_subject_mentions_other_topics() {
        let mut rules = examples();
        assert_eq!(select(&rules, Task::Model, "给战斗界面制作一个角色"), [0, 4, 7]);
        assert_eq!(select(&rules, Task::Image, "Draw a combat character"), [5]);
        assert_eq!(select(&rules, Task::Image, "技能菜单的背景图"), [1, 5]);
        assert_eq!(select(&rules, Task::Battle, "UI and combat"), [3]);
        rules[2].always = true;
        assert_eq!(select(&rules, Task::Model, "Lunar probe"), [0, 2, 4, 7]);
    }

    #[test]
    fn language_heading_negation_and_custom_terms() {
        let rules = examples();
        assert_eq!(select(&rules, Task::Brief, "用 Blender 做个宝箱，不要改 UI"), [0, 4, 7]);
        assert_eq!(select(&rules, Task::Brief, "Update HUD without touching the 3D model"), [1]);
        assert_eq!(select(&rules, Task::Brief, "给联机菜单添加读档按钮"), [1, 6, 9]);
        assert_eq!(select(&rules, Task::Brief, "重新制作行星仪"), [8]);
        assert!(select(&rules, Task::Brief, "Build a trigger").is_empty());
        assert!(select(&rules, Task::Brief, "先处理一下").is_empty());
    }

    #[test]
    fn respects_explicit_dimension_but_auto_does_not_assume_3d() {
        let rules = examples();
        assert!(select(&rules, Task::Game("auto"), "create a game").is_empty());
        assert_eq!(select(&rules, Task::Game("auto"), "做一款 3D 战斗游戏"), [0, 3, 4, 7]);
        assert_eq!(select(&rules, Task::Game("auto"), "Make a 2D combat game"), [3, 5]);
        assert_eq!(select(&rules, Task::Brief, "改一下 3D 游戏的菜单"), [1]);
        assert_eq!(select(&rules, Task::Game("3D"), "create a game"), [0, 4, 7]);
        assert_eq!(select(&rules, Task::Game("2D"), "create a game"), [5]);
        assert_eq!(select(&rules, Task::Game("auto"), "3D 建模和界面"), [0, 1, 4, 7]);
    }
}
