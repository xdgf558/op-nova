//! The project center owns the whole viewport, including a fixed action area.
//! Reuse the editor's drawing primitives so all controls work in offscreen tests.
use super::*;
use crate::{
    center::{Center, Form, Op},
    i18n::{self, Language},
};

const STAR: &str = "M12 3l2.8 5.8 6.3 1-4.6 4.4 1.1 6.3-5.6-3-5.6 3 1.1-6.3L3 9.8l6.3-1z";
const PREV: &str = "M15 5l-7 7 7 7";
const FORWARD: &str = "M9 5l7 7-7 7";
const CHECK: &str = "M4 12l5 5L20 6";
const COPY: &str = "M8 8h13v13H8zM16 8V3H3v13h5";
const ANCHOR: &str =
    "M9 5a3 3 0 1 0 6 0a3 3 0 1 0 -6 0M12 8v13M7 11h10M2 14l3 1M22 14l-3 1M2 14q10 14 20 0";

pub(super) fn button(label: &str, width: f32, kind: u32, glyph: &'static str) -> Div {
    let b = chip(width, 36., kind).gap(7.);
    let b = if glyph.is_empty() {
        b
    } else {
        b.child(ico(glyph, 16., if kind == FIELD { LILAC } else { on_fill(kind) }))
    };
    b.child(txt(label, 13., on_fill(kind), 590))
}

fn actions_per_row(width: f32) -> usize {
    if width >= 683. {
        7
    } else if width >= 395. {
        4
    } else {
        3
    }
}
pub(super) fn tail(s: &str, width: f32) -> String {
    let mut size = 0.;
    for (i, ch) in s.char_indices().rev() {
        size += if ch.is_ascii() { 7.9 } else { 14. };
        if size > width - 15. {
            return format!("…{}", &s[i + ch.len_utf8()..]);
        }
    }
    s.into()
}

fn template(i: usize) -> (&'static str, &'static str, &'static str) {
    match i {
        0 => (BOOK, tr("空白项目", "Blank project"), tr("从设计稿开始", "Start with a design brief")),
        1 => (
            PHOTO,
            tr("轨道防线 · 2D", "Orbital Defense · 2D"),
            tr("回合战斗与精灵", "Turn-based combat with sprites"),
        ),
        2 => (
            CUBE,
            tr("轨道防线 · 3D", "Orbital Defense · 3D"),
            tr("回合战斗与模型", "Turn-based combat with models"),
        ),
        3 => (GLOBE, tr("四号地堡", "Bunker Four"), tr("Web 试玩与地图工坊", "Web player and map editor")),
        4 => (SWORD, tr("星潮突围", "Star Surge"), tr("实时生存与升级", "Survival and upgrades")),
        5 => (ANCHOR, tr("潮汐港", "Harbor Shift"), tr("备货与海运委托", "Stock and ship orders")),
        _ => unreachable!(),
    }
}

pub(super) fn kind(id: &str) -> &'static str {
    match id {
        "battle" => tr("回合战斗", "Battle"),
        "world" => tr("棋盘", "World"),
        "story" => tr("剧情", "Story"),
        "script" => tr("实时脚本", "Script"),
        "gallery" => tr("素材库", "Gallery"),
        "survival" => tr("生存", "Survival"),
        _ => tr("空白", "Blank"),
    }
}

impl Nova {
    pub(super) fn center_screen(&mut self, v: &Entity<Self>, w: f32, h: f32) -> Div {
        let wide = w >= 820.;
        let width = (w - if wide { 90. } else { 32. }).clamp(300., 980.);
        let height = (h - 112.).clamp(410., 696.);
        let x = (w - width) * 0.5;
        let y = 60. + (h - 96. - height) * 0.5;
        let mut root = div()
            .size_full()
            .bg(c(BG))
            .child(
                if self
                    .center
                    .as_ref()
                    .is_some_and(|center| center.items.is_empty() && center.form.is_none())
                {
                    studio_sky::ambient(w, h)
                } else {
                    studio_sky::scene(w, h, 0, None, 0.22)
                },
            )
            .child(pos(0., 0., w, h).bg(Color::rgba_u8(10, 10, 30, 0.14)));
        let gap = if width > 600. { 28. } else { 16. };
        let inner = width - 2. * gap;
        let action_rows = 7_usize.div_ceil(actions_per_row(inner));
        let list_height = height - 214. - (action_rows - 1) as f32 * 44.;
        let page_size = ((list_height / 62.).floor() as usize).max(1);
        let center = self.center.as_mut().unwrap();
        center.page_size = page_size;
        let center = self.center.as_ref().unwrap();
        if let Some(ticket) = &center.recovery {
            let width = width.min(580.);
            let x = (w - width) / 2.;
            let y = (h - 284.) / 2.;
            let message = if center.worker.is_some() {
                tr("正在回退…", "Rolling back…")
            } else {
                &self.status
            };
            return root.child(
                pos(x, y, width, 284.)
                    .bg(c(PANEL))
                    .border_1()
                    .border_color(c(LINE))
                    .rounded(16.)
                    .child(pos(20., 24., width - 40., 30.).child(txt(
                        tr("上次恢复未完成", "Interrupted restore"),
                        19.,
                        INK,
                        650,
                    )))
                    .child(pos(20., 65., width - 40., 23.).child(txt(
                        tail(&ticket.path.to_string_lossy(), width - 39.),
                        13.,
                        LILAC,
                        490,
                    )))
                    .child(
                        pos(20., 102., width - 40., 51.).child(
                            v_flex()
                                .gap(6.)
                                .child(txt(
                                    tr("请先回退，再打开项目。", "Roll back to open this project."),
                                    14.,
                                    INK,
                                    520,
                                ))
                                .child(txt(
                                    tr("遇到冲突时将保留外部编辑。", "Conflicting edits will be kept."),
                                    14.,
                                    MUTED,
                                    480,
                                )),
                        ),
                    )
                    .child(
                        pos(20., 162., width - 40., 45.)
                            .overflow_hidden()
                            .child(txt(message, 13., 0xffa58b, 490)),
                    )
                    .child(
                        pos(20., 224., width - 40., 38.)
                            .justify_between()
                            .child(action(
                                button(tr("取消", "Cancel"), 90., FIELD, ""),
                                v,
                                "recover-cancel",
                                Nova::leave_center,
                            ))
                            .child(action(
                                button(tr("回退并打开", "Roll back & open"), 162., PRIMARY, ROTATE),
                                v,
                                "recover-confirm",
                                Nova::start_recovery,
                            )),
                    ),
            );
        }
        let form = center.form.as_ref();
        let header = row()
            .absolute()
            .top(0.)
            .left(0.)
            .w(w)
            .h(60.)
            .pl(self.title_inset + 18.)
            .pr(20.)
            .bg(title_tint())
            .justify_between()
            .child(studio_brand(w > 540.))
            .child(
                row()
                    .gap(if w < 539. { 4. } else { 12. })
                    .child(settings_ui::gear(v))
                    .child(action(
                        subtle(row().h(34.).px(8.))
                            .child(ico(GLOBE, 16., MUTED))
                            .when(w >= 470., |d| d.child(txt(tr("English", "中文"), 13., INK, 530))),
                        v,
                        "center-language",
                        |s| {
                            i18n::select(if i18n::english() {
                                Language::Chinese
                            } else {
                                Language::English
                            })?;
                            s.typing = s.center.as_ref().unwrap().form.is_some();
                            s.status.clear();
                            Ok(())
                        },
                    ))
                    .child(action(
                        button(
                            if center.home {
                                tr("设计实验室", "Design Lab")
                            } else {
                                tr("返回编辑器", "Back to editor")
                            },
                            if w > 540. { 152. } else { 126. },
                            FIELD,
                            BACK,
                        ),
                        v,
                        "center-leave",
                        |s| {
                            s.center.as_mut().unwrap().form = None;
                            s.leave_center()
                        },
                    )),
            );
        root = root.child(header);
        let mut panel = glass(pos(x, y, width, height), 0.87).id("center-panel").overflow_hidden();
        let top = if let Some(form) = form {
            row()
                .w(inner)
                .h(40.)
                .justify_between()
                .child(
                    row()
                        .gap(13.)
                        .child(action(ico_btn(PREV), v, "center-back", Nova::leave_center))
                        .child(txt(form.action.label(), 23., INK, 680)),
                )
                .child(action(
                    button(tr("打开文件夹", "Open folder"), 138., FIELD, FOLDER),
                    v,
                    "center-choose",
                    |s| s.choose(true),
                ))
        } else {
            row()
                .w(inner)
                .h(40.)
                .justify_between()
                .child(txt(
                    tr("项目中心", "Project center"),
                    if width < 565. { 18. } else { 24. },
                    INK,
                    680,
                ))
                .child(
                    row()
                        .gap(10.)
                        .child(action(
                            button(
                                if width < 565. {
                                    tr("打开", "Open")
                                } else {
                                    tr("打开文件夹", "Open folder")
                                },
                                if width < 565. { 81. } else { 139. },
                                FIELD,
                                FOLDER,
                            ),
                            v,
                            "center-choose",
                            |s| s.choose(true),
                        ))
                        .child(action(
                            button(
                                if width < 565. { tr("新建", "New") } else { Op::Create.label() },
                                if width < 565. { 74. } else { 140. },
                                PRIMARY,
                                PLUS,
                            ),
                            v,
                            "center-new",
                            |s| s.center_form(Op::Create),
                        )),
                )
        };
        panel = panel
            .child(pos(gap, 23., inner, 40.).child(top))
            .child(pos(gap, 82., inner, 1.).child(line(inner)));
        panel = if let Some(form) = form {
            panel.child(self.form_screen(v, form, inner, height - 106., gap))
        } else {
            panel.child(self.recent_screen(v, center, inner, height - 106., gap))
        };
        let working = center.worker.is_some();
        let msg = if working {
            tr("正在处理项目文件…", "Working on project files…")
        } else {
            self.status.as_str()
        };
        let mut panel = panel.when(working, |d| d.opacity(0.65));
        if !msg.is_empty() {
            panel = panel.child(
                pos(gap, height - 29., inner, 22.).overflow_hidden().items_center().child(txt(
                    tail(msg, inner),
                    12.,
                    if self.alert { 0xffad99 } else { LILAC },
                    520,
                )),
            );
        }
        root.child(panel)
    }

    fn starter_games(&self, v: &Entity<Self>, w: f32, h: f32) -> Div {
        let compact = w < 850.;
        let height = (h - if compact { 332. } else { 166. }).clamp(154., 322.);
        let mut body = pos(0., 0., w, h).child(pos(0., 5., w, 24.).child(txt(
            tr("从示例开始", "Start with an example"),
            15.,
            MUTED,
            580,
        )));
        let choose = |i: usize| {
            move |s: &mut Nova| {
                s.center_form(Op::Create)?;
                let f = s.center.as_mut().unwrap().form.as_mut().unwrap();
                f.name = template(i).1.into();
                f.template = i;
                Ok(())
            }
        };
        let mut feature = pos(0., 41., w, height).overflow_hidden().rounded(16.).child(studio_sky::scene(
            w,
            height,
            0,
            None,
            if compact { 0.34 } else { 0.06 },
        ));
        let left = if compact { 18. } else { 28. };
        let y = height - 145.;
        feature = feature
            .child(pos(left, y, w - 2. * left, 36.).child(txt(
                tr("轨道防线", "Orbital Defense"),
                27.,
                INK,
                700,
            )))
            .child(pos(left, y + 44., w - 2. * left, 26.).child(txt(
                tr("回合战斗 · 技能与敌人波次", "Turn-based combat · Skills and waves"),
                14.,
                0xf3f1ff,
                520,
            )))
            .child(
                pos(left, y + 82., w - 2. * left, 38.).child(
                    row()
                        .gap(10.)
                        .child(action(
                            button(tr("新建 2D", "New 2D"), 114., PRIMARY, PHOTO),
                            v,
                            ("starter", 1),
                            choose(1),
                        ))
                        .child(action(
                            button(tr("新建 3D", "New 3D"), 114., FIELD, CUBE),
                            v,
                            ("starter", 2),
                            choose(2),
                        )),
                ),
            );
        body = body.child(feature);
        let card_w = if compact { w } else { (w - 28.) / 3. };
        for i in 3..=5 {
            let (icon, name, hint) = template(i);
            let index = (i - 3) as f32;
            let dx = if compact { 0. } else { index * (card_w + 14.) };
            let dy = height + 56. + if compact { index * 86. } else { 0. };
            let item = row()
                .w(card_w)
                .h(76.)
                .px(14.)
                .gap(10.)
                .rounded(9.)
                .border_1()
                .bg(c(FIELD))
                .border_color(c(LINE))
                .hover(|d| d.bg(c(ACTIVE)))
                .child(ico(icon, 24., LILAC))
                .child(v_flex().gap(4.).child(txt(name, 16., INK, 640)).child(txt(hint, 13., MUTED, 490)))
                .child(div().flex_1())
                .child(ico(FORWARD, 17., LILAC));
            body = body.child(pos(dx, dy, card_w, 76.).child(action(item, v, ("starter", i), choose(i))));
        }
        body
    }

    fn recent_screen(&self, v: &Entity<Self>, center: &Center, w: f32, h: f32, gap: f32) -> Div {
        let compact = w < 579.;
        let mut body = pos(gap, 96., w, h);
        let n = center.items.len();
        if n == 0 {
            return body.child(self.starter_games(v, w, h));
        }
        let size = center.page_size;
        let page = center.selected / size;
        let pages = n.div_ceil(size);
        let pager = row()
            .gap(9.)
            .child(action(ico_btn(PREV).when(page == 0, |d| d.opacity(0.42)), v, "center-prev", move |s| {
                let c = s.center.as_mut().unwrap();
                if page > 0 {
                    c.selected = (page - 1) * size;
                }
                Ok(())
            }))
            .child(txt(format!("{} / {}", page + 1, pages), 13., INK, 520))
            .child(action(
                ico_btn(FORWARD).when(page + 1 >= pages, |d| d.opacity(0.42)),
                v,
                "center-next",
                move |s| {
                    let c = s.center.as_mut().unwrap();
                    if page + 1 < pages {
                        c.selected = (page + 1) * size;
                    }
                    Ok(())
                },
            ));
        body = body.child(
            pos(0., 0., w, 34.).child(
                row()
                    .w(w)
                    .justify_between()
                    .child(txt(tr_format!("最近项目   {n}", "Recent projects   {n}"), 14., MUTED, 600))
                    .child(pager),
            ),
        );
        for (r, item) in center.items.iter().skip(page * size).take(size).enumerate() {
            let index = r + page * size;
            let selected = center.selected == index;
            let col = if item.favorite { 0xffcc77 } else { MUTED };
            let detail = if item.missing {
                tr("路径失效", "Missing").into()
            } else if item.kind == "existing" {
                tr("本机检查与继续开发", "Inspect and continue").into()
            } else {
                format!("{}  ·  {}", item.dimension, kind(&item.kind))
            };
            let version = if item.kind == "existing" {
                tr("已有游戏", "Existing")
            } else if item.id.is_some() {
                "0.5"
            } else {
                tr("旧版", "Legacy")
            };
            let available = (w - if compact { 118. } else { 304. }).max(96.);
            let label = if item.missing { tr("路径失效", "Missing") } else { version };
            let d = row()
                .w(w)
                .h(58.)
                .gap(11.)
                .px(12.)
                .rounded(9.)
                .border_1()
                .border_color(c(if selected { LILAC } else { LINE }))
                .bg(c(if selected { ACTIVE } else { FIELD }))
                .hover(|s| s.bg(c(0x353452)))
                .child(ico(if item.favorite { STAR } else { FOLDER }, 19., col))
                .child(
                    v_flex()
                        .w(available)
                        .gap(3.)
                        .overflow_hidden()
                        .child(txt(short(&item.name, (available / 14.) as usize), 15., INK, 600))
                        .child(txt(tail(&item.path.to_string_lossy(), available), 12., 0xb9bad3, 450)),
                )
                .child(div().flex_1())
                .when(!compact, |d| d.child(div().w(127.).child(txt(detail, 13., MUTED, 500))))
                .child(div().w(57.).child(txt(
                    label,
                    13.,
                    if item.missing { 0xffad99 } else { LILAC },
                    550,
                )));
            body = body.child(pos(0., 43. + r as f32 * 62., w, 58.).child(action(
                d,
                v,
                ("center-item", index),
                move |s| {
                    s.center.as_mut().unwrap().selected = index;
                    s.status.clear();
                    Ok(())
                },
            )));
        }
        let item = center.current().unwrap();
        let mut actions = vec![];
        actions.push(action(
            button(
                if item.favorite { tr("取消收藏", "Unpin") } else { tr("收藏", "Pin") },
                if compact { 82. } else { 95. },
                FIELD,
                if compact { "" } else { STAR },
            ),
            v,
            "center-pin",
            |s| s.center.as_mut().unwrap().edit_recent(true),
        ));
        if !item.missing && item.kind != "existing" {
            if item.id.is_some() {
                actions.push(action(button(Op::Rename.label(), 85., FIELD, ""), v, "center-rename", |s| {
                    s.center_form(Op::Rename)
                }));
                actions.push(action(
                    button(Op::Duplicate.label(), 91., FIELD, ""),
                    v,
                    "center-copy",
                    |s| s.center_form(Op::Duplicate),
                ));
            } else {
                actions.push(action(
                    button(Op::Upgrade.label(), 116., FIELD, ""),
                    v,
                    "center-upgrade",
                    |s| s.center_form(Op::Upgrade),
                ));
            }
            actions.push(action(button(Op::Backup.label(), 86., FIELD, ""), v, "center-backup", |s| {
                s.center_form(Op::Backup)
            }));
        }
        if !item.missing {
            actions.push(action(
                button(tr("检查", "Check"), 75., FIELD, ""),
                v,
                "center-check",
                Nova::center_check,
            ));
        }
        actions.push(action(
            button(tr("移出列表", "Forget"), 84., FIELD, ""),
            v,
            "center-forget",
            |s| {
                s.center.as_mut().unwrap().edit_recent(false)?;
                s.note(tr("已移出列表，项目文件保留在原处", "Removed from the list. Project files kept."));
                Ok(())
            },
        ));
        if !item.missing {
            actions.push(action(
                button(tr("打开", "Open"), 95., PRIMARY, OPEN),
                v,
                "center-open",
                Nova::center_open,
            ));
        }
        let count = actions_per_row(w);
        let mut y = h - 63. - (actions.len().div_ceil(count) - 1) as f32 * 44.;
        let mut it = actions.into_iter();
        while it.len() > 0 {
            body = body.child(pos(0., y, w, 36.).child(row().gap(7.).children(it.by_ref().take(count))));
            y += 44.;
        }
        body
    }
}

impl Nova {
    fn form_screen(&self, v: &Entity<Self>, form: &Form, w: f32, h: f32, gap: f32) -> Div {
        let new = form.action == Op::Create;
        let rename = form.action == Op::Rename;
        let stack = w < 677.;
        let columns = if stack { 2 } else { 1 };
        let count = crate::workfile::manage::TEMPLATES.len();
        let rows = count.div_ceil(columns) as f32;
        let row_h = if stack { 48. } else { ((h - 110.) / rows - 7.).clamp(48., 65.) };
        let mut body = pos(gap, 102., w, h - 6.);
        if new {
            let tw = if stack { (w - 7.) * 0.5 } else { (w * 0.44).min(390.) };
            body = body.child(pos(0., 0., tw, 24.).child(txt(
                tr("游戏模板", "Game template"),
                14.,
                MUTED,
                570,
            )));
            for i in 0..count {
                let (glyph, name, hint) = template(i);
                let active = i == form.template;
                let label = match (stack && tw < 230., i) {
                    (true, 1) => tr("轨道防线 2D", "Orbit · 2D"),
                    (true, 2) => tr("轨道防线 3D", "Orbit · 3D"),
                    _ => name,
                };
                let mut tile = row()
                    .w(tw)
                    .h(row_h)
                    .px(if stack { 8. } else { 13. })
                    .gap(if stack { 6. } else { 12. })
                    .rounded(9.)
                    .border_1()
                    .border_color(c(if active { LILAC } else { LINE }))
                    .bg(c(if active { ACTIVE } else { FIELD }))
                    .hover(|s| s.bg(c(ACTIVE)))
                    .when(tw >= 150., |d| d.child(ico(glyph, 19., if active { LILAC } else { MUTED })));
                tile = tile
                    .child(
                        v_flex()
                            .gap(3.)
                            .child(txt(label, if stack { 13. } else { 15. }, INK, 600))
                            .when(!stack, |d| d.child(txt(hint, 13., 0xb8bbd4, 450))),
                    )
                    .child(div().flex_1())
                    .when(active, |d| d.child(ico(CHECK, 17., LILAC)));
                let tx = (i % columns) as f32 * (tw + 7.);
                let ty = 30. + (i / columns) as f32 * (row_h + 7.);
                body = body.child(pos(tx, ty, tw, row_h).child(action(
                    tile,
                    v,
                    ("center-template", i),
                    move |s| {
                        let f = s.center.as_mut().unwrap().form.as_mut().unwrap();
                        let automatic =
                            f.name == tr("我的游戏", "My game") || f.name == template(f.template).1;
                        if automatic {
                            f.name =
                                if i == 0 { tr("我的游戏", "My game").into() } else { name.into() };
                        }
                        f.template = i;
                        s.status.clear();
                        s.typing = true;
                        s.select_all = automatic;
                        Ok(())
                    },
                )));
            }
        }
        let x = if new && !stack { (w * 0.44).min(390.) + 42. } else { 0. };
        let top = if new && stack { 45. + rows * (row_h + 7.) } else { 0. };
        let width = w - x;
        let mut content = pos(x, top, width, (h - 72. - top).max(130.));
        let label = if rename {
            tr("项目显示名称", "Display name")
        } else if new {
            tr("项目名称", "Project name")
        } else {
            tr("新文件夹名称", "New folder name")
        };
        let input = if self.typing && !self.select_all {
            format!("{}{}│", form.name, self.composing)
        } else {
            form.name.clone()
        };
        content = content.child(pos(0., 0., width, 24.).child(txt(label, 14., MUTED, 570))).child(
            pos(0., 30., width, 43.).child(action(
                row()
                    .w(width)
                    .h(43.)
                    .px(12.)
                    .rounded(8.)
                    .bg(c(BG))
                    .border_1()
                    .border_color(c(if self.typing { LILAC } else { LINE }))
                    .child(
                        div()
                            .overflow_hidden()
                            .max_w(width - 28.)
                            .when(self.select_all, |d| d.bg(c(ACTIVE)))
                            .child(txt(tail(&input, width - 32.), 15., INK, 500)),
                    ),
                v,
                "center-name",
                |s| {
                    s.typing = true;
                    s.select_all = true;
                    Ok(())
                },
            )),
        );
        if !rename {
            let path = form.parent.to_string_lossy();
            content = content
                .child(pos(0., 96., width, 23.).child(txt(tr("保存位置", "Location"), 14., MUTED, 570)))
                .child(
                    pos(0., 125., width, 40.).child(
                        row()
                            .w(width)
                            .h(40.)
                            .gap(9.)
                            .child(div().w(width - 105.).overflow_hidden().child(txt(
                                tail(&path, width - 112.),
                                13.,
                                INK,
                                510,
                            )))
                            .child(action(
                                button(tr("选择", "Browse"), 93., FIELD, FOLDER),
                                v,
                                "center-browse",
                                |s| {
                                    if let Some(parent) = crate::platform::choose(true)? {
                                        s.center.as_mut().unwrap().form.as_mut().unwrap().parent = parent;
                                    }
                                    s.typing = true;
                                    Ok(())
                                },
                            )),
                    ),
                );
        }
        let (symbol, description) = match form.action {
            Op::Rename => (
                BOOK,
                tr("只改显示名称，文件夹位置和项目身份保持不变。", "Keeps the folder and project ID."),
            ),
            Op::Duplicate => {
                (COPY, tr("保留当前内容，为副本分配独立的项目身份。", "The copy gets a new project ID."))
            }
            Op::Upgrade => (
                LAYERS,
                tr(
                    "在新目录创建 0.5 副本，原项目保持不变。",
                    "Creates a separate 0.5 project and keeps the original.",
                ),
            ),
            Op::Backup => (
                EXPORT,
                tr(
                    "备份可编辑源码和资源，保留原项目身份。",
                    "Backs up source and assets with the same project identity.",
                ),
            ),
            Op::Create => (FOLDER, tr("将在所选位置创建同名文件夹。", "A new folder will use this name.")),
        };
        if h - top >= 330. || rename {
            let y = if rename { 106. } else { 195. };
            content = content.child(pos(0., y, width, 61.).child(
                row().gap(9.).child(ico(symbol, 16., LILAC)).child(div().w(width - 35.).child(txt(
                    description,
                    13.,
                    0xbabbda,
                    480,
                ))),
            ));
        }
        let primary = match form.action {
            Op::Create => tr("创建并打开", "Create & open"),
            Op::Rename => tr("保存名称", "Save name"),
            Op::Duplicate => tr("复制并打开", "Copy & open"),
            Op::Upgrade => tr("升级并打开", "Upgrade & open"),
            Op::Backup => tr("保存备份", "Save backup"),
        };
        body.child(content).child(
            pos(0., h - 68., w, 36.).child(
                row()
                    .w(w)
                    .justify_end()
                    .gap(12.)
                    .child(action(
                        button(tr("取消", "Cancel"), 92., FIELD, ""),
                        v,
                        "center-cancel",
                        Nova::leave_center,
                    ))
                    .child(action(
                        button(primary, 158., PRIMARY, if new { PLUS } else { CHECK }),
                        v,
                        "center-submit",
                        Nova::center_submit,
                    )),
            ),
        )
    }
}
