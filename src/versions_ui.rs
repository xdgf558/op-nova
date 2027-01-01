use super::*;
use crate::{
    workfile::history::{Cause, Snapshot},
    workspace::versions::{Request, Versions},
};
const RED: u32 = 0xff998d;
const CHECK: &str = "M4 12l5 5L20 6";
const ARROW: &str = "M4 12h16m-7-7 7 7-7 7";

fn title_of(item: &Snapshot) -> &str {
    if !item.note.is_empty() {
        return &item.note;
    }
    match item.cause {
        Cause::Manual => tr("手动快照", "Manual snapshot"),
        Cause::BeforeRestore => tr("恢复前自动保存", "Before restore"),
        Cause::BeforeProposal => tr("应用提案前", "Before applying proposal"),
    }
}
pub(super) fn age(at: u64) -> String {
    let seconds =
        (std::time::UNIX_EPOCH.elapsed().unwrap_or_default().as_millis() as u64).saturating_sub(at) / 1000;
    match seconds {
        0..60 => tr("刚刚", "Just now").into(),
        60..3600 => tr_format!("{} 分钟前", "{} min ago", seconds / 60),
        3600..86400 => tr_format!("{} 小时前", "{} h ago", seconds / 3600),
        _ => tr_format!("{} 天前", "{} d ago", seconds / 86400),
    }
}
fn pages(v: &Entity<Nova>, diff: bool, selected: usize, count: usize, size: usize) -> Div {
    let max = count.div_ceil(size).max(1);
    let page = (selected / size).min(max - 1);
    let key = if diff { "history-changes" } else { "history-pages" };
    let move_to = |forward: bool| {
        move |s: &mut Nova| {
            let target = if forward { (page + 1).min(max - 1) } else { page.saturating_sub(1) };
            if target != page {
                let i = target * size;
                if diff {
                    s.versions_mut()?.change = i;
                } else {
                    s.version_select(i)?;
                    s.versions_mut()?.details = false;
                }
            }
            Ok(())
        }
    };
    row()
        .gap(12.)
        .child(action(ico_btn(PREV).when(page == 0, |d| d.opacity(0.35)), v, (key, 0), move_to(false)))
        .child(txt(format!("{} / {max}", page + 1), 13., INK, 540))
        .child(action(
            ico_btn(FORWARD).when(page + 1 == max, |d| d.opacity(0.35)),
            v,
            (key, 1),
            move_to(true),
        ))
}

impl Nova {
    pub(super) fn versions_screen(&mut self, v: &Entity<Self>, w: f32, h: f32) -> Div {
        let narrow = w < 826.;
        let top = if narrow { 112. } else { 64. };
        let height = h - top - 48.;
        let panel = self.versions_mut().unwrap();
        panel.size = (((height - 163.) / 64.).floor() as usize).max(1);
        panel.diff_size = (((height - 255.) / 47.).floor() as usize).max(1);
        let panel = self.versions().unwrap();
        let inset = self.title_inset;
        let mut header = row()
            .gap(10.)
            .child(action(ico_btn(PREV), v, "history-back", Nova::version_back))
            .child(txt(tr("工程历史", "Project history"), 18., INK, 680));
        if !narrow && let Some(a) = &self.design.active {
            header = header.child(ico(FORWARD, 14., MUTED)).child(txt(
                cap(&a.meta.name, w - inset - 445.),
                14.,
                MUTED,
                530,
            ));
        }
        let mut root = div().size_full().bg(c(BG)).child(
            pos(inset + 14., 0., w - inset - 28., 62.)
                .items_center()
                .justify_between()
                .child(header)
                .child(
                    row()
                        .gap(8.)
                        .child(action(
                            if narrow {
                                ico_btn(FOLDER)
                            } else {
                                button(tr("保留原件", "Retained files"), 137., FIELD, FOLDER)
                            },
                            v,
                            "history-retained",
                            |s| crate::platform::open(crate::workfile::history::retained(&s.lib)?),
                        ))
                        .child(action(ico_btn(ROTATE), v, "history-refresh", |s| {
                            s.version_request(Request::Load)
                        })),
                ),
        );
        if narrow {
            let mut tabs = row().gap(8.);
            for (details, name) in [(false, tr("快照", "Snapshots")), (true, tr("文件变化", "Changes"))]
            {
                let control =
                    chip((w - 32.) / 2., 36., if details == panel.details { ACTIVE } else { FIELD })
                        .child(txt(name, 13., INK, 560));
                tabs = tabs.child(action(
                    control,
                    v,
                    if details { "history-show-diff" } else { "history-show-list" },
                    move |s| {
                        let panel = s.versions_mut()?;
                        panel.details = details;
                        panel.confirm = false;
                        Ok(())
                    },
                ));
            }
            root = root.child(pos(12., 62., w - 24., 38.).child(tabs));
        }
        let left = if narrow { w - 24. } else { (w * 0.35).clamp(332., 460.) };
        let right = if narrow { w - 24. } else { w - 36. - left };
        if !narrow || !panel.details {
            root = root.child(pos(12., top, left, height).child(self.snapshots(v, panel, left, height)));
        }
        if !narrow || panel.details {
            root =
                root.child(pos(w - right - 12., top, right, height).child(panel.changes(v, right, height)));
        }
        let (status, color) = if panel.busy() {
            (tr("正在核对项目文件…", "Checking project files…").into(), LILAC)
        } else if let Some(message) = &panel.error {
            (message.clone(), RED)
        } else if self.alert && !self.status.is_empty() {
            (self.status.clone(), RED)
        } else if panel.list.unreadable > 0 {
            (tr_format!("有 {} 个快照无法读取", "{} unreadable snapshots", panel.list.unreadable), GOLD)
        } else if narrow {
            (tr("仅保存在本机 · 不含玩家存档", "Local only · Player saves excluded").into(), MUTED)
        } else {
            (
                tr(
                    "快照只保留本机工程源文件，不含参考图、构建产物和玩家存档。",
                    "Local source files only. Reference images, builds and player saves are excluded.",
                )
                .into(),
                MUTED,
            )
        };
        root.child(
            pos(20., h - 42., w - 40., 35.)
                .items_center()
                .child(ico(if color == RED { WARNING } else { CLOCK }, 16., color))
                .child(div().w(8.))
                .child(txt(cap(&status, w - 76.), 13., color, 510)),
        )
    }
    fn snapshots(&self, v: &Entity<Nova>, panel: &Versions, w: f32, h: f32) -> Div {
        let items = &panel.list.snapshots;
        let mut pane = frame(w, h).child(pos(20., 16., w - 40., 24.).child(txt(
            tr_format!("本机快照  ·  {}", "Local snapshots  ·  {}", items.len()),
            14.,
            INK,
            620,
        )));
        let start = panel.selected / panel.size * panel.size;
        for (i, item) in items.iter().enumerate().skip(start).take(panel.size) {
            let selected = i == panel.selected;
            let key = &item.id[..7];
            let detail = tr_format!(
                "{} · {} 个文件 · {key}",
                "{} · {} files · {key}",
                age(item.created_at),
                item.file_count
            );
            let entry = subtle(row().w(w - 22.).h(59.).px(11.).gap(11.))
                .when(selected, |d| d.bg(c(ACTIVE)))
                .child(badge(
                    if item.cause == Cause::Manual { CLOCK } else { BACK },
                    if selected { LILAC } else { MUTED },
                ))
                .child(
                    v_flex()
                        .gap(4.)
                        .w(w - 118.)
                        .overflow_hidden()
                        .child(txt(cap(title_of(item), w - 108.), 14., INK, 600))
                        .child(txt(cap(&detail, w - 102.), 12., MUTED, 480)),
                )
                .child(ico(FORWARD, 14., if selected { LILAC } else { MUTED }));
            pane = pane.child(pos(10., 47. + (i - start) as f32 * 64., w - 22., 60.).child(action(
                entry,
                v,
                ("history-item", i),
                move |s| s.version_select(i),
            )));
        }
        if items.is_empty() && !panel.busy() {
            pane = pane.child(pos(12., (h - 134.) * 0.5, w - 24., 64.).justify_center().child(
                v_flex().items_center().gap(8.).child(ico(CLOCK, 24., LILAC)).child(txt(
                    tr("在第一次修改前保存快照", "Save a snapshot before editing"),
                    14.,
                    MUTED,
                    520,
                )),
            ));
        }
        pane = pane.child(pos(12., h - 110., w - 24., 36.).justify_center().child(pages(
            v,
            false,
            panel.selected,
            items.len(),
            panel.size,
        )));
        let field = w - 148.;
        let draft = format!("{}{}{}", panel.note, self.composing, if self.typing { "│" } else { "" });
        let text = if draft.is_empty() {
            tr("快照名称（可选）", "Optional note").into()
        } else {
            tail(&draft, field - 13.)
        };
        let input = action(
            chip(field, 36., if self.typing { ACTIVE } else { FIELD })
                .px(10.)
                .justify_start()
                .overflow_hidden()
                .child(txt(text, 13., if draft.is_empty() { MUTED } else { INK }, 510)),
            v,
            "history-name",
            |s| {
                s.versions_mut()?.confirm = false;
                s.typing = true;
                s.select_all = true;
                Ok(())
            },
        );
        let save = action(
            button(tr("保存快照", "Save snapshot"), 111., PRIMARY, ""),
            v,
            "history-save",
            |s| s.version_request(Request::Save),
        );
        pane.child(pos(14., h - 58., w - 28., 36.).justify_between().child(input).child(save))
    }
}

impl Versions {
    fn changes(&self, v: &Entity<Nova>, w: f32, h: f32) -> Div {
        let mut pane = frame(w, h);
        let Some(diff) = &self.comparison else {
            return pane.child(
                pos(12., h * 0.5 - 20., w - 24., 40.).justify_center().items_center().child(txt(
                    tr("选择快照查看恢复后的变化", "Select a snapshot to compare"),
                    14.,
                    MUTED,
                    510,
                )),
            );
        };
        let n = diff.changes.len();
        let title = title_of(&self.list.snapshots[self.selected]);
        pane = pane.child(
            pos(19., 14., w - 38., 24.)
                .items_center()
                .justify_between()
                .child(txt(cap(title, w - 166.), 15., INK, 620))
                .child(txt(
                    tr_format!("{n} 个变化", "{n} changes"),
                    13.,
                    if n == 0 { GREEN } else { LILAC },
                    580,
                )),
        );
        if n == 0 {
            return pane.child(pos(12., h * 0.5 - 30., w - 24., 60.).justify_center().child(
                v_flex().items_center().gap(8.).child(ico(CHECK, 24., GREEN)).child(txt(
                    tr("工程与此快照一致", "Project matches this snapshot"),
                    14.,
                    MUTED,
                    530,
                )),
            ));
        }
        let removed = diff.changes.iter().filter(|c| c.after.is_none()).count();
        let added = diff.changes.iter().filter(|c| c.before.is_none()).count();
        let modified = n - removed - added;
        let stats = tr_format!(
            "新增 {added}    修改 {modified}    移除 {removed}",
            "Add {added}     Edit {modified}     Remove {removed}"
        );
        pane = pane.child(pos(19., 40., w - 38., 20.).child(txt(stats, 13., MUTED, 510)));
        let start = self.change / self.diff_size * self.diff_size;
        for (i, cg) in diff.changes.iter().enumerate().skip(start).take(self.diff_size) {
            let (verb, color) = if cg.before.is_none() {
                (tr("新增", "Add"), GREEN)
            } else if cg.after.is_none() {
                (tr("移除", "Remove"), RED)
            } else {
                (tr("修改", "Edit"), LILAC)
            };
            let item = subtle(row().w(w - 22.).h(42.).px(10.).gap(10.))
                .when(i == self.change, |d| d.bg(c(ACTIVE)))
                .child(div().w(66.).child(txt(verb, 13., color, 590)))
                .child(txt(tail(&cg.path, w - 131.), 13., INK, 510));
            pane = pane.child(pos(10., 68. + (i - start) as f32 * 47., w - 22., 43.).child(action(
                item,
                v,
                ("history-edit", i),
                move |s| {
                    let p = s.versions_mut()?;
                    p.change = i;
                    p.confirm = false;
                    p.details = true;
                    Ok(())
                },
            )));
        }
        pane = pane.child(pos(10., h - 184., w - 20., 36.).justify_center().child(pages(
            v,
            true,
            self.change,
            n,
            self.diff_size,
        )));
        if self.confirm {
            let note = tr_format!(
                "确认恢复 {n} 个文件？将移除 {removed} 个。",
                "Restore {n} files, removing {removed}?"
            );
            return pane
                .child(pos(18., h - 129., w - 36., 57.).child(
                    v_flex().gap(6.).child(txt(note, 14., GOLD, 620)).child(txt(
                        tr("将先保存当前工程快照。", "A safety snapshot will be saved first."),
                        13.,
                        MUTED,
                        510,
                    )),
                ))
                .child(
                    pos(16., h - 58., w - 32., 36.)
                        .justify_between()
                        .child(action(
                            button(tr("取消", "Cancel"), 94., FIELD, ""),
                            v,
                            "history-cancel",
                            Nova::version_back,
                        ))
                        .child(action(
                            button(tr("确认恢复", "Confirm restore"), 151., PRIMARY, BACK),
                            v,
                            "history-confirm",
                            |s| s.version_request(Request::Restore),
                        )),
                );
        }
        let edit = &diff.changes[self.change];
        let display = |old: bool| {
            let identity = if old { &edit.before } else { &edit.after };
            match (identity, &edit.excerpt) {
                (None, _) => tr("文件不存在", "File absent").to_string(),
                (Some(_), Some(excerpt)) => {
                    let src = if old { &excerpt.current } else { &excerpt.target };
                    format!("L{}   {}", excerpt.line, if src.is_empty() { "·" } else { src })
                }
                (Some(id), None) => format!("SHA-256   {}", &id[..16]),
            }
        };
        let mut detail = div().w(w - 32.).h(72.).bg(c(BG)).rounded(9.).overflow_hidden();
        for (i, (label, color)) in
            [(tr("当前", "Current"), MUTED), (tr("恢复后", "Restored"), GREEN)].into_iter().enumerate()
        {
            detail = detail.child(
                pos(12., 8. + i as f32 * 28., w - 56., 26.)
                    .items_center()
                    .child(div().w(75.).child(txt(label, 12., color, 580)))
                    .child(txt(cap(&display(i == 0), w - 126.), 13., INK, 490)),
            );
        }
        pane.child(pos(16., h - 141., w - 32., 72.).child(detail)).child(
            pos(16., h - 56., w - 32., 36.)
                .items_center()
                .justify_between()
                .child(txt(format!("#{}", &diff.snapshot[..8]), 13., MUTED, 510))
                .child(action(
                    button(tr("恢复此快照", "Restore snapshot"), 163., PRIMARY, ARROW),
                    v,
                    "history-restore",
                    |s| {
                        let panel = s.versions_mut()?;
                        panel.details = true;
                        panel.confirm = true;
                        Ok(())
                    },
                )),
        )
    }
}
