use crate::i18n::tr;
use crate::{
    art::{Art, Camera, c},
    studio::{Menu, Nova},
    tools::{self, models, providers},
};
use anyhow::Result;
use jian_ui::prelude::*;
use serde_json::json;
use std::process::Command;
#[path = "center_ui.rs"]
mod center_ui;
#[path = "combat_ui.rs"]
mod combat_ui;
#[path = "composer.rs"]
mod composer;
#[path = "design_ui.rs"]
mod design_ui;
#[path = "dispatch_ui.rs"]
mod dispatch_ui;
#[path = "existing_ui.rs"]
mod existing_ui;
#[path = "guidelines_ui.rs"]
mod guidelines_ui;
#[path = "menus.rs"]
mod menus;
#[path = "play_ui.rs"]
mod play_ui;
#[path = "settings_ui.rs"]
mod settings_ui;
use dispatch_ui::{ROUTE, settings_button};
#[path = "preview.rs"]
mod preview;
#[path = "program_ui.rs"]
pub(crate) mod program_ui;
#[path = "stage.rs"]
mod stage;
#[path = "studio_sky.rs"]
mod studio_sky;
#[path = "survival_ui.rs"]
mod survival_ui;
#[path = "workspace_ui.rs"]
mod workspace_ui;
const SWORD: &str = "M3 3l5 1 11 11-4 4L4 8zM14 20l6-6M17 17l4 4M14 7l4-4h3v3l-4 4M8 14l-5 5M4 14l6 6";
const GLOBE: &str = "M22 12a10 10 0 1 1-20 0 10 10 0 1 1 20 0M2 12h20M12 2c6 6 6 14 0 20-6-6-6-14 0-20";
const BOOK: &str = "M5 4h14v17H5a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2zM7 4v17M11 9h5M11 13h4";

const PLAY: &str = "M7 4l12 8-12 8z";
const BG: u32 = 0x0d0f21;
const PANEL: u32 = 0x191a33;
const FIELD: u32 = 0x262844;
const LINE: u32 = 0x48496a;
const MUTED: u32 = 0xb9bad5;
const INK: u32 = 0xfaf9ff;
const LILAC: u32 = 0xdec2ff;
const PRIMARY: u32 = 0xd2adff;
const ON_PRIMARY: u32 = 0x19102f;
const ACTIVE: u32 = 0x43385f;

fn on_fill(fill: u32) -> u32 {
    if fill == PRIMARY { ON_PRIMARY } else { INK }
}
fn title_tint() -> Color {
    Color::rgba_u8(13, 14, 33, 0.91)
}
fn divider(h: f32) -> Div {
    div().w(1.).h(h).bg(Color::rgba_u8(215, 210, 255, 0.39))
}
fn play_control(v: &Entity<Nova>, id: &'static str, size: f32, show_label: bool) -> Div {
    action(
        subtle(row().h(36.).gap(7.).px(5.))
            .child(ico(PLAY, size + 5., INK))
            .when(show_label, |d| d.child(txt(tr("试玩", "Play"), size, INK, 560)))
            .child(row().h(size + 6.).px(5.).rounded(5.).border_1().border_color(c(0x9293ad)).child(txt(
                "F5",
                size - 2.,
                INK,
                540,
            ))),
        v,
        id,
        Nova::play_in_editor,
    )
}
fn run_button(v: &Entity<Nova>, id: &'static str) -> Div {
    play_control(v, id, 14., false)
}
fn toolbar_icon(d: &'static str) -> Div {
    subtle(row().w(30.).h(32.).justify_center()).child(ico(d, 18., INK))
}
const FOLDER: &str = "M3 7V5a1.5 1.5 0 0 1 1.5-1.5H9l2.3 2.6h8.2A1.5 1.5 0 0 1 21 7.6V18a1.5 1.5 0 0 1-1.5 1.5h-15A1.5 1.5 0 0 1 3 18V7ZM3 9h18";
const FOCUS: &str = "M3 9V4h5M16 4h5v5M21 15v5h-5M8 20H3v-5";
const RESTORE: &str = "M8 4v5H3M21 9h-5V4M16 20v-5h5M3 15h5v5";
fn glass(d: Div, opacity: f32) -> Div {
    d.rounded(18.)
        .bg(Color { a: opacity, ..c(PANEL) })
        .border_1()
        .border_color(Color::rgba_u8(218, 209, 255, 0.24))
        .block_mouse()
        .shadow(BoxShadow {
            offset_x: 0.,
            offset_y: 6.,
            blur_radius: 22.,
            spread_radius: 0.,
            color: Color::rgba_u8(6, 5, 14, 0.21),
        })
}
fn subtle(d: Div) -> Div {
    d.rounded(9.)
        .hover(|s| s.bg(Color::rgba_u8(222, 228, 255, 0.075)))
        .active(|s| s.bg(Color::rgba_u8(222, 228, 255, 0.12)))
}

const CUBE: &str = "M12 2L2.8 7.1V17L12 22L21.2 17V7.1L12 2ZM2.8 7.1L12 12.2L21.2 7.1M12 12.2V22";
const DOWN: &str = "M6 9l6 6 6-6";
const PLUS: &str = "M12 4v16M4 12h16";
const BACK: &str = "M9 5l-6 6 6 6M4 11h10a7 7 0 0 1 7 7v1";
const NEXT: &str = "M15 5l6 6-6 6M20 11H10a7 7 0 0 0-7 7v1";
const SEND: &str = "M21 3L3 10l7 4 4 7zM10 14L21 3";
const SPARK: &str = "M10 3C9 10 8 11 2 12C8 13 9 14 10 21C11 14 12 13 18 12C12 11 11 10 10 3ZM19 2v6M16 5h6M19 16v5M16.5 18.5h5";
const PHOTO: &str = "M3 4h18v16H3zM3 16l5-5 4 4 3-3 6 5M16 8h.1";
const EXPORT: &str = "M12 16V3M7 8l5-5 5 5M4 14v6h16v-6";
const OPEN: &str = "M14 4h6v6M10 14L20 4M10 5H4v15h15v-7";
const CLOSE: &str = "M6 6l12 12M18 6L6 18";
const ROTATE: &str = "M4 12a8 8 0 1 1 3 6M3 5v7h7";
const FIT: &str = "M4 10V4h6M14 4h6v6M20 14v6h-6M10 20H4v-6";
const MOVE: &str = "M12 2v20M2 12h20M8 6l4-4 4 4M8 18l4 4 4-4M6 8l-4 4 4 4M18 8l4 4-4 4";
const LAYERS: &str = "M12 2l10 5-10 5L2 7zM2 12l10 5 10-5M2 17l10 5 10-5";
const CLI: &str = "M2 5h20v14H2zM6 9l3 3-3 3M12 15h5";

const SLIDERS: &str = "M9 5l1-3h4l1 3 3 1 2-1 2 4-2 2v2l2 2-2 4-2-1-3 1-1 3h-4l-1-3-3-1-2 1-2-4 2-2v-2L2 9l2-4 2 1zM15.5 12a3.5 3.5 0 1 1-7 0 3.5 3.5 0 0 1 7 0";
const PALETTE: [u32; 7] = [0xff8c09, 0xeeeae1, 0xfc5158, 0xa690ff, 0x32eafa, 0x3876ff, 0x202332];
fn pos(x: f32, y: f32, w: f32, h: f32) -> Div {
    div().absolute().left(x).top(y).w(w).h(h)
}
fn row() -> Div {
    h_flex().items_center().gap(7.)
}
fn line(w: f32) -> Div {
    div().h(1.).w(w).bg(c(LINE))
}
fn txt(s: impl Into<String>, size: f32, col: u32, weight: u16) -> TextElement {
    text(s).size(size).weight(weight).color(c(col))
}
fn studio_brand(show_name: bool) -> Div {
    use crate::art::Brand;
    row()
        .id("studio-brand")
        .a11y_role(jian_ui::accesskit::Role::Image)
        .a11y_label(crate::STUDIO_NAME)
        .child(if show_name { Brand::Full } else { Brand::Mark })
}
fn ico(d: &'static str, size: f32, col: u32) -> IconElement {
    icon(d).size(size).color(c(col)).stroke(1.9)
}
fn chip(w: f32, h: f32, fill: u32) -> Div {
    row()
        .w(w)
        .h(h)
        .justify_center()
        .rounded(if fill == PRIMARY { 12. } else { 10. })
        .bg(c(fill))
        .border_1()
        .border_color(c(if fill == ACTIVE {
            0xc59bfc
        } else if fill == PRIMARY {
            0xe1c9ff
        } else {
            LINE
        }))
}
fn action(
    d: Div,
    v: &Entity<Nova>,
    id: impl Into<ElementId>,
    f: impl Fn(&mut Nova) -> Result<()> + 'static,
) -> Div {
    let state = v.clone();
    d.id(id)
        .block_mouse()
        .cursor_pointer()
        .hover(|h| h.border_color(c(0xb8a6de)))
        .active(|a| a.opacity(0.78))
        .on_click(move |_, _, app| {
            state.update(app, |s, cx| {
                if s.center.as_ref().is_some_and(|c| c.worker.is_some())
                    || s.versions().is_some_and(|p| p.busy())
                    || s.inbox().is_some_and(|p| p.busy())
                    || s.builds().is_some_and(|p| p.busy())
                    || (s.build_pending && s.arena.is_some())
                {
                    return;
                }
                s.typing = false;
                s.select_all = false;
                s.menu = None;
                let result = f(s);
                s.report(result);
                cx.notify();
            })
        })
}
fn menu(d: Div, v: &Entity<Nova>, id: &'static str, m: Menu) -> Div {
    let state = v.clone();
    d.id(id)
        .block_mouse()
        .cursor_pointer()
        .hover(|h| h.border_color(c(0xb8a6de)))
        .active(|a| a.opacity(0.80))
        .on_click(move |_, win, app| {
            let anchor = win.element_bounds(&id.into());
            state.update(app, |s, cx| {
                s.open_menu(m);
                if m != Menu::Package {
                    s.menu_anchor = anchor;
                }
                cx.notify();
            })
        })
}
fn ico_btn(d: &'static str) -> Div {
    chip(34., 32., FIELD).child(ico(d, 17., INK))
}
fn pick(w: f32, label: &str, symbol: &'static str) -> Div {
    let field = chip(w, 35., FIELD).relative().flex_shrink_0().justify_start().px(10.).gap(7.);
    let inner = if symbol.is_empty() { field } else { field.child(ico(symbol, 16., LILAC)) };
    inner
        .child(
            div()
                .w((w - if symbol.is_empty() { 44. } else { 67. }).max(1.))
                .h(23.)
                .overflow_hidden()
                .items_center()
                .child(txt(label, 13., INK, 500)),
        )
        .child(
            div()
                .absolute()
                .right(10.)
                .top(0.)
                .h(33.)
                .w(14.)
                .items_center()
                .justify_center()
                .child(ico(DOWN, 14., MUTED)),
        )
}
fn title(s: &str) -> TextElement {
    txt(s, 17., INK, 650)
}
fn short(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.into()
    } else {
        format!("{}…", s.chars().take(n - 1).collect::<String>())
    }
}
impl Nova {
    fn bar(&self, v: &Entity<Self>, w: f32) -> Div {
        let folder = if let Some(active) = &self.design.active {
            std::borrow::Cow::Borrowed(active.meta.name.as_str())
        } else if self.default_project {
            tr("设计实验室", "Design Lab").into()
        } else {
            self.lib.0.file_name().unwrap_or_default().to_string_lossy()
        };
        let wide = w >= 1440.;
        let snug = w < 1240.;
        let tiny = w < 640.;
        let size = if wide {
            17.
        } else if snug {
            13.
        } else {
            15.
        };
        let height = if wide && self.mode == 0 { 67. } else { 60. };
        let left = 14. + self.title_inset;
        let mut heading = row()
            .gap(if snug { 6. } else { 12. })
            .child(studio_brand(!tiny && self.design.active.is_none()));
        if self.design.active.is_some() {
            heading = heading.child(action(
                subtle(row().h(34.).px(4.))
                    .child(ico(LAYERS, size + 3., LILAC))
                    .when(!tiny, |d| d.child(txt(tr("工作台", "Workspace"), size, INK, 620))),
                v,
                "workbench",
                Nova::show_workspace,
            ));
        }
        heading = heading.when(!tiny, |d| d.child(divider(size + 4.).mx(4.))).child(menu(
            subtle(
                row()
                    .h(36.)
                    .px(6.)
                    .gap(7.)
                    .when(self.menu == Some(Menu::Project), |d| d.bg(c(FIELD)))
                    .child(ico(FOLDER, size + 5., INK))
                    .when(!tiny, |d| {
                        d.child(
                            div()
                                .max_w(if snug {
                                    78.
                                } else if wide {
                                    138.
                                } else {
                                    112.
                                })
                                .overflow_hidden()
                                .child(txt(&*folder, size, INK, 540)),
                        )
                    })
                    .child(ico(DOWN, size, INK)),
            ),
            v,
            "project",
            Menu::Project,
        ));
        let header =
            pos(0., 0., w, height).bg(title_tint()).items_center().child(heading.absolute().left(left));
        let mut end = row()
            .gap(if wide { 10. } else { 4. })
            .child(settings_button(v, false))
            .child(settings_ui::gear(v));
        if w < 1000. && self.mode == 0 {
            return header.child(end.absolute().right(12.).child(run_button(v, "run-game")));
        }
        let unit = if wide {
            102.
        } else if snug {
            68.
        } else {
            82.
        };
        let gap = if wide {
            15.
        } else if snug {
            4.
        } else {
            8.
        };
        let extra = size * 2.;
        let num = if self.nonbattle() { 3 } else { 4 };
        let span = unit * num as f32 + gap * (num - 1) as f32 + extra;
        let mut tabs = row().gap(gap).h(height);
        for (i, symbol, name) in [
            (0, BOOK, tr("游戏设计", "Design")),
            (1, PHOTO, tr("图片", "Art")),
            (2, CUBE, "3D"),
            (3, SWORD, tr("战斗", "Battle")),
        ]
        .into_iter()
        .take(num)
        {
            let width = if i == 0 { unit + extra } else { unit };
            let active = self.mode == i;
            let tab = subtle(row().relative().h(height - 10.).w(width).justify_center().gap(if wide {
                9.
            } else {
                6.
            }))
            .child(ico(symbol, size + 4., INK))
            .child(txt(name, size, INK, if active { 640 } else { 520 }))
            .when(active, |d| d.child(pos(10., height - 15., width - 20., 3.).rounded(2.).bg(c(LILAC))));
            tabs = tabs.child(action(tab, v, ("mode", i), move |s| s.mode(i)));
        }
        // Only the compact layouts need to offset tabs for the macOS controls.
        // Wide toolbars also include the routing and studio settings buttons.
        let offset = if self.title_inset == 0. || wide {
            0.
        } else if snug {
            27.
        } else {
            10.
        };
        let tab_x = (w - span) * 0.5 + offset;
        let header = header
            .child(tabs.absolute().left(tab_x))
            .when(wide, |d| d.child(pos(tab_x - 24., (height - 22.) * 0.5, 1., 22.).child(divider(22.))));
        let (undo, redo) = match self.mode {
            0 => (!self.design.undo.is_empty(), !self.design.redo.is_empty()),
            3 => (!self.lab.undo.is_empty(), !self.lab.redo.is_empty()),
            _ => (!self.history.is_empty(), !self.redo.is_empty()),
        };
        for (id, symbol, can_edit, forward) in [("undo", BACK, undo, false), ("redo", NEXT, redo, true)] {
            let button = toolbar_icon(symbol);
            end = end.child(if can_edit {
                action(button, v, id, move |s| s.history(forward))
            } else {
                button.id(id).opacity(0.53).block_mouse()
            });
        }
        if matches!(self.mode, 1 | 2) {
            end = end.child(action(toolbar_icon(EXPORT), v, "export", Nova::export));
        }
        end = end
            .child(divider(size + 4.).mx(6.))
            .child(play_control(v, "run-game", size, !snug || self.mode == 0))
            .child(menu(
                subtle(row().h(36.).px(6.))
                    .child(ico(
                        "M3 7L12 2L21 7V17L12 22L3 17ZM3 7L12 12L21 7M12 12V22M8 4L17 9",
                        size + 5.,
                        INK,
                    ))
                    .child(txt(tr("打包", "Build"), size, INK, 550))
                    .child(ico(DOWN, size, INK)),
                v,
                "package",
                Menu::Package,
            ));
        header.child(end.absolute().right(14.))
    }
    fn gallery(&mut self, v: &Entity<Self>, w: f32, h: f32) -> Div {
        let mut panel = glass(pos(12., 60., w, h), 0.91).child(
            pos(17., 14., w - 34., 32.)
                .flex_row()
                .justify_between()
                .items_center()
                .child(title(tr("素材库", "Assets")))
                .child(menu(ico_btn(PLUS), v, "add", Menu::Add)),
        );
        let mut tabs = row().absolute().left(17.).top(58.).gap(6.);
        for (i, label) in [tr("全部", "All"), tr("图片", "Art"), tr("模型", "Models")].iter().enumerate()
        {
            let on = i == self.filter;
            tabs = tabs.child(action(
                chip((w - 46.) / 3., 29., if on { ACTIVE } else { PANEL }).child(txt(
                    *label,
                    13.,
                    if on { LILAC } else { MUTED },
                    550,
                )),
                v,
                ("filter", i),
                move |s| {
                    s.filter = i;
                    s.page = 0;
                    Ok(())
                },
            ));
        }
        panel = panel.child(tabs);
        let tile = (w - 43.) * 0.5;
        let rows = ((h - 202.) / (tile + 27.)).floor().clamp(2., 4.) as usize;
        let rows = if h >= 629. { rows.max(3) } else { rows };
        self.page_size = rows * 2;
        let files: Vec<_> = self.filtered().into_iter().cloned().collect();
        let pages = files.len().div_ceil(self.page_size).max(1);
        self.page = self.page.min(pages - 1);
        let th = ((h - 216.) / rows as f32 - 34.).min(tile * 1.08);
        for (idx, e) in files.iter().skip(self.page * self.page_size).take(self.page_size).enumerate() {
            let selected = e.file == self.current;
            let _ = self.ensure_loaded(&e.file);
            let art = Art {
                media: self.cache.get(&e.file).cloned(),
                camera: Camera { zoom: 1.06, ..Default::default() },
                main: false,
            };
            let file = e.file.clone();
            let tilebutton = div()
                .size_full()
                .rounded(10.)
                .overflow_hidden()
                .border_width(if selected { 2. } else { 1. })
                .border_color(c(if selected { LILAC } else { LINE }))
                .p(1.)
                .child(art);
            panel = panel.child(
                pos(16. + (tile + 11.) * (idx % 2) as f32, 107. + (th + 35.) * (idx / 2) as f32, tile, th)
                    .child(action(tilebutton, v, ("tile", idx), move |s| s.select(file.clone())))
                    .child(
                        pos(1., th + 6., tile, 18.)
                            .flex_row()
                            .items_center()
                            .gap(4.)
                            .child(ico(
                                if e.image { PHOTO } else { CUBE },
                                12.,
                                if selected { LILAC } else { MUTED },
                            ))
                            .child(txt(&e.name, 12., if selected { INK } else { 0xc6c7da }, 500)),
                    ),
            );
        }
        if files.is_empty() {
            panel = panel.child(pos(17., 124., w - 34., 48.).child(txt(
                tr("点击 + 或拖入素材", "Click + or drop files here"),
                13.,
                MUTED,
                400,
            )));
        }
        if pages > 1 {
            panel = panel.child(
                pos(15., h - 115., w - 30., 31.)
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(action(ico_btn("M14 6l-6 6 6 6"), v, "prev", |s| {
                        s.page = s.page.saturating_sub(1);
                        Ok(())
                    }))
                    .child(txt(format!("{} / {pages}", self.page + 1), 12., MUTED, 500))
                    .child(action(ico_btn("M10 6l6 6-6 6"), v, "next", move |s| {
                        s.page = (s.page + 1).min(pages - 1);
                        Ok(())
                    })),
            );
        }
        let terminal = div()
            .size(34.)
            .rounded(10.)
            .bg(c(ACTIVE))
            .items_center()
            .justify_center()
            .child(ico(CLI, 20., LILAC));
        let developer = row().gap(10.).child(terminal).child(
            v_flex().gap(3.).child(txt(tr("开发者工具", "Developer tools"), 13., INK, 600)).child(txt(
                "CLI   /   MCP",
                11.,
                MUTED,
                500,
            )),
        );
        let button = chip(w - 30., 60., FIELD)
            .rounded(13.)
            .px(12.)
            .justify_between()
            .child(developer)
            .child(ico("M9 5l7 7-7 7", 16., MUTED));
        panel.child(pos(15., h - 76., w - 30., 60.).child(menu(button, v, "developer", Menu::Developer)))
    }
    fn inspector(&self, v: &Entity<Self>, x: f32, w: f32, h: f32) -> Div {
        let width = w - 36.;
        let tight = h < 715.;
        let entry = self.entries.iter().find(|e| e.file == self.current);
        let mut panel = glass(pos(x, 60., w, h), 0.91)
            .child(
                pos(18., 14., width, 32.)
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(title(tr("素材属性", "Inspector")))
                    .child(action(ico_btn(SLIDERS), v, "settings", Nova::show_preferences)),
            )
            .child(
                pos(18., 60., width, 69.)
                    .rounded(11.)
                    .bg(c(FIELD))
                    .flex_row()
                    .items_center()
                    .px(13.)
                    .gap(12.)
                    .child(ico(if self.is_model() { CUBE } else { PHOTO }, 22., LILAC))
                    .child(
                        v_flex()
                            .w(width - 62.)
                            .gap(5.)
                            .child(txt(
                                entry.map_or(tr("未选择素材", "No asset selected"), |e| {
                                    e.name.as_str()
                                }),
                                14.,
                                INK,
                                600,
                            ))
                            .child(txt(
                                if let Some(m) = self.spec() {
                                    tr_format!(
                                        "OP Studio   ·   {} 个部件",
                                        "OP Studio   ·   {} parts",
                                        m.parts.len()
                                    )
                                } else if self.is_model() {
                                    tr("导入模型", "Imported model").into()
                                } else {
                                    tr("图像", "Image").into()
                                },
                                12.,
                                MUTED,
                                500,
                            )),
                    ),
            );
        let y = 149.;
        panel = panel.child(pos(18., y, width, 1.).bg(c(LINE)));
        if let Some(m) = self.spec() {
            let part = &m.parts[self.active];
            let mut section = pos(18., y + 13., width, if tight { 273. } else { 309. })
                .flex_col()
                .gap(if tight { 7. } else { 10. });
            let transform =
                [tr("位置", "Position"), tr("旋转", "Rotation"), tr("尺寸", "Size")][self.transform];
            section = section
                .child(
                    row()
                        .w(width)
                        .justify_between()
                        .child(txt(tr("部件属性", "Part"), 15., INK, 650))
                        .child(action(
                            row()
                                .h(22.)
                                .child(ico("M5 6h14M8 6V4h8v2M7 6l1 14h8l1-14M10 9v8M14 9v8", 15., MUTED))
                                .child(txt(tr("移除", "Remove"), 11., MUTED, 500)),
                            v,
                            "remove",
                            |s| s.remove_part(),
                        )),
                )
                .child(menu(pick(width, &part.id, LAYERS), v, "part", Menu::Part))
                .child(row().w(width).justify_between().child(txt(transform, 12., MUTED, 500)).child(txt(
                    if self.transform == 1 {
                        tr("角度 °", "Degrees °")
                    } else {
                        tr("OP 单位", "OP units")
                    },
                    11.,
                    MUTED,
                    450,
                )));
            let values = [part.at, part.rotate, part.size][self.transform];
            for (i, axis) in ["X", "Y", "Z"].iter().enumerate() {
                let inner = row()
                    .w(width - 30.)
                    .h(29.)
                    .justify_between()
                    .bg(c(FIELD))
                    .rounded(7.)
                    .border_1()
                    .border_color(c(LINE))
                    .child(action(
                        div()
                            .w(32.)
                            .h(28.)
                            .items_center()
                            .justify_center()
                            .child(ico("M5 12h14", 14., MUTED)),
                        v,
                        ("minus", i),
                        move |s| s.nudge(i, -1.),
                    ))
                    .child(txt(format!("{:.2}", values[i]), 13., INK, 500))
                    .child(action(
                        div().w(32.).h(28.).items_center().justify_center().child(ico(PLUS, 14., MUTED)),
                        v,
                        ("plus", i),
                        move |s| s.nudge(i, 1.),
                    ));
                section = section.child(
                    row()
                        .w(width)
                        .justify_between()
                        .child(txt(*axis, 13., [0xff7a83, 0x69dfbb, 0x739aff][i], 650))
                        .child(inner),
                );
            }
            section = section.child(line(width)).child(
                row()
                    .w(width)
                    .justify_between()
                    .child(txt(tr("颜色", "Color"), 12., MUTED, 500))
                    .child(txt(part.color.to_uppercase(), 12., MUTED, 500)),
            );
            let mut palette = row().w(width).justify_between().gap(2.);
            for (i, col) in PALETTE.into_iter().enumerate() {
                let hex = format!("#{col:06x}");
                let chosen = part.color.eq_ignore_ascii_case(&hex);
                let swatch = div()
                    .size(28.)
                    .p(2.)
                    .rounded_full()
                    .border_width(if chosen { 2. } else { 1. })
                    .border_color(c(if chosen { 0xc6a7ff } else { 0x414357 }))
                    .child(div().size_full().rounded_full().bg(c(col)));
                palette =
                    palette.child(action(swatch, v, ("swatch", i), move |s| s.patch(json!({"color":hex}))));
            }
            panel = panel.child(section.child(palette));
        } else if let Some(crate::art::Media::Imported(mesh)) = self.cache.get(&self.current) {
            panel = panel.child(
                pos(18., y + 15., width, 240.)
                    .flex_col()
                    .gap(14.)
                    .child(title(tr("导入模型", "Imported model")))
                    .child(txt(&self.current, 14., INK, 550))
                    .child(txt(
                        tr_format!(
                            "{} 个网格   ·   {} 个三角面",
                            "{} meshes   ·   {} triangles",
                            mesh.pieces.len(),
                            mesh.triangles
                        ),
                        13.,
                        MUTED,
                        500,
                    ))
                    .child(txt(
                        tr_format!(
                            "{} 个动画片段   ·   静态预览",
                            "{} clips   ·   Static preview",
                            mesh.clips
                        ),
                        13.,
                        MUTED,
                        500,
                    ))
                    .child(action(
                        chip(width, 38., FIELD).child(ico(SWORD, 16., LILAC)).child(txt(
                            tr("用作 3D 玩家角色", "Use as 3D player"),
                            13.,
                            INK,
                            550,
                        )),
                        v,
                        "bind-import",
                        |s| {
                            let file = s.current.clone();
                            anyhow::ensure!(
                                !s.design.flat,
                                tr("请在游戏设计里切换到 3D", "Switch to 3D in Design first")
                            );
                            s.mode(3)?;
                            s.lab.edit(&s.lib, |r| r.model = file)?;
                            s.load_actors()?;
                            s.note(tr(
                                "已绑定为玩家模型，试玩后可应用脚本",
                                "Player model set. Playtest before applying the script.",
                            ));
                            Ok(())
                        },
                    )),
            );
        } else {
            let mut settings =
                pos(18., y + 18., width, 170.).flex_col().gap(16.).child(title(tr("图片素材", "Image")));
            if let Some(crate::art::Media::Photo(bytes, _, _)) = self.cache.get(&self.current) {
                let meta = image::ImageReader::new(std::io::Cursor::new(&**bytes))
                    .with_guessed_format()
                    .ok()
                    .and_then(|r| r.into_dimensions().ok())
                    .unwrap_or_default();
                settings = settings
                    .child(txt(&self.current, 13., INK, 500))
                    .child(txt(
                        format!("{} × {} px    ·    {:.2} MB", meta.0, meta.1, bytes.len() as f32 / 1e6),
                        13.,
                        MUTED,
                        500,
                    ))
                    .child(action(
                        chip(width, 35., FIELD).child(ico(CUBE, 15., LILAC)).child(txt(
                            tr("用作建模参考", "Use as model reference"),
                            13.,
                            INK,
                            500,
                        )),
                        v,
                        "refer",
                        |s| {
                            s.mode = 2;
                            s.reference = true;
                            s.typing = true;
                            Ok(())
                        },
                    ));
            }
            panel = panel.child(settings);
        }
        let external = if self.spec().is_some() {
            tr("在 OP Studio 中编辑", "Edit in OP Studio")
        } else if self.is_model() {
            tr("在文件夹中显示", "Show in folder")
        } else {
            tr("打开原始图片", "Open original image")
        };
        panel.child(
            pos(18., h - 58., width, 40.).child(action(
                chip(width, 40., FIELD)
                    .border_color(c(0x736091))
                    .child(ico(OPEN, 16., LILAC))
                    .child(txt(external, 13., INK, 600)),
                v,
                "open-op",
                |s| s.open_op(),
            )),
        )
    }
}
impl Render for Nova {
    fn render(&mut self, win: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let v = cx.entity();
        let (w, h) = win.viewport_size();
        if self.guidelines.is_some() {
            return self.rules_screen(&v, w, h);
        }
        if self.preferences.is_some() {
            return self.preferences_screen(&v, w, h);
        }
        if self.center.is_some() {
            return self.center_screen(&v, w, h);
        }
        if self.existing.is_some() {
            return self.existing_screen(&v, w, h);
        }
        if let Some(session) = &self.session {
            return self.play_screen(&v, w, h, session);
        }
        if self.arena.is_some() {
            return self.survival_screen(&v, w, h);
        }
        if self.in_workspace() {
            let mut root = self.workspace_screen(&v, w, h);
            if self.panel.open {
                root = root.child(self.dispatch_page(&v, w, h));
            }
            if let Some(m) = self.menu {
                root = root.child(self.popup(&v, m, w, h));
            }
            return root;
        }
        let left = (0.194 * w).clamp(224., 302.).floor();
        let right = (0.211 * w).clamp(270., 325.).floor();
        let center = if self.mode == 0 { (w - 40.).min(800.) } else { w - right - left - 24. };
        let side = h - 72.;
        let viewport = if self.immersive {
            Rect::xywh(0., 0., w, h)
        } else {
            Rect::xywh(left + 12., 60., center, h - 192.)
        };
        let mut root = if self.mode == 0 {
            self.design_screen(&v, w, h)
        } else if self.mode == 3 {
            self.combat_screen(&v, w, h)
        } else {
            let mut root = div()
                .size_full()
                .bg(c(BG))
                .child(crate::backdrop::Backdrop {
                    viewport,
                    model: self.is_model(),
                    focused: self.immersive,
                })
                .child(self.stage(&v, viewport.origin.x, viewport.size.x, viewport.size.y));
            if !self.immersive {
                let dock = (center - 30.).min(860.);
                root = root
                    .child(self.bar(&v, w))
                    .child(self.gallery(&v, left, side))
                    .child(self.inspector(&v, w - 12. - right, right, side))
                    .child(self.composer(&v, viewport.origin.x + (center - dock) * 0.5, h - 119., dock));
            }
            root
        };
        if self.panel.open {
            root = root.child(self.dispatch_page(&v, w, h));
        }
        let message = if let Some((_, since)) = &self.busy {
            if self.batch_running {
                tr_format!(
                    "制作清单运行中   ·   {} s",
                    "Running queue   ·   {} s",
                    since.elapsed().as_secs()
                )
            } else {
                tr_format!(
                    "正在处理    {} s   ·   可以继续编辑其他素材",
                    "Working   ·   {} s   ·   You can edit other assets",
                    since.elapsed().as_secs()
                )
            }
        } else {
            self.status.clone()
        };
        if !message.is_empty() {
            let top = if self.panel.open {
                h - 39.
            } else if self.mode == 0 {
                h - 40.
            } else if self.mode == 3 && self.lab.authored {
                // Keep notices clear of the skill buttons, log and energy bar.
                if self.immersive { 139. } else { 171. }
            } else if self.immersive {
                h - 120.
            } else {
                h - 165.
            };
            root = root.child(
                pos((w - center + 32.) * 0.5, top, center - 32., 34.)
                    .id("studio-notice")
                    .bg(c(PANEL))
                    .border_1()
                    .border_color(c(LINE))
                    .rounded(9.)
                    .px(12.)
                    .items_center()
                    .justify_center()
                    .child(txt(&message, 12., if self.alert { 0xff9987 } else { LILAC }, 500)),
            );
        }
        if let Some(m) = self.menu {
            root = root.child(self.popup(&v, m, w, h))
        }
        root
    }
}
