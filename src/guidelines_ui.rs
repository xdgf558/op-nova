use super::{center_ui::button, existing_ui::review_lines, *};
use crate::guidelines::{MAX_CHARS, Mode};
use std::ops::Range;

const MINT: u32 = 0x91e6bc;
const PINK: u32 = 0xffa49d;
const LEFT: &str = "M15 5l-7 7 7 7";
const RIGHT: &str = "M9 5l7 7-7 7";
const CHECK: &str = "M4 12l5 5L20 6";
const EDIT: &str = "M4 20l5-1 12-12-4-4L5 15zM14 6l4 4";
const TRASH: &str = "M4 6h16M9 6V3h6v3M6 6l1 15h10l1-15M10 10v7M14 10v7";

pub(super) fn button_rules(v: &Entity<Nova>, compact: bool) -> Div {
    action(
        subtle(row().h(32.).px(7.).gap(6.)).child(ico(BOOK, 16., LILAC)).child(txt(
            if compact { tr("总要求", "Rules") } else { tr("设计总要求", "Design rules") },
            13.,
            LILAC,
            580,
        )),
        v,
        "studio-rules",
        Nova::open_rules,
    )
}

pub(super) fn preview_button(v: &Entity<Nova>, kind: usize) -> Div {
    action(
        subtle(row().w(80.).h(30.).gap(4.).justify_center()).child(ico(BOOK, 15., LILAC)).child(txt(
            tr("本次要求", "Rules"),
            12.,
            LILAC,
            580,
        )),
        v,
        "preview-rules",
        move |s| s.preview_rules(kind),
    )
}

pub(super) struct Frame {
    pub root: Div,
    pub card: Div,
    pub pad: f32,
    pub inner: f32,
    pub start: f32,
    pub height: f32,
    pub footer: f32,
    pub small: bool,
}

impl Frame {
    pub fn new(
        size: (f32, f32),
        inset: f32,
        title: &str,
        subtitle: &str,
        badge: &str,
        warning: &str,
    ) -> Self {
        let (w, h) = size;
        let small = w < 650.;
        let short = h < 510.;
        let width = (w - if small { 24. } else { 60. }).min(954.);
        let pad = if small || short { 14. } else { 26. };
        let inner = width - 2. * pad;
        let y = if short { 58. } else { ((h - 680.) * 0.5).clamp(76., 120.) };
        let card_h = (h - y - if short { 6. } else { 24. }).min(700.);
        let footer = card_h - if short { 44. } else { 57. };
        let start = if short { 65. } else { 87. };
        let top = if short { 6. } else { 16. };
        let root = studio_sky::studio(w, h).child(
            pos(inset + 12., 0., w - inset - 28., 56.)
                .items_center()
                .justify_between()
                .child(studio_brand(!small))
                .child(txt(tr("工作站设置", "Studio settings"), 14., LILAC, 560)),
        );
        let mut card = glass(pos((w - width) / 2., y, width, card_h), 0.97)
            .child(
                pos(pad, top, inner, 31.)
                    .items_center()
                    .justify_between()
                    .child(txt(title, if small { 20. } else { 23. }, INK, 680))
                    .child(txt(badge, 13., LILAC, 600)),
            )
            .child(pos(pad, top + 33., inner, 23.).child(txt(
                subtitle,
                if small { 12. } else { 13. },
                MUTED,
                480,
            )));
        let mut height = footer - start - if short { 8. } else { 16. };
        if !warning.is_empty() {
            let limit = if small { 2 } else { 1 };
            let lines = review_lines(warning, inner);
            let alert_h = 20. * lines.len().min(limit) as f32;
            height -= alert_h + 4.;
            for (i, r) in lines.into_iter().take(limit).enumerate() {
                card = card.child(pos(pad, footer - alert_h - 5. + 20. * i as f32, inner, 20.).child(txt(
                    &warning[r],
                    12.,
                    PINK,
                    520,
                )));
            }
        }
        Self { root, card, pad, inner, start, height, footer, small }
    }
    pub fn finish(self, controls: Div) -> Div {
        self.root.child(self.card.child(pos(self.pad, self.footer, self.inner, 36.).child(controls)))
    }
}

fn pages(heights: &[f32], available: f32) -> Vec<Range<usize>> {
    let mut ranges = vec![];
    let (mut start, mut used) = (0, 0.);
    for (i, h) in heights.iter().enumerate() {
        if i > start && used + h > available {
            ranges.push(start..i);
            start = i;
            used = 0.;
        }
        used += h + 7.;
    }
    ranges.push(start..heights.len());
    ranges
}

// A long rule occupies one bounded row. The editor and consent viewer
// always use the full text, never this summary.
pub(super) fn preview(text: &str, width: f32) -> (String, bool) {
    let limit = (width / 16.).max(4.) as usize;
    let first = text.trim_start().lines().next().unwrap_or_default();
    let sample: String = first.chars().take(limit - 1).collect();
    let more = sample.len() != text.len();
    let mut label = sample.replace('\t', " ");
    if more {
        label.push('…');
    }
    (label, more)
}

impl Nova {
    pub(super) fn rules_screen(&mut self, v: &Entity<Self>, w: f32, h: f32) -> Div {
        let p = self.guidelines.as_mut().unwrap();
        let list = p.mode == Mode::List;
        let delete = matches!(p.mode, Mode::Delete(_));
        let review = matches!(p.mode, Mode::Review(_));
        let active = p.rules.iter().filter(|r| r.enabled).count();
        let badge = if list {
            tr_format!("启用 {active} / {}", "{active} of {} on", p.rules.len())
        } else if p.typing() {
            format!("{} / {MAX_CHARS}", p.draft.chars().count())
        } else {
            let n = p.draft.chars().count();
            tr_format!("{n} 字", "{n} chars")
        };
        let title = match p.mode {
            Mode::List => tr("设计总要求", "Design rules").to_owned(),
            Mode::Add => format!("{}  ·  {:02}", tr("新增要求", "New rule"), p.rules.len() + 1),
            Mode::Edit(i) => format!("{}  ·  {:02}", tr("编辑要求", "Edit rule"), i + 1),
            Mode::Delete(i) => format!("{}  ·  {:02}", tr("删除要求？", "Delete rule?"), i + 1),
            Mode::Review(_) if p.rules.is_empty() => tr("本次要求", "Task rules").to_owned(),
            Mode::Review(i) => {
                format!("{}  ·  {} / {}", tr("本次要求", "Task rules"), i + 1, p.rules.len())
            }
        };
        let summary;
        let sub = if delete {
            tr("所有项目都会移除这条要求", "Removes this rule for all projects.")
        } else if review {
            let (total, chars) = p.review_counts;
            let count = p.rules.len();
            summary = tr_format!(
                "本次选中 {count} / {total} 条已启用要求，共 {chars} 字",
                "Selected {count} of {total} enabled rules · {chars} chars"
            );
            &summary
        } else if p.saved {
            tr("上一条已保存，将按任务自动匹配。", "Saved. The rule will match tasks automatically.")
        } else if list {
            if w < 650. {
                tr(
                    "点「按需」可切换为始终带上。停用后不发送。",
                    "Switch Auto to Always. Disabled rules stay local.",
                )
            } else {
                tr(
                    "按需匹配当前任务。点击「按需」可改为始终带上，停用的要求不会发送。",
                    "Auto matches each task. Click Auto to include a rule every time. Disabled rules stay local.",
                )
            }
        } else if w < 650. {
            tr("首行写主题，方便匹配。请勿填写敏感信息。", "Start with a topic. Keep private details out.")
        } else {
            tr(
                "所有项目共用。首行可写主题，如「3D 建模要求」。选中的要求会发给模型，请勿填写敏感信息。",
                "Start with a topic like “3D modeling”. Matching rules go to the model across projects. Keep secrets out.",
            )
        };
        let mut f = Frame::new((w, h), self.title_inset, &title, sub, &badge, &self.status);
        let width = f.inner;
        let back = if list || review {
            tr("返回", "Back")
        } else if p.mode == Mode::Add && p.draft.is_empty() {
            tr("返回列表", "List")
        } else {
            tr("取消", "Cancel")
        };
        let mut footer = row().w(width).justify_between().child(action(
            button(back, if f.small { 84. } else { 100. }, FIELD, ""),
            v,
            "rules-back",
            Nova::rules_back,
        ));
        if review && p.rules.is_empty() {
            let empty = v_flex()
                .gap(9.)
                .items_center()
                .child(ico(BOOK, 24., LILAC))
                .child(txt(tr("本次不会附加设计要求", "No design rules for this task"), 15., INK, 600))
                .child(txt(
                    tr(
                        "可在设计总要求中将通用项设为始终带上",
                        "Mark shared rules as Always in Design rules.",
                    ),
                    12.,
                    MUTED,
                    450,
                ));
            f.card = f.card.child(
                pos(f.pad, f.start, width, f.height)
                    .bg(c(BG))
                    .rounded(14.)
                    .items_center()
                    .justify_center()
                    .child(empty),
            );
            return f.finish(footer);
        }
        if list {
            let summary_width = width - if f.small { 26. } else { 360. };
            let previews: Vec<_> = p.rules.iter().map(|r| preview(&r.text, summary_width)).collect();
            let heights: Vec<_> = previews
                .iter()
                .map(|(_, more)| {
                    let line = if f.small { 78. } else { 55. };
                    if *more { line + 17. } else { line }
                })
                .collect();
            let ranges = pages(&heights, f.height);
            p.pages = ranges.len();
            if let Some(i) = p.focus.take() {
                p.page = ranges.iter().position(|range| range.contains(&i)).unwrap_or(0);
            }
            p.page = p.page.min(p.pages - 1);
            let mut y = f.start;
            if p.rules.is_empty() {
                let mut empty = v_flex().gap(9.).items_center();
                empty = empty
                    .child(ico(BOOK, 24., LILAC))
                    .child(txt(tr("为所有游戏保存设计要求", "Set rules for all your games"), 15., INK, 600))
                    .child(txt(
                        tr("例如，长列表分页，操作按钮始终可见", "For example, keep controls visible."),
                        12.,
                        MUTED,
                        450,
                    ));
                f.card = f.card.child(
                    pos(f.pad, y, width, f.height)
                        .bg(c(BG))
                        .rounded(14.)
                        .items_center()
                        .justify_center()
                        .child(empty),
                );
            }
            for i in ranges[p.page].clone() {
                let rule = &p.rules[i];
                let color = if rule.enabled { MINT } else { MUTED };
                let num = txt(format!("{:02}", i + 1), 13., LILAC, 640);
                let toggle = action(
                    chip(71., 30., if rule.enabled { 0x1b3a39 } else { FIELD }).child(txt(
                        if rule.enabled { tr("已启用", "Enabled") } else { tr("已停用", "Disabled") },
                        12.,
                        color,
                        600,
                    )),
                    v,
                    ("rule-toggle", i),
                    move |s| s.rules_toggle(i),
                );
                let policy = action(
                    chip(78., 30., if rule.always { ACTIVE } else { FIELD }).child(txt(
                        if rule.always { tr("始终带上", "Always") } else { tr("按需", "Auto") },
                        12.,
                        if rule.enabled { LILAC } else { MUTED },
                        560,
                    )),
                    v,
                    ("rule-pin", i),
                    move |s| s.rules_pin(i),
                );
                let tools = row()
                    .gap(6.)
                    .child(policy)
                    .child(toggle)
                    .child(action(
                        button(tr("编辑", "Edit"), 62., FIELD, EDIT),
                        v,
                        ("rule-edit", i),
                        move |s| s.rules_start(Mode::Edit(i)),
                    ))
                    .child(action(ico_btn(TRASH), v, ("rule-delete", i), move |s| {
                        s.rules_start(Mode::Delete(i))
                    }));
                let height = heights[i];
                let mut item = pos(f.pad, y, width, height).rounded(12.).bg(c(if rule.enabled {
                    0x242542
                } else {
                    0x14162b
                }));
                if f.small {
                    item = item.child(
                        pos(12., 5., width - 24., 36.)
                            .items_center()
                            .justify_between()
                            .child(num)
                            .child(tools),
                    );
                } else {
                    item = item
                        .child(pos(15., 0., 32., height).items_center().child(num))
                        .child(pos(width - 282., 0., 272., height).child(tools));
                }
                let x = if f.small { 13. } else { 47. };
                let (text, more) = &previews[i];
                let y_text = if f.small { 44. } else { (height - if *more { 40. } else { 21. }) / 2. };
                item = item.child(pos(x, y_text, summary_width, 21.).child(txt(
                    text,
                    14.,
                    if rule.enabled { INK } else { MUTED },
                    510,
                )));
                if *more {
                    let chars = rule.text.chars().count();
                    item = item.child(pos(x, y_text + 22., summary_width, 18.).child(txt(
                        tr_format!(
                            "{chars} 字  ·  编辑可查看全文",
                            "{chars} chars  ·  Edit to read in full"
                        ),
                        12.,
                        MUTED,
                        460,
                    )));
                }
                f.card = f.card.child(item);
                y += height + 7.;
            }
            footer = footer
                .child(
                    row()
                        .gap(if f.small { 5. } else { 10. })
                        .child(action(ico_btn(LEFT), v, "rules-prev", |s| {
                            s.rules_panel()?.turn(-1);
                            Ok(())
                        }))
                        .child(txt(format!("{} / {}", p.page + 1, p.pages), 12., MUTED, 520))
                        .child(action(ico_btn(RIGHT), v, "rules-next", |s| {
                            s.rules_panel()?.turn(1);
                            Ok(())
                        })),
                )
                .child(action(
                    button(tr("新增要求", "Add rule"), if f.small { 108. } else { 142. }, PRIMARY, PLUS),
                    v,
                    "rules-add",
                    |s| s.rules_start(Mode::Add),
                ));
        } else {
            self.typing = p.typing();
            let input_h = f.height - 42.;
            p.rows = ((input_h - 24.) / 22.).floor().max(1.) as usize;
            p.lines = review_lines(&p.draft, width - 52.);
            let mut input = pos(f.pad, f.start, width, input_h)
                .rounded(12.)
                .border_1()
                .overflow_hidden()
                .border_color(c(if p.typing() { LILAC } else { LINE }))
                .bg(c(if self.select_all { ACTIVE } else { BG }));
            let mut composing;
            let ranges;
            let (value, lines, caret) = if self.composing.is_empty() || !p.typing() {
                (&p.draft, &p.lines, p.caret)
            } else {
                composing = p.draft.clone();
                composing.insert_str(p.caret, &self.composing);
                ranges = review_lines(&composing, width - 52.);
                (&composing, &ranges, p.caret + self.composing.len())
            };
            let current = lines.partition_point(|l| l.start <= caret).saturating_sub(1);
            let page = current / p.rows;
            let total = lines.len().div_ceil(p.rows);
            let first = page * p.rows;
            for (i, r) in lines.iter().enumerate().skip(first).take(p.rows) {
                let mut text = value[r.clone()].to_owned();
                if p.typing() && i == current {
                    text.insert(caret - r.start, '│');
                }
                let line = pos(16., 12. + (i - first) as f32 * 22., width - 32., 22.).child(txt(
                    text.replace('\t', "　"),
                    14.,
                    INK,
                    520,
                ));
                let line = if p.typing() && self.composing.is_empty() {
                    let state = v.clone();
                    let id = ("rule-line", i);
                    line.id(id).on_click(move |event, win, app| {
                        let Some(bounds) = win.element_bounds(&id.into()) else { return };
                        state.update(app, |s, cx| {
                            if let Some(editor) = s.guidelines.as_mut()
                                && editor.typing()
                                && s.composing.is_empty()
                            {
                                editor.position_at(i, event.position.x - bounds.origin.x);
                                s.select_all = false;
                                cx.notify();
                            }
                        })
                    })
                } else {
                    line
                };
                input = input.child(line);
            }
            if p.draft.is_empty() && self.composing.is_empty() {
                input = input.child(pos(34., 12., width - 44., 22.).child(txt(
                    tr("输入或粘贴一条要求，可分多段", "Type or paste a rule with paragraphs."),
                    14.,
                    MUTED,
                    450,
                )));
            }
            f.card = f.card.child(input);
            let mut nav = row().gap(9.).h(34.);
            if total > 1 {
                for direction in [-1, 1] {
                    if direction > 0 {
                        nav = nav.child(txt(format!("{} / {total}", page + 1), 12., MUTED, 540));
                    }
                    let prev = direction < 0;
                    let arrow = ico_btn(if prev { LEFT } else { RIGHT });
                    let id = if prev { "rule-page-prev" } else { "rule-page-next" };
                    let disabled =
                        (prev && page == 0) || (!prev && page + 1 == total) || !self.composing.is_empty();
                    nav = nav.child(if disabled {
                        arrow.opacity(0.4).id(id)
                    } else {
                        action(arrow, v, id, move |s| {
                            s.rules_panel()?.move_page(direction);
                            Ok(())
                        })
                    });
                }
            }
            let mut strip = pos(f.pad, f.start + input_h + 4., width, 35.).items_center().justify_between();
            if p.typing() && (!f.small || total == 1) {
                let shortcut = if cfg!(target_os = "macos") { "Cmd" } else { "Ctrl" };
                strip = strip.child(txt(
                    tr_format!(
                        "Enter 换行    {shortcut} + Enter 保存",
                        "Enter for a new line    {shortcut} + Enter to save"
                    ),
                    12.,
                    MUTED,
                    480,
                ));
            }
            f.card = f.card.child(strip.child(nav));
            if let Mode::Review(i) = p.mode {
                let mut switch = row().gap(6.);
                for (delta, name) in [(-1, tr("上一条", "Previous")), (1, tr("下一条", "Next"))] {
                    let key = if delta < 0 { "review-prev" } else { "review-next" };
                    let ctrl = button(name, if f.small { 83. } else { 112. }, FIELD, "");
                    switch =
                        switch.child(if (delta < 0 && i == 0) || (delta > 0 && i + 1 == p.rules.len()) {
                            ctrl.opacity(0.45).id(key)
                        } else {
                            action(ctrl, v, key, move |s| s.turn_review(delta))
                        })
                }
                footer = footer.child(switch);
            } else {
                let label = match p.mode {
                    Mode::Delete(_) => tr("确认删除", "Delete rule"),
                    Mode::Add if p.rules.len() + 1 < crate::guidelines::MAX_RULES => {
                        tr("保存并继续", "Save & continue")
                    }
                    Mode::Add => tr("保存并启用", "Save & enable"),
                    _ => tr("保存", "Save"),
                };
                let apply = button(
                    label,
                    162.,
                    if delete { 0x793747 } else { PRIMARY },
                    if delete { TRASH } else { CHECK },
                );
                footer =
                    footer.child(if !delete && (p.draft.trim().is_empty() || !self.composing.is_empty()) {
                        apply.opacity(0.48).id("rules-save")
                    } else {
                        action(apply, v, "rules-save", Nova::rules_save)
                    });
            }
        }
        f.finish(footer)
    }
}

#[test]
fn rule_pages_never_split_rows() {
    assert_eq!(pages(&[70., 83., 85., 23.], 160.), vec![0..2, 2..4]);
    assert_eq!(pages(&[70., 83., 85., 23.], 159.), vec![0..1, 1..2, 2..4]);
}
