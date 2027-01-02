//! Offline studio preferences. No product feed, account or project is required.
use super::{center_ui::button, guidelines_ui::Frame, *};
use crate::{
    i18n::{self, Language},
    studio::Preferences::{self, *},
};
use winit::keyboard::{Key, NamedKey};

const NEXT_PAGE: &str = "M9 5l7 7-7 7";
const HISTORY: &str = "M4 11a8 8 0 1 1 2 7M4 5v6h6M12 7v5l4 2";
const TABS: [Preferences; 3] = [General, Tools, Releases];
const VERSION: &str = env!("CARGO_PKG_VERSION");

// Replace the oldest entry when shipping. Keep the versions explicit so a
// version bump cannot silently relabel notes from the previous release.
fn releases() -> [(&'static str, &'static str, &'static str); 3] {
    [
        (
            "0.5.11",
            tr("按需读取设计要求", "Task-specific design rules"),
            tr(
                "按任务匹配要求，发送前可预览。通用要求可设为始终带上。",
                "Preview matching rules before sending. Choose Always for shared rules.",
            ),
        ),
        (
            "0.5.10",
            tr("长篇设计要求", "Long design rules"),
            tr(
                "每条最多 1 万字。保存后可在空白页继续下一条。",
                "Save up to 10,000 characters per rule. Start the next one on a blank page.",
            ),
        ),
        (
            "0.5.9",
            tr("工作站设置", "Studio settings"),
            tr(
                "在设置里切换语言、管理模型并查看最近三次更新。",
                "Choose a language, manage models and see the last three releases.",
            ),
        ),
    ]
}

pub(super) fn gear(v: &Entity<Nova>) -> Div {
    action(toolbar_icon(SLIDERS), v, "studio-settings", Nova::show_preferences)
}
fn row_box(x: f32, y: f32, w: f32, h: f32) -> Div {
    pos(x, y, w, h)
        .rounded(12.)
        .border_1()
        .border_color(c(0x383953))
        .bg(c(0x22233d))
        .items_center()
        .px(14.)
        .justify_between()
}
fn label(icon: &'static str, title: &str, hint: &str) -> Div {
    let mut title = v_flex().gap(5.).child(txt(title, 14., INK, 610));
    if !hint.is_empty() {
        title = title.child(txt(hint, 12., MUTED, 470));
    }
    row().gap(12.).child(ico(icon, 18., LILAC)).child(title)
}
impl Nova {
    pub fn show_preferences(&mut self) -> Result<()> {
        self.preferences = Some(General);
        self.status.clear();
        self.alert = false;
        self.typing = false;
        self.select_all = false;
        self.menu = None;
        self.drag = None;
        self.composing.clear();
        Ok(())
    }
    pub fn hide_preferences(&mut self) -> Result<()> {
        self.preferences = None;
        self.composing.clear();
        self.select_all = false;
        self.status.clear();
        self.alert = false;
        self.typing = self.center.as_ref().is_some_and(|c| c.form.is_some())
            || self.existing.as_ref().is_some_and(|p| p.step == crate::existing::Step::Brief && !p.busy());
        Ok(())
    }
    pub fn preferences_key(&mut self, key: &Key) -> Result<()> {
        let i = TABS.iter().position(|t| Some(*t) == self.preferences).unwrap_or(0);
        let next = match key {
            Key::Named(NamedKey::Escape) => return self.hide_preferences(),
            Key::Named(NamedKey::ArrowRight | NamedKey::Tab) => (i + 1) % TABS.len(),
            Key::Named(NamedKey::ArrowLeft) => (i + TABS.len() - 1) % TABS.len(),
            _ => return Ok(()),
        };
        self.preferences = Some(TABS[next]);
        self.status.clear();
        Ok(())
    }

    pub(super) fn preferences_screen(&self, v: &Entity<Self>, w: f32, h: f32) -> Div {
        let tab = self.preferences.unwrap();
        let editor = self.center.is_none() && self.existing.is_none();
        let (title, sub) = match tab {
            General => (
                tr("通用设置", "General settings"),
                tr("此设备上的所有项目共用", "Shared by all projects on this device."),
            ),
            Tools => (
                tr("模型与工具", "Models & tools"),
                if editor {
                    tr("管理生成任务、工具连接和日志", "Manage model tasks, tools and logs.")
                } else {
                    tr("进入编辑器后可管理模型和制作队列", "Open the editor to manage models and tasks.")
                },
            ),
            Releases => (
                tr("版本更新说明", "Release notes"),
                tr(
                    "仅保留最近 3 次更新。使用安装包手动更新。",
                    "Last 3 releases. Update with the installer.",
                ),
            ),
        };
        let version = format!("v{VERSION}");
        let mut f = Frame::new(
            (w, h),
            self.title_inset,
            title,
            sub,
            &version,
            if self.alert { &self.status } else { "" },
        );
        let width = f.inner;
        let gap = if f.small { 4. } else { 8. };
        let tab_width = if f.small { (width - 2. * gap) / 3. } else { 148. };
        let mut tabs = row().gap(gap);
        for (i, (kind, name)) in TABS
            .into_iter()
            .zip([tr("常规", "General"), tr("模型与工具", "Tools"), tr("更新说明", "Releases")])
            .enumerate()
        {
            let selected = kind == tab;
            let tab_button = chip(tab_width, 34., if selected { ACTIVE } else { BG })
                .border_color(c(if selected { LILAC } else { LINE }))
                .child(txt(name, 13., if selected { LILAC } else { MUTED }, 600));
            tabs = tabs.child(action(tab_button, v, ("prefs-tab", i), move |s| {
                s.preferences = Some(kind);
                s.status.clear();
                Ok(())
            }));
        }
        f.card = f.card.child(pos(f.pad, f.start, width, 34.).child(tabs));
        let top = f.start + if h < 510. { 42. } else { 52. };
        let available = f.height + f.start - top;
        let gap = if h < 510. { 6. } else { 10. };
        let line = ((available - 2. * gap) / 3.).min(if f.small { 135. } else { 98. });
        let y = |i: usize| top + (line + gap) * i as f32;
        match tab {
            General => {
                let show_hint = !f.small && line >= 62.;
                let choices = [
                    (
                        BOOK,
                        tr("设计总要求", "Design rules"),
                        tr("逐条管理所有项目的设计参考", "Manage shared rules for model tasks."),
                    ),
                    (
                        GLOBE,
                        tr("界面语言", "Language"),
                        tr("更改后立即生效", "Changes take effect immediately."),
                    ),
                    (
                        FOLDER,
                        tr("打开设置目录", "Open settings folder"),
                        tr(
                            "查看本机设置、生成记录和修改副本",
                            "Locate preferences, generation logs and copies.",
                        ),
                    ),
                ];
                for (i, (icon, name, hint)) in choices.into_iter().enumerate() {
                    let block = row_box(f.pad, y(i), width, line);
                    let text = label(icon, name, if show_hint { hint } else { "" });
                    if i == 1 {
                        let mut options = row().gap(5.);
                        for (index, (language, title)) in Language::OPTIONS
                            .into_iter()
                            .zip([tr("跟随系统", "System"), "中文", "English"])
                            .enumerate()
                        {
                            let selected = i18n::current() == language;
                            let opt = chip(
                                if index == 1 { 57. } else { 85. },
                                32.,
                                if selected { ACTIVE } else { BG },
                            )
                            .border_color(c(if selected { LILAC } else { LINE }))
                            .child(txt(
                                title,
                                12.,
                                if selected { LILAC } else { INK },
                                540,
                            ));
                            options = options.child(action(opt, v, ("prefs-language", index), move |s| {
                                s.choose_option(Menu::Language, index)
                            }));
                        }
                        let block = if f.small {
                            block.flex_col().items_start().justify_center().gap(12.)
                        } else {
                            block
                        };
                        f.card = f.card.child(block.child(text).child(options));
                    } else {
                        f.card = f.card.child(action(
                            block.child(text).child(ico(NEXT_PAGE, 16., LILAC)),
                            v,
                            ("prefs-action", i),
                            move |s| {
                                if i == 0 {
                                    return s.open_rules();
                                }
                                let dir = tools::support();
                                std::fs::create_dir_all(&dir)?;
                                crate::platform::open(dir)
                            },
                        ));
                    }
                }
            }
            Tools if !editor => {
                // The project center and external inspection must not start
                // a dispatch or read history from a placeholder project.
                let local = [
                    (CLI, tr("编辑 CLI / MCP 配置", "Edit CLI / MCP settings"), "tools.json"),
                    (
                        BOOK,
                        tr("检查工具配置", "Check tool settings"),
                        tr("检查本机自定义工具清单", "Validate the local tool list."),
                    ),
                    (
                        FOLDER,
                        tr("打开生成日志", "Open generation logs"),
                        tr("在本机打开生成记录目录", "Open the local folder for model runs."),
                    ),
                ];
                for (i, (icon, name, hint)) in local.into_iter().enumerate() {
                    let checked = i == 1 && !self.alert && !self.status.is_empty();
                    let title = if checked { &self.status } else { name };
                    let block = row_box(f.pad, y(i), width, line)
                        .child(label(icon, title, if f.small || line < 60. { "" } else { hint }))
                        .child(ico(NEXT_PAGE, 16., LILAC));
                    f.card = f.card.child(action(block, v, ("prefs-local", i), move |s| {
                        s.status.clear();
                        if i == 1 {
                            let n = tools::extras()?.len();
                            s.note(tr_format!("已验证 {n} 个自定义工具", "Checked {n} custom tools"));
                            return Ok(());
                        }
                        s.choose_option(Menu::Settings, if i == 0 { 3 } else { 5 })
                    }));
                }
            }
            Tools => {
                let tools = [
                    (
                        ROUTE,
                        tr("模型调度", "Model routing"),
                        tr("选择首选模型和备用模型", "Choose models and fallbacks."),
                    ),
                    (
                        CUBE,
                        tr("本机工具", "Local tools"),
                        tr("检查登录状态和可用工具", "Check sign-in and available tools."),
                    ),
                    (
                        HISTORY,
                        tr("执行记录", "Run history"),
                        tr("查看项目中的模型调用", "Review model calls for this project."),
                    ),
                    (
                        LAYERS,
                        tr("制作队列", "Task queue"),
                        tr("分配任务并调整并行数量", "Assign tasks and adjust concurrency."),
                    ),
                    (CLI, tr("开发者工具", "Developer tools"), tr("CLI · MCP · ACP", "CLI · MCP · ACP")),
                    (
                        FOLDER,
                        tr("生成日志", "Generation logs"),
                        tr("在本机打开生成记录目录", "Open the local folder for model runs."),
                    ),
                ];
                let cols = if f.small { 1 } else { 2 };
                let rows = tools.len() / cols;
                let ht = ((available + gap) / rows as f32 - gap).min(98.);
                let cell = (width + gap) / cols as f32 - gap;
                for (i, (icon, name, hint)) in tools.into_iter().enumerate() {
                    let block = row_box(
                        f.pad + (cell + gap) * (i % cols) as f32,
                        top + (ht + gap) * (i / cols) as f32,
                        cell,
                        ht,
                    )
                    .child(label(icon, name, if ht >= 60. && cell >= 330. { hint } else { "" }))
                    .child(ico(NEXT_PAGE, 16., MUTED));
                    f.card = f.card.child(action(block, v, ("prefs-tool", i), move |s| {
                        if i == 5 {
                            return s.choose_option(Menu::Settings, 5);
                        }
                        s.hide_preferences()?;
                        if i < 4 {
                            s.show_dispatch(i)
                        } else {
                            s.panel.open = false;
                            s.open_menu(Menu::Developer)
                        }
                        Ok(())
                    }));
                }
            }
            Releases => {
                for (i, (tag, name, text)) in releases().into_iter().enumerate() {
                    let color = if i == 0 { LILAC } else { MUTED };
                    let mut card = pos(f.pad, y(i), width, line)
                        .id(("release-note", i))
                        .rounded(12.)
                        .bg(c(if i == 0 { 0x302949 } else { 0x22233d }));
                    let label = txt(format!("v{tag}"), 14., color, 640);
                    if f.small {
                        card = card.child(
                            pos(14., 14., width - 28., 24.)
                                .items_center()
                                .gap(14.)
                                .child(label)
                                .child(txt(name, 14., INK, 620)),
                        );
                        for (j, r) in existing_ui::review_lines(text, width - 28.).into_iter().enumerate() {
                            card = card.child(
                                pos(14., 45. + j as f32 * 18., width - 28., 18.)
                                    .child(txt(&text[r], 12., MUTED, 460)),
                            );
                        }
                    } else {
                        let body = v_flex()
                            .gap(if line < 60. { 2. } else { 6. })
                            .child(txt(name, 14., INK, 620))
                            .child(txt(text, 12., MUTED, 470));
                        card = card.child(
                            pos(18., 0., width - 36., line)
                                .items_center()
                                .gap(20.)
                                .child(label)
                                .child(divider(25.))
                                .child(body),
                        );
                    }
                    f.card = f.card.child(card);
                }
            }
        }
        let back =
            action(button(tr("返回", "Back"), 102., FIELD, ""), v, "prefs-back", Nova::hide_preferences);
        let mut footer = row().w(width).justify_between().child(back);
        if tab != Releases {
            footer = footer.child(action(
                subtle(row().h(34.).px(8.))
                    .child(txt(tr("版本更新说明", "Release notes"), 13., LILAC, 530))
                    .child(ico(NEXT_PAGE, 14., LILAC)),
                v,
                "prefs-notes",
                |s| {
                    s.preferences = Some(Releases);
                    s.status.clear();
                    Ok(())
                },
            ));
        }
        f.finish(footer)
    }
}

#[test]
fn bundled_history_matches_the_running_version() {
    let [a, b, c] = releases().map(|r| r.0);
    assert_eq!(a, VERSION);
    assert_ne!(a, b);
    assert_ne!(a, c);
    assert_ne!(b, c);
}
