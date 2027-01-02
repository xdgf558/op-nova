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

impl Nova {
    pub(super) fn rules_screen(&mut self, v: &Entity<Self>, w: f32, h: f32) -> Div {
        let p = self.guidelines.as_mut().unwrap();
        let list = p.mode == Mode::List;
        let delete = matches!(p.mode, Mode::Delete(_));
        let active = p.rules.iter().filter(|r| r.enabled).count();
        let badge = if list {
            tr_format!("启用 {active} / {}", "{active} of {} on", p.rules.len())
        } else if delete {
            String::new()
        } else {
            format!("{} / {MAX_CHARS}", p.draft.chars().count())
        };
        let title = match p.mode {
            Mode::List => tr("设计总要求", "Design rules"),
            Mode::Add => tr("新增要求", "New rule"),
            Mode::Edit(_) => tr("编辑要求", "Edit rule"),
            Mode::Delete(_) => tr("删除这条要求？", "Delete rule?"),
        };
        let sub = if delete {
            tr("所有项目都会移除这条要求", "Removes this rule for all projects.")
        } else if w < 650. {
            tr("所有项目共用，启用后会随任务发给模型", "All projects share enabled rules with models.")
        } else {
            tr(
                "所有项目共用。已启用的要求会先于任务发给模型，请勿填写敏感信息。",
                "Enabled rules go to the model before each task in all projects. Keep private information out.",
            )
        };
        let mut f = Frame::new((w, h), self.title_inset, title, sub, &badge, &self.status);
        let width = f.inner;
        let mut footer = row().w(width).justify_between().child(action(
            button(
                if list { tr("返回", "Back") } else { tr("取消", "Cancel") },
                if f.small { 66. } else { 100. },
                FIELD,
                "",
            ),
            v,
            "rules-back",
            Nova::rules_back,
        ));
        if list {
            let lines: Vec<_> = p
                .rules
                .iter()
                .map(|rule| review_lines(&rule.text, width - if f.small { 26. } else { 286. }))
                .collect();
            let heights: Vec<_> = lines
                .iter()
                .map(|s| (s.len() as f32 * 21. + if f.small { 57. } else { 22. }).max(55.))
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
                    .child(txt(
                        tr("为所有游戏保存通用的设计要求", "Set rules for all your games"),
                        15.,
                        INK,
                        600,
                    ))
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
                    chip(84., 30., if rule.enabled { 0x1b3a39 } else { FIELD }).child(txt(
                        if rule.enabled { tr("已启用", "Enabled") } else { tr("已停用", "Disabled") },
                        12.,
                        color,
                        600,
                    )),
                    v,
                    ("rule-toggle", i),
                    move |s| s.rules_toggle(i),
                );
                let tools = row()
                    .gap(8.)
                    .child(toggle)
                    .child(action(
                        button(tr("编辑", "Edit"), 74., FIELD, EDIT),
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
                        .child(pos(width - 222., 0., 212., height).child(tools));
                }
                let x = if f.small { 13. } else { 47. };
                for (j, r) in lines[i].iter().enumerate() {
                    item = item.child(
                        pos(
                            x,
                            if f.small { 44. } else { (height - lines[i].len() as f32 * 21.) / 2. }
                                + j as f32 * 21.,
                            width - x,
                            21.,
                        )
                        .child(txt(
                            &rule.text[r.clone()],
                            14.,
                            if rule.enabled { INK } else { MUTED },
                            510,
                        )),
                    );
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
            let mut value = p.draft.clone();
            if !delete {
                value.insert_str(p.caret, &format!("{}│", self.composing));
            }
            let mut input = pos(f.pad, f.start, width, f.height)
                .rounded(12.)
                .border_1()
                .border_color(c(if delete { LINE } else { LILAC }))
                .bg(c(if self.select_all { ACTIVE } else { BG }));
            let lines = review_lines(&value, width - 34.);
            let max_lines = ((f.height - 26.) / 22.).floor().max(1.) as usize;
            let caret = p.caret + self.composing.len();
            let first =
                lines.iter().position(|r| r.contains(&caret)).unwrap_or(0).saturating_sub(max_lines - 1);
            for (j, r) in lines.into_iter().skip(first).take(max_lines).enumerate() {
                input = input.child(
                    pos(16., 12. + j as f32 * 22., width - 32., 22.).child(txt(&value[r], 14., INK, 520)),
                );
            }
            if p.draft.is_empty() && self.composing.is_empty() {
                input = input.child(pos(33., 12., width - 40., 22.).child(txt(
                    tr("输入一条要求，回车保存", "One rule. Press Enter to save."),
                    14.,
                    MUTED,
                    450,
                )));
            }
            f.card = f.card.child(input);
            let label = match p.mode {
                Mode::Delete(_) => tr("确认删除", "Delete rule"),
                Mode::Add => tr("保存并启用", "Save & enable"),
                _ => tr("保存", "Save"),
            };
            let apply = button(
                label,
                155.,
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
        f.finish(footer)
    }
}

#[test]
fn rule_pages_never_split_rows() {
    assert_eq!(pages(&[70., 83., 85., 23.], 160.), vec![0..2, 2..4]);
    assert_eq!(pages(&[70., 83., 85., 23.], 159.), vec![0..1, 1..2, 2..4]);
}
