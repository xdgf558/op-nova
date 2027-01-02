//! The overview, disclosure and review share one fixed panel. Only file
//! selection uses rows as controls. All other pages display inert text.
use super::center_ui::button;
use super::*;
use crate::existing::{Panel, Step};

const GOOD: u32 = 0x99e9bd;
const BAD: u32 = 0xffa59f;
const TICK: &str = "M4 12l5 5L20 6";
const LEFT: &str = "M15 5l-7 7 7 7";
const RIGHT: &str = "M9 5l7 7-7 7";

fn caption(p: &Panel) -> (&'static str, &'static str, &'static str) {
    match p.step {
        Step::Overview => (
            tr("项目概览", "Project overview"),
            tr("仅在本机查看文件信息，未运行游戏", "Local scan only. Game not run."),
            tr("继续开发", "Continue"),
        ),
        Step::Files => (
            tr("选择相关文件", "Select files"),
            tr("仅选所需文件，请排除密钥与隐私数据", "Exclude secrets and personal data."),
            tr("填写需求", "Describe change"),
        ),
        Step::Consent => (
            tr("核对发送内容", "Review request"),
            tr("发送给 Codex 会消耗账号额度", "Sending to Codex may use credits."),
            tr("确认发送", "Send to Codex"),
        ),
        Step::Review => (
            tr("查看差异", "Review changes"),
            tr("仅修改了副本，原项目未改动", "Changes are in the copy only."),
            tr("准备应用", "Review & apply"),
        ),
        Step::Confirm => (
            tr("应用到原项目？", "Apply to originals?"),
            tr("确认后将写入原件，保留修改前的备份", "Replaces originals. Backups kept."),
            tr("确认应用", "Apply changes"),
        ),
        Step::Applied => (
            tr("修改已应用", "Changes applied"),
            tr("已保存备份，尚未运行游戏或测试", "Backups saved. Tests not run."),
            tr("重新检查", "Scan again"),
        ),
    }
}
fn compact(path: &str, width: f32) -> String {
    let units = (width / 14.).max(4.) as usize;
    let count = path.chars().count();
    if path
        .chars()
        .map(|c| {
            if c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '.' | '-' | '/') {
                0.62
            } else {
                1.
            }
        })
        .sum::<f32>()
        <= units as f32
    {
        return path.into();
    }
    let lead = units / 3;
    format!(
        "{}…{}",
        path.chars().take(lead).collect::<String>(),
        path.chars().skip(count - (units - lead - 1)).collect::<String>()
    )
}
// Preserve whitespace. Treat wide glyphs and ASCII capitals conservatively
// so that a long line of code never disappears off the end of a review row.
fn review_lines(value: &str, width: f32) -> Vec<std::ops::Range<usize>> {
    let mut lines = vec![];
    let mut start = 0;
    let mut used = 0.;
    for (i, ch) in value.char_indices() {
        let size = match ch {
            'a'..='z' if !matches!(ch, 'w' | 'm') => 10.,
            '0'..='9' | '/' | '.' | ' ' | '-' => 10.,
            _ => 16.,
        };
        if ch == '\n' || (used + size > width && i > start) {
            lines.push(start..i);
            start = if ch == '\n' { i + 1 } else { i };
            used = 0.;
        }
        if ch != '\n' {
            used += size
        }
    }
    lines.push(start..value.len());
    lines
}
fn details(p: &Panel, width: f32) -> Vec<(String, u32)> {
    let mut lines = vec![];
    let mut add = |s: &str, color: u32| {
        for r in review_lines(s, width) {
            lines.push((s[r].to_string(), color));
        }
    };
    if p.busy() {
        add(
            if p.step == Step::Overview {
                tr("正在本机检查项目…", "Inspecting project locally…")
            } else {
                tr("Codex 正在准备修改…", "Waiting for Codex…")
            },
            LILAC,
        );
        return lines;
    }
    match p.step {
        Step::Overview => {
            for (i, s) in p.summary.iter().enumerate() {
                add(s, if i == 0 { LILAC } else { INK })
            }
        }
        Step::Consent => {
            let req = p.request.as_ref().unwrap();
            let model = if req.model.is_empty() { tr("默认模型", "Default model") } else { &req.model };
            add(&format!("Codex   ·   {model}"), LILAC);
            add(
                tr(
                    "发送需求、文件全文和相对路径。",
                    "Sends the full contents and relative paths of these files and the request.",
                ),
                INK,
            );
            for name in req.files.keys() {
                add(name, LILAC)
            }
            add(tr("开发需求", "Change request"), MUTED);
            add(&req.brief, INK);
        }
        Step::Review => {
            for s in &p.proposal.as_ref().unwrap().diff {
                add(
                    s,
                    if s.starts_with('+') {
                        GOOD
                    } else if s.starts_with('-') {
                        BAD
                    } else {
                        LILAC
                    },
                )
            }
        }
        Step::Confirm | Step::Applied => {
            let copy = p.proposal.as_ref().unwrap();
            add(tr("涉及文件", "Changed files"), LILAC);
            for name in copy.changed() {
                add(name, INK)
            }
            add(
                tr(
                    "备份位于副本目录的 before 文件夹。",
                    "Originals are in the before folder of the saved copy.",
                ),
                MUTED,
            );
            add(&copy.folder.to_string_lossy(), MUTED);
        }
        Step::Files => (),
    }
    lines
}

impl Nova {
    pub(super) fn existing_screen(&mut self, v: &Entity<Self>, w: f32, h: f32) -> Div {
        let p = self.existing.as_mut().unwrap();
        let (title, subtitle, next) = caption(p);
        let compact_mode = w < 630.;
        let narrow = h < 500.;
        let width = (w - if compact_mode { 24. } else { 64. }).min(1040.);
        let x = (w - width) * 0.5;
        let y = if narrow { 64. } else { 80. };
        let height = h - y - if narrow { 6. } else { 20. };
        let pad = if compact_mode { 14. } else { 24. };
        let inner = width - 2. * pad;
        let project = self.lib.0.file_name().unwrap_or_default().to_string_lossy();
        let header = row()
            .absolute()
            .top(0.)
            .left(0.)
            .w(w)
            .h(60.)
            .pl(self.title_inset + 14.)
            .pr(16.)
            .justify_between()
            .child(studio_brand(!compact_mode))
            .child(row().child(ico(FOLDER, 16., LILAC)).child(txt(
                compact(
                    &project,
                    (w - self.title_inset - if compact_mode { 110. } else { 260. }).min(550.),
                ),
                14.,
                INK,
                570,
            )));
        let mut card = glass(pos(x, y, width, height), 0.95);
        let top = if narrow { 68. } else { 88. };
        let stack = compact_mode;
        let foot = height - if narrow { 46. } else { 58. };
        let pager = foot - if stack { 46. } else { 0. };
        let text_top = if narrow { 6. } else { 15. };
        card = card
            .child(pos(pad, text_top, inner, 30.).child(txt(
                title,
                if compact_mode { 21. } else { 24. },
                INK,
                690,
            )))
            .child(pos(pad, text_top + 33., inner, 24.).child(txt(
                subtitle,
                if compact_mode { 12. } else { 14. },
                MUTED,
                500,
            )));
        let busy = p.busy();
        let selecting = p.step == Step::Files;
        let mut tools = row().h(36.);
        if !busy {
            match p.step {
                Step::Overview => {
                    tools = tools.child(action(
                        button(tr("刷新", "Refresh"), 94., FIELD, ROTATE),
                        v,
                        "existing-refresh",
                        Nova::inspect_game,
                    ));
                    if p.report.nested.is_some() {
                        tools = tools.child(action(
                            button(tr("打开子项目", "Open subproject"), 148., FIELD, FOLDER),
                            v,
                            "existing-child",
                            Nova::existing_open_child,
                        ));
                    }
                }
                Step::Files => {
                    let label = if p.filter.is_empty() {
                        tr("筛选", "Filter")
                    } else {
                        tr("清除筛选", "Clear filter")
                    };
                    tools = tools
                        .child(txt(
                            tr_format!("已选 {} / 8", "Selected {} / 8", p.selected.len()),
                            13.,
                            LILAC,
                            580,
                        ))
                        .child(action(
                            button(label, 106., FIELD, ""),
                            v,
                            "existing-filter",
                            Nova::existing_filter,
                        ));
                }
                Step::Review | Step::Confirm | Step::Applied => {
                    tools = tools.child(action(
                        button(tr("打开副本", "Open copies"), 145., FIELD, FOLDER),
                        v,
                        "existing-copy",
                        |s| {
                            let p = s.existing_panel()?;
                            if let Some(copy) = &p.proposal {
                                crate::platform::open(&copy.folder)?;
                            }
                            Ok(())
                        },
                    ));
                }
                _ => (),
            }
        }
        let stacked_tools = compact_mode && !busy && p.step != Step::Consent;
        let start = top + if stacked_tools { 46. } else { 0. };
        card = card.child(if stacked_tools {
            pos(pad, top, inner, 36.).child(tools)
        } else {
            pos(pad, text_top + 4., inner, 36.).justify_end().child(tools)
        });
        let error = if self.status.is_empty() { 0. } else { if narrow { 25. } else { 50. } };
        let row_height = if selecting {
            if narrow { 34. } else { 42. }
        } else if narrow || p.step == Step::Review {
            24.
        } else {
            32.
        };
        let available = pager - start - error - 10.;
        let count = ((available / row_height).floor() as usize).max(1);
        let list = details(p, inner - 30.);
        let files = if selecting {
            p.report
                .sources
                .iter()
                .enumerate()
                .filter(|(_, file)| p.matches(&file.path))
                .collect::<Vec<_>>()
        } else {
            vec![]
        };
        let total = if selecting { files.len() } else { list.len() };
        p.pages = total.div_ceil(count).max(1);
        p.page = p.page.min(p.pages - 1);
        let first = p.page * count;
        let mut rows = pos(pad, start, inner, available)
            .rounded(12.)
            .bg(Color::rgba_u8(9, 10, 27, 0.56))
            .overflow_hidden();
        if total == 0 && !busy {
            rows = rows.child(pos(10., 6., inner - 20., 24.).child(txt(
                if selecting {
                    tr("没有符合条件的文件", "No matching files")
                } else {
                    tr("未能读取项目，请重试", "Could not inspect project. Try again.")
                },
                13.,
                MUTED,
                500,
            )));
        }
        for i in first..total.min(first + count) {
            let top = row_height * (i - first) as f32;
            let item =
                row().absolute().left(2.).top(top).w(inner - 4.).h(row_height).px(10.).overflow_hidden();
            let item = if selecting {
                let (index, file) = files[i];
                let selected = p.selected.contains(&file.path);
                let mut check = chip(19., 19., if selected { PRIMARY } else { FIELD }).rounded(6.);
                if selected {
                    check = check.child(ico(TICK, 14., ON_PRIMARY))
                }
                action(
                    item.rounded(8.)
                        .bg(c(if selected { ACTIVE } else { BG }))
                        .hover(|s| s.bg(c(FIELD)))
                        .justify_between()
                        .child(row().child(check).child(txt(
                            compact(&file.path, inner - 126.),
                            13.,
                            if selected { LILAC } else { INK },
                            530,
                        )))
                        .child(txt(format!("{} KiB", file.bytes.div_ceil(1024)), 12., MUTED, 460)),
                    v,
                    ("existing-file", index),
                    move |s| {
                        s.status.clear();
                        s.existing_panel()?.select(index)
                    },
                )
            } else {
                let (ref value, color) = list[i];
                item.child(txt(
                    value,
                    if compact_mode { 13. } else { 14. },
                    color,
                    if color == LILAC { 590 } else { 460 },
                ))
            };
            rows = rows.child(item);
        }
        card = card.child(rows);
        if error > 0. {
            let mut info = v_flex().gap(2.);
            for range in
                design_ui::wrap(&self.status, inner / 14.).into_iter().take(if narrow { 1 } else { 2 })
            {
                info = info.child(txt(&self.status[range], 12., BAD, 500));
            }
            card = card.child(pos(pad, pager - error, inner, error).overflow_hidden().child(info));
        }
        if !busy {
            let back = match p.step {
                Step::Overview if p.external => tr("项目中心", "Projects"),
                Step::Review => tr("放弃修改", "Discard"),
                Step::Applied => tr("完成", "Done"),
                _ => tr("返回", "Back"),
            };
            let prev = action(ico_btn(LEFT), v, "existing-prev-page", |s| {
                s.existing_panel()?.next_page(-1);
                Ok(())
            });
            let forward = action(ico_btn(RIGHT), v, "existing-next-page", |s| {
                s.existing_panel()?.next_page(1);
                Ok(())
            });
            let nav = row()
                .h(36.)
                .gap(10.)
                .child(prev)
                .child(txt(format!("{} / {}", p.page + 1, p.pages), 13., MUTED, 540))
                .child(forward);
            card = card.child(pos(pad, pager, inner, 36.).justify_center().child(nav));
            let next_page =
                matches!(p.step, Step::Review | Step::Consent | Step::Confirm) && p.page + 1 < p.pages;
            let stage = p.step;
            let primary = button(
                if next_page { tr("下一页", "Next page") } else { next },
                if compact_mode { 144. } else { 168. },
                PRIMARY,
                "",
            );
            let primary = if total == 0 || (selecting && p.selected.is_empty()) {
                primary.opacity(0.45)
            } else {
                action(primary, v, "existing-next", move |s| {
                    if s.existing_panel()?.step != stage {
                        return Ok(());
                    }
                    if next_page {
                        s.existing_panel()?.next_page(1);
                        Ok(())
                    } else {
                        s.existing_next()
                    }
                })
            };
            let back = action(
                button(back, if compact_mode { 100. } else { 128. }, FIELD, ""),
                v,
                "existing-back",
                Nova::existing_back,
            );
            // Put final confirmation away from the previous click location.
            let (a, b) = if stage == Step::Confirm { (primary, back) } else { (back, primary) };
            card = card.child(pos(pad, foot, inner, 36.).justify_between().child(a).child(b));
        }
        studio_sky::studio(w, h).child(header).child(card)
    }
}
