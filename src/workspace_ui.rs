//! Project workspace. Wide windows show all three panels. Compact windows
//! use the very same controls, one fixed-size panel at a time.
use super::center_ui::{button, tail};
use super::*;
#[path = "build_ui.rs"]
mod build_ui;
#[path = "inbox_ui.rs"]
mod inbox_ui;
const PROPOSAL: &str = "M6 3h9l4 4v5M6 3v18h6M9 8h4m-4 4h3m2 6 2 2 5-6";
#[path = "versions_ui.rs"]
mod versions_ui;
const CLOCK: &str = "M3 12a9 9 0 1 0 3-6L3 9M3 4v5h5M12 7v6l4 2";
use crate::{
    workfile::catalog::{Issue, Kind, Module},
    workspace::{Tab, Workspace},
};

const CODE: &str = "M7 6l-5 6 5 6M17 6l5 6-5 6M14 3l-4 18";
const SOUND: &str = "M3 9h5l5-5v16l-5-5H3zM16 8a6 6 0 0 1 0 8M19 5a10 10 0 0 1 0 14";
const SEARCH: &str = "M18 10a7 7 0 1 1-14 0 7 7 0 0 1 14 0M16 16l5 5";
const PREV: &str = "M15 5l-7 7 7 7";
const FORWARD: &str = "M9 5l7 7-7 7";
const WARNING: &str = "M12 3L2 20h20L12 3M12 10v4M12 17v.2";
const COPY: &str = "M8 8h13v13H8zM16 8V3H3v13h5";
const GREEN: u32 = 0x74dcc3;
const GOLD: u32 = 0xf2be7c;

fn kind(k: Kind) -> (&'static str, &'static str, u32) {
    match k {
        Kind::Project => (tr("工程配置", "Project"), SLIDERS, LILAC),
        Kind::Script => (tr("脚本", "Scripts"), CODE, 0x7bcfff),
        Kind::Content => (tr("内容包", "Content"), LAYERS, GREEN),
        Kind::Image => (tr("图片", "Images"), PHOTO, 0xc2b8ff),
        Kind::Model => (tr("模型", "Models"), CUBE, 0xf2b08a),
        Kind::Audio => (tr("音频", "Audio"), SOUND, 0xf49bc5),
        Kind::Other => (tr("其他", "Other"), FOLDER, MUTED),
    }
}
fn tool(m: Module) -> (&'static str, &'static str) {
    match m {
        Module::Design => (tr("游戏设计", "Game design"), BOOK),
        Module::Images => (tr("图片编辑器", "Image editor"), PHOTO),
        Module::Models => (tr("3D 编辑器", "3D editor"), CUBE),
        Module::Battle => (tr("战斗实验室", "Battle lab"), SWORD),
        Module::Script => (tr("主脚本", "Main script"), CODE),
        Module::Station => (tr("地图工坊", "Map editor"), GLOBE),
        Module::Survival => (tr("生存试玩", "Play survival"), PLAY),
        Module::Story => (tr("剧情试玩", "Play story"), PLAY),
        Module::World => (tr("棋盘试玩", "Play world"), PLAY),
        Module::Assets | Module::Gallery => (tr("所有资源", "All files"), LAYERS),
    }
}

fn issue(i: &Issue) -> (&'static str, u32) {
    let label = match i.code {
        "dynamic" => tr("动态资源名，运行时确认", "Dynamic name · Verify in play"),
        "missing" => tr("缺少引用文件", "Missing file"),
        "unknownModule" => tr("未知模块，已跳过", "Unknown module skipped"),
        "preload" => tr("找不到预加载资源", "Missing preload"),
        "ambiguous" => tr("资源名重复", "Duplicate asset name"),
        "unresolvedLiteral" => tr("脚本资源名待确认", "Check script resource name"),
        "truncated" => tr("报告已达上限", "Report limit reached"),
        _ => tr("文件或引用无效", "Invalid file or reference"),
    };
    let color = match i.level {
        "error" => 0xff928a,
        "warning" => GOLD,
        _ => 0x90c6ff,
    };
    (label, color)
}
fn bytes(size: u64) -> String {
    if size < 1024 {
        format!("{size} B")
    } else if size < 1024 * 1024 {
        format!("{:.1} KiB", size as f64 / 1024.)
    } else {
        format!("{:.1} MiB", size as f64 / 1048576.)
    }
}
fn frame(w: f32, h: f32) -> Div {
    glass(div().w(w).h(h), 0.88).overflow_hidden()
}
fn cap(text: &str, w: f32) -> String {
    let mut used = 0.;
    for (i, ch) in text.char_indices() {
        used += if ch.is_ascii() { 7.9 } else { 14.5 };
        if used > w - 14. {
            return format!("{}…", &text[..i]);
        }
    }
    text.to_owned()
}
fn badge(d: &'static str, color: u32) -> Div {
    row()
        .w(33.)
        .h(33.)
        .justify_center()
        .rounded(9.)
        .bg(Color { a: 0.10, ..c(color) })
        .child(ico(d, 17., color))
}
#[derive(Clone, Copy)]
enum Pager {
    Files,
    Links,
    Issues,
}
fn pager(v: &Entity<Nova>, group: Pager, page: usize, n: usize, size: usize) -> Div {
    let max = n.div_ceil(size).max(1);
    let page = page.min(max - 1);
    let key = match group {
        Pager::Files => "ws-files",
        Pager::Links => "ws-links",
        Pager::Issues => "ws-issues",
    };
    let step = |forward| {
        move |s: &mut Nova| {
            let next = if forward { (page + 1).min(max - 1) } else { page.saturating_sub(1) };
            if next != page {
                let ws = s.workspace()?;
                match group {
                    Pager::Files => ws.choose(next * size),
                    Pager::Issues => ws.issue_page = next,
                    Pager::Links => ws.link_page = next,
                }
            }
            Ok(())
        }
    };
    row()
        .gap(10.)
        .child(action(ico_btn(PREV).when(page == 0, |d| d.opacity(0.38)), v, (key, 0), step(false)))
        .child(txt(format!("{} / {max}", page + 1), 13., INK, 540))
        .child(action(ico_btn(FORWARD).when(page + 1 >= max, |d| d.opacity(0.38)), v, (key, 1), step(true)))
}

impl Nova {
    pub(super) fn workspace_screen(&mut self, v: &Entity<Self>, w: f32, h: f32) -> Div {
        if self.builds().is_some() {
            return self.build_screen(v, w, h);
        }
        if self.versions().is_some() {
            return self.versions_screen(v, w, h);
        }
        if self.inbox().is_some() {
            return self.inbox_screen(v, w, h);
        }
        let narrow = w < 968.;
        let y = if narrow { 116. } else { 64. };
        let footer = if w < 468. { 78. } else { 53. };
        let height = h - y - footer;
        let state = self.workspace.as_mut().unwrap();
        let audio_bar = if state.filter == Some(Kind::Audio) { 48. } else { 0. };
        state.page_size = (((height - 116. - audio_bar) / 52.).floor() as usize).max(1);
        let ws = self.workspace.as_ref().unwrap();
        let mut root = studio_sky::studio(w, h).child(self.workspace_bar(v, w));
        if narrow {
            let mut tabs = row().gap(4.);
            for (i, (tab, name)) in [
                (Tab::Tools, tr("工具", "Tools")),
                (Tab::Files, tr("资源", "Files")),
                (Tab::Details, tr("属性", "Details")),
                (Tab::Issues, tr("检查", "Checks")),
            ]
            .into_iter()
            .enumerate()
            {
                let selected = ws.tab == tab;
                tabs = tabs.child(action(
                    chip((w - 36.) * 0.25, 36., if selected { ACTIVE } else { FIELD })
                        .child(txt(name, 13., INK, 550)),
                    v,
                    ("ws-tab", i),
                    move |s| {
                        s.workspace()?.tab = tab;
                        Ok(())
                    },
                ));
            }
            root = root.child(pos(12., 66., w - 24., 38.).child(tabs));
        }
        let sidebar = (w * 0.183).clamp(194., 255.);
        let right = (w * 0.26).clamp(267., 380.);
        let main = if narrow { w - 24. } else { w - sidebar - right - 48. };
        if !narrow || ws.tab == Tab::Tools {
            let width = if narrow { main } else { sidebar };
            root = root.child(pos(12., y, width, height).child(ws.tools(v, width, height, narrow)));
        }
        if !narrow || matches!(ws.tab, Tab::Files | Tab::Issues) {
            let body = if ws.tab == Tab::Issues {
                ws.problems(v, main, height)
            } else {
                self.resources(v, ws, main, height)
            };
            root = root.child(pos(if narrow { 12. } else { sidebar + 24. }, y, main, height).child(body));
        }
        if !narrow || ws.tab == Tab::Details {
            let width = if narrow { main } else { right };
            root = root
                .child(pos(w - width - 12., y, width, height).child(self.details(v, ws, width, height)));
        }
        root.child(pos(14., h - footer + 7., w - 28., footer - 10.).child(self.workspace_status(
            v,
            ws,
            w - 28.,
        )))
    }

    fn workspace_bar(&self, v: &Entity<Self>, w: f32) -> Div {
        let tiny = w < 880.;
        let inset = self.title_inset;
        let meta = self.design.active.as_ref().map(|a| &a.meta);
        let name = meta.map_or(crate::STUDIO_NAME, |m| m.name.as_str());
        let width = if tiny { (w - inset - 228.).clamp(78., 190.) } else { (w * 0.25).min(285.) };
        let mut left = row().gap(10.);
        if w >= 640. {
            left = left
                .child(studio_brand(w >= 1100.))
                .child(txt(tr("工作台", "Workspace"), 15., MUTED, 580))
                .child(divider(21.));
        }
        left = left.child(menu(
            subtle(row().h(35.).px(6.))
                .child(ico(FOLDER, 16., LILAC))
                .child(div().max_w(width - 52.).overflow_hidden().child(txt(
                    cap(name, width - 52.),
                    14.,
                    INK,
                    580,
                )))
                .child(ico(DOWN, 13., MUTED)),
            v,
            "project",
            Menu::Project,
        ));
        if w >= 1050.
            && let Some(m) = meta
        {
            left =
                left.child(txt(format!("{}  ·  v{}", m.dimension, short(&m.version, 12)), 12., MUTED, 480));
        }
        let mut right = row().gap(9.);
        if !tiny {
            right = right.child(action(
                button(tr("导入", "Import"), 94., FIELD, PLUS),
                v,
                "ws-import",
                |s| {
                    if let Some(path) = crate::platform::choose(false)? {
                        s.workspace_import(&path)?;
                    }
                    Ok(())
                },
            ));
        }
        right = right
            .child(settings_ui::gear(v))
            .child(action(ico_btn(ROTATE), v, "ws-refresh", Nova::show_workspace))
            .child(run_button(v, "run-game"))
            .child(action(
                if tiny { ico_btn(EXPORT) } else { button(tr("打包", "Build"), 99., FIELD, EXPORT) },
                v,
                "package",
                Nova::show_builds,
            ));
        pos(14. + inset, 0., w - inset - 28., 60.).items_center().justify_between().child(left).child(right)
    }

    fn workspace_status(&self, v: &Entity<Self>, ws: &Workspace, w: f32) -> Div {
        let n = ws.index.as_ref().map_or(0, |c| c.issues.len());
        let err = ws.index.as_ref().is_some_and(|c| c.issues.iter().any(|i| i.level == "error"));
        let status = if let Some((_, since)) = &self.busy {
            tr_format!("处理中 · {} s", "Working · {} s", since.elapsed().as_secs())
        } else if ws.scanning() {
            tr("正在读取工程文件…", "Indexing project…").into()
        } else if !self.status.is_empty() {
            self.status.clone()
        } else if let Some(reason) = &ws.failed {
            reason.clone()
        } else if let Some(c) = &ws.index {
            tr_format!("{} 个文件   ·   {}", "{} files   ·   {}", c.files.len(), bytes(c.total_bytes))
        } else {
            String::new()
        };
        let (symbol, color) = if err || ws.failed.is_some() {
            (WARNING, 0xff9686)
        } else if ws.scanning() {
            (ROTATE, LILAC)
        } else if n == 0 {
            ("M4 12l5 5L20 6", GREEN)
        } else {
            (WARNING, GOLD)
        };
        let button = action(
            subtle(row().px(9.).h(32.)).child(ico(symbol, 16., color)).child(txt(
                tr_format!("检查  {n}", "Checks  {n}"),
                13.,
                INK,
                530,
            )),
            v,
            "ws-checks",
            |s| {
                let ws = s.workspace()?;
                ws.tab = if ws.tab == Tab::Issues { Tab::Files } else { Tab::Issues };
                Ok(())
            },
        );
        let history = action(
            subtle(row().h(34.).px(9.)).child(ico(CLOCK, 16., LILAC)).child(txt(
                tr("历史", "History"),
                13.,
                INK,
                530,
            )),
            v,
            "ws-history",
            Nova::show_versions,
        );
        let inbox = action(
            subtle(row().h(34.).px(9.)).child(ico(PROPOSAL, 16., GREEN)).child(txt(
                tr("提案", "Proposals"),
                13.,
                INK,
                530,
            )),
            v,
            "ws-proposals",
            Nova::show_proposals,
        );
        let row =
            row().w(w).h(40.).justify_between().child(row().child(button).child(history).child(inbox));
        let tone = if self.alert || ws.failed.is_some() { 0xffa58b } else { MUTED };
        if w < 440. {
            return v_flex().w(w).gap(2.).child(row).child(txt(cap(&status, w - 10.), 12., tone, 500));
        }
        row.child(txt(tail(&status, w - 355.), 13., tone, 510))
    }
}

impl Workspace {
    fn tools(&self, v: &Entity<Nova>, w: f32, h: f32, narrow: bool) -> Div {
        let mut pane = frame(w, h);
        let inner = w - 24.;
        let title_row =
            |name: &'static str, y: f32| pos(19., y, inner, 23.).child(txt(name, 13., MUTED, 580));
        pane = pane.child(title_row(tr("制作工具", "Editors"), 17.));
        let defaults = [Module::Design, Module::Images, Module::Models];
        let modules = self.index.as_ref().map_or(defaults.as_slice(), |c| c.modules.as_slice());
        let mut y = 49.;
        for &m in modules.iter().filter(|m| !matches!(m, Module::Assets | Module::Gallery)) {
            let (name, d) = tool(m);
            pane = pane.child(
                pos(11., y, inner, 35.).child(action(
                    subtle(row().w(inner).h(34.).px(8.).gap(10.))
                        .child(ico(d, 16., LILAC))
                        .child(txt(name, 14., INK, 540))
                        .child(div().flex_1())
                        .child(ico(FORWARD, 13., MUTED)),
                    v,
                    ("ws-tool", m as usize),
                    move |s| s.workspace_tool(m),
                )),
            );
            y += 38.;
        }
        if narrow {
            pane = pane.child(pos(11., y, inner, 35.).child(action(
                subtle(row().w(inner).h(34.).px(8.).gap(10.)).child(ico(PLUS, 16., LILAC)).child(txt(
                    tr("导入素材", "Import asset"),
                    14.,
                    INK,
                    540,
                )),
                v,
                "ws-add",
                |s| {
                    if let Some(path) = crate::platform::choose(false)? {
                        s.workspace_import(&path)?;
                    }
                    Ok(())
                },
            )));
            y += 38.;
        }
        y += 10.;
        pane = pane
            .child(pos(12., y, inner, 1.).child(line(inner)))
            .child(title_row(tr("资源类型", "File types"), y + 17.));
        y += 48.;
        let filters = [
            None,
            Some(Kind::Project),
            Some(Kind::Script),
            Some(Kind::Content),
            Some(Kind::Image),
            Some(Kind::Model),
            Some(Kind::Audio),
            Some(Kind::Other),
        ];
        let dy = ((h - y - 12.) / filters.len() as f32).clamp(22., 40.);
        for (i, filter) in filters.into_iter().enumerate() {
            let count = self.index.as_ref().map_or(0, |c| match filter {
                None => c.files.len(),
                Some(k) => self.counts.get(&k).copied().unwrap_or(0),
            });
            if filter == Some(Kind::Other) && count == 0 {
                continue;
            }
            let (name, d, color) = filter.map_or((tr("全部", "All files"), FOLDER, LILAC), kind);
            let active = filter == self.filter && self.tab != Tab::Issues;
            pane = pane.child(
                pos(11., y, inner, dy).child(action(
                    subtle(row().w(inner).h(dy - 2.).gap(10.).px(9.))
                        .when(active, |d| d.bg(c(ACTIVE)))
                        .child(ico(d, 15., color))
                        .child(txt(name, 13., INK, 530))
                        .child(div().flex_1())
                        .child(txt(count.to_string(), 12., if active { INK } else { MUTED }, 520)),
                    v,
                    ("ws-filter", i),
                    move |s| {
                        s.workspace()?.filter_by(filter);
                        Ok(())
                    },
                )),
            );
            y += dy;
        }
        pane
    }

    fn problems(&self, v: &Entity<Nova>, w: f32, h: f32) -> Div {
        let mut pane = frame(w, h);
        let issues = self.index.as_ref().map_or(&[][..], |c| c.issues.as_slice());
        let size = (((h - 120.) / 78.).floor() as usize).max(1);
        let page = self.issue_page.min(issues.len().div_ceil(size).saturating_sub(1));
        let close = action(ico_btn(CLOSE), v, "ws-checks-close", |s| {
            s.workspace()?.tab = Tab::Files;
            Ok(())
        });
        pane = pane.child(pos(17., 12., w - 34., 34.).child(
            row().w(w - 34.).justify_between().child(title(tr("资源检查", "Resource checks"))).child(close),
        ));
        for (i, problem) in issues.iter().enumerate().skip(page * size).take(size) {
            let (label, color) = issue(problem);
            let path = problem.file.clone();
            let x = w - 89.;
            let tile = row()
                .w(w - 24.)
                .h(73.)
                .px(11.)
                .gap(10.)
                .rounded(9.)
                .bg(c(FIELD))
                .child(ico(WARNING, 17., color))
                .child(
                    v_flex()
                        .w(x)
                        .gap(4.)
                        .child(txt(cap(label, x), 14., color, 650))
                        .child(txt(tail(&problem.file, x), 12., INK, 520))
                        .when(!problem.detail.is_empty(), |d| {
                            d.child(txt(tail(&problem.detail, x), 12., MUTED, 450))
                        }),
                );
            pane = pane.child(pos(11., 59. + (i % size) as f32 * 78., w - 24., 73.).child(action(
                tile,
                v,
                ("ws-problem", i),
                move |s| s.workspace()?.jump(&path),
            )));
        }
        if issues.is_empty() {
            let msg = if self.scanning() {
                tr("正在检查…", "Checking…")
            } else if self.failed.is_some() {
                tr("索引失败，请重新读取", "Index failed. Refresh to retry.")
            } else {
                tr("未发现资源引用问题", "No resource issues detected")
            };
            pane = pane.child(
                pos(0., h * 0.45, w, 31.).items_center().justify_center().child(txt(msg, 14., MUTED, 520)),
            );
        }
        pane.child(pos(15., h - 48., w - 30., 32.).justify_end().child(pager(
            v,
            Pager::Issues,
            page,
            issues.len(),
            size,
        )))
    }
}

impl Nova {
    fn resources(&self, v: &Entity<Self>, ws: &Workspace, w: f32, h: f32) -> Div {
        let title_w = if w < 425. { 67. } else { 116. };
        let field_w = w - title_w - 36.;
        let empty = ws.search.is_empty() && self.composing.is_empty() && !self.typing;
        let input = if empty {
            tr("搜索路径", "Search paths").to_owned()
        } else {
            format!("{}{}{}", ws.search, self.composing, if self.typing { "│" } else { "" })
        };
        let mut field = chip(field_w, 34., BG)
            .justify_start()
            .px(10.)
            .gap(8.)
            .when(self.typing, |d| d.border_color(c(LILAC)))
            .child(ico(SEARCH, 15., MUTED))
            .child(
                div()
                    .w(field_w - 70.)
                    .overflow_hidden()
                    .when(self.typing && self.select_all, |d| d.bg(c(ACTIVE)))
                    .child(txt(tail(&input, field_w - 70.), 13., if empty { MUTED } else { INK }, 480)),
            );
        if !ws.search.is_empty() {
            field = field.child(action(toolbar_icon(CLOSE), v, "ws-clear", |s| {
                let ws = s.workspace()?;
                ws.search.clear();
                ws.apply_filter();
                Ok(())
            }));
        }
        let header = row()
            .w(w - 36.)
            .h(35.)
            .justify_between()
            .child(title(if w < 425. { tr("资源", "Files") } else { tr("资源库", "Resources") }))
            .child(action(field, v, "ws-search", |s| {
                s.typing = true;
                s.select_all = true;
                Ok(())
            }));
        let mut pane = frame(w, h)
            .child(pos(17., 13., w - 36., 36.).child(header))
            .child(pos(12., 58., w - 24., 1.).child(line(w - 24.)));
        let mut top = 65.;
        if ws.filter == Some(Kind::Audio) {
            use crate::audio::flow::Kind::{Effect, Music};
            let width = (w - 42.) * 0.5;
            let controls = row()
                .gap(8.)
                .child(action(
                    button(tr("Flow 配乐", "Flow Music"), width, PRIMARY, SOUND),
                    v,
                    "flow-music",
                    |s| s.flow_audio(Music),
                ))
                .child(action(
                    button(tr("Flow 音效", "Flow SFX"), width, FIELD, SOUND),
                    v,
                    "flow-effect",
                    |s| s.flow_audio(Effect),
                ));
            pane = pane.child(pos(17., top + 1., w - 34., 36.).child(controls));
            top += 48.;
        }
        let size = ws.page_size;
        let page = ws.selected / size;
        if let Some(catalog) = &ws.index {
            for (i, &idx) in ws.visible.iter().enumerate().skip(page * size).take(size) {
                let r = &catalog.files[idx];
                let (_, icon, color) = kind(r.kind);
                let current = i == ws.selected;
                let (dir, name) =
                    r.path.rsplit_once('/').unwrap_or((tr("项目根目录", "Project root"), r.path.as_str()));
                let name_w = w - 182.;
                let item = row()
                    .w(w - 22.)
                    .h(49.)
                    .px(10.)
                    .gap(11.)
                    .rounded(8.)
                    .border_1()
                    .bg(c(if current { ACTIVE } else { FIELD }))
                    .border_color(c(if current { LILAC } else { FIELD }))
                    .hover(|s| s.bg(c(0x353452)))
                    .child(badge(icon, color))
                    .child(
                        v_flex().w(name_w).gap(3.).child(txt(cap(name, name_w), 14., INK, 610)).child(txt(
                            tail(dir, name_w),
                            12.,
                            MUTED,
                            460,
                        )),
                    )
                    .child(div().flex_1())
                    .child(txt(bytes(r.bytes), 12., MUTED, 490))
                    .child(ico(FORWARD, 14., if current { LILAC } else { MUTED }));
                pane = pane.child(pos(10., top + (i % size) as f32 * 52., w - 22., 49.).child(action(
                    item,
                    v,
                    ("ws-resource", i),
                    move |s| {
                        let ws = s.workspace()?;
                        ws.choose(i);
                        ws.tab = Tab::Details;
                        Ok(())
                    },
                )));
            }
        }
        if ws.visible.is_empty() {
            let label = if ws.scanning() {
                tr("正在索引…", "Indexing…")
            } else if ws.failed.is_some() {
                tr("索引失败，请刷新", "Index failed. Refresh to retry.")
            } else if ws.filter == Some(Kind::Audio) && ws.search.is_empty() {
                tr("从 Flow 下载的音频会自动出现在这里", "Flow audio downloads will appear here")
            } else {
                tr("没有匹配的资源", "No matching files")
            };
            pane = pane.child(
                pos(0., h * 0.43, w, 31.)
                    .items_center()
                    .justify_center()
                    .child(txt(label, 15., MUTED, 520)),
            );
        }
        pane.child(
            pos(15., h - 48., w - 30., 33.).child(
                row()
                    .w(w - 30.)
                    .justify_between()
                    .child(txt(tr_format!("共 {} 项", "{} files", ws.visible.len()), 13., MUTED, 480))
                    .child(pager(v, Pager::Files, page, ws.visible.len(), size)),
            ),
        )
    }
}

impl Nova {
    fn details(&self, v: &Entity<Self>, ws: &Workspace, w: f32, h: f32) -> Div {
        let width = w - 32.;
        let mut pane =
            frame(w, h).child(pos(16., 20., width, 25.).child(title(tr("资源属性", "Inspector"))));
        let Some(file) = ws.current() else {
            return pane.child(pos(0., h * 0.44, w, 31.).justify_center().child(txt(
                tr("请选择文件", "Select a file"),
                14.,
                MUTED,
                530,
            )));
        };
        let (name, d, color) = kind(file.kind);
        let media = ws.media(file).cloned();
        let glyph = if media.is_some() {
            pos(16., 57., width, 84.).bg(c(BG)).rounded(8.).child(Art {
                media,
                camera: Camera::default(),
                main: file.kind == Kind::Image,
            })
        } else {
            pos(16., 57., width, 84.)
                .rounded(10.)
                .items_center()
                .justify_center()
                .bg(Color { a: 0.065, ..c(color) })
                .child(ico(d, 38., color))
        };
        let filename = file.path.rsplit('/').next().unwrap();
        let relative = file.path.clone();
        pane = pane
            .child(glyph)
            .child(pos(16., 155., width, 25.).child(txt(cap(filename, width), 16., INK, 650)))
            .child(
                pos(16., 184., width, 26.).child(
                    row()
                        .w(width)
                        .justify_between()
                        .child(txt(tail(&file.path, width - 44.), 12., MUTED, 480))
                        .child(action(toolbar_icon(COPY), v, "ws-copy-path", move |s| {
                            crate::tools::copy(&relative)?;
                            s.note(tr("已复制相对路径", "Relative path copied"));
                            Ok(())
                        })),
                ),
            );
        for (i, (label, value)) in [
            (tr("类型", "Type"), name.into()),
            (tr("大小", "Size"), bytes(file.bytes)),
            (tr("资源 ID", "Asset ID"), file.id[..14].into()),
            (tr("版本", "SHA-256"), file.revision[..14].into()),
        ]
        .into_iter()
        .enumerate()
        {
            pane = pane.child(
                pos(16., 224. + i as f32 * 26., width, 21.).child(
                    row()
                        .w(width)
                        .h(21.)
                        .justify_between()
                        .child(txt(label, 13., MUTED, 500))
                        .child(txt(value, 13., INK, 540)),
                ),
            );
        }
        let total = file.used_by.len() + file.dependencies.len();
        let size = (((h - 475.) / 34.).floor() as usize).max(1);
        let page = ws.link_page.min(total.div_ceil(size).saturating_sub(1));
        pane = pane.child(pos(16., 337., width, 1.).child(line(width))).child(
            pos(16., 352., width, 23.).child(txt(
                tr_format!("引用关系  {total}", "References  {total}"),
                13.,
                INK,
                620,
            )),
        );
        if total == 0 {
            pane = pane.child(pos(16., 388., width, 24.).child(txt(
                tr("暂无静态引用记录", "No static links found"),
                13.,
                MUTED,
                490,
            )));
        }
        let refs =
            file.dependencies.iter().map(|r| (NEXT, r)).chain(file.used_by.iter().map(|r| (BACK, r)));
        for (i, (arrow, reference)) in refs.enumerate().skip(page * size).take(size) {
            let path = reference.path.clone();
            let label = tail(&path, width - 82.);
            pane = pane.child(
                pos(14., 382. + (i % size) as f32 * 34., width + 4., 32.).child(action(
                    subtle(row().w(width + 4.).h(31.).px(5.))
                        .child(div().w(55.).child(txt(
                            if arrow == NEXT { tr("引用", "Uses") } else { tr("被引用", "Used by") },
                            12.,
                            LILAC,
                            550,
                        )))
                        .child(txt(label, 13., INK, 510)),
                    v,
                    ("ws-reference", i),
                    move |s| s.workspace()?.jump(&path),
                )),
            );
        }
        if total > size {
            pane = pane.child(pos(16., h - 100., width, 33.).justify_end().child(pager(
                v,
                Pager::Links,
                page,
                total,
                size,
            )));
        }
        let mut actions = row().w(width).h(36.).gap(8.);
        let can_edit = matches!(file.kind, Kind::Project | Kind::Script | Kind::Content | Kind::Audio)
            || self.entries.iter().any(|e| e.file == file.path);
        let reveal_width = if can_edit { (width - 8.) * 0.5 } else { width };
        actions = actions.child(action(
            button(tr("定位", "Reveal"), reveal_width, FIELD, FOLDER),
            v,
            "ws-reveal",
            |s| s.workspace_file(true),
        ));
        if can_edit {
            actions = actions.child(action(
                button(tr("打开", "Open"), reveal_width, PRIMARY, OPEN),
                v,
                "ws-open",
                |s| s.workspace_file(false),
            ));
        }
        pane.child(pos(16., h - 52., width, 36.).child(actions))
    }
}
