//! The brief is kept in memory. Local recommendations and manual adjustments
//! share the same consent screen and fixed, paginated layout.
use super::center_ui::button;
use super::*;
use crate::existing::{Panel, Step};

const GOOD: u32 = 0x99e9bd;
const BAD: u32 = 0xffa59f;
const LEFT: &str = "M15 5l-7 7 7 7";
const RIGHT: &str = "M9 5l7 7-7 7";

fn caption(p: &Panel) -> (&'static str, &'static str, &'static str) {
    match p.step {
        Step::Overview => (
            tr("项目概览", "Project overview"),
            tr("仅在本机查看文件信息，未运行游戏", "Local scan only. Game not run."),
            tr("继续开发", "Continue"),
        ),
        Step::Brief => (
            tr("开发需求", "Change request"),
            tr("在本机匹配源码，确认前不发送", "Local search. Nothing sent yet."),
            if p.local_only() {
                tr("本机检查", "Inspect locally")
            } else {
                tr("自动推荐文件", "Suggest files")
            },
        ),
        Step::Files => (
            tr("调整文件范围", "Adjust access"),
            tr("再次点击已选权限即可移除文件", "Click an active role to remove it."),
            tr("核对发送内容", "Review request"),
        ),
        Step::Consent => (
            tr("核对文件范围", "Review file access"),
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
pub(super) fn review_lines(value: &str, width: f32) -> Vec<std::ops::Range<usize>> {
    let mut lines = vec![];
    let mut start = 0;
    let mut used = 0.;
    let mut word_start = None;
    for (i, ch) in value.char_indices() {
        let size = match ch {
            'a'..='z' if !matches!(ch, 'w' | 'm') => 10.,
            '0'..='9' | '/' | '.' | ' ' | '-' => 10.,
            _ => 16.,
        };
        if ch == '\n' {
            lines.push(start..i);
            start = i + 1;
            word_start = None;
            used = 0.;
            continue;
        }
        if used + size > width && i > start {
            let (end, taken) = word_start
                .take()
                .filter(|(at, _)| *at > start && ch.is_ascii_alphanumeric())
                .unwrap_or((i, used));
            lines.push(start..end);
            start = end;
            used -= taken;
        }
        used += size;
        if ch.is_whitespace() || !ch.is_ascii() {
            word_start = Some((i + ch.len_utf8(), used));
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
            match p.step {
                Step::Overview => tr("正在本机检查项目…", "Inspecting project locally…"),
                Step::Brief => {
                    tr("正在本机查找相关文件，尚未发送…", "Matching files locally. Nothing sent yet…")
                }
                _ => tr("Codex 正在准备修改…", "Waiting for Codex…"),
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
                    "将发送需求和下列文件的路径、全文，请先排除隐私信息。",
                    "Shares your request, paths and full file contents. Exclude secrets.",
                ),
                INK,
            );
            if req.guidance.total() > 0 {
                let count = req.guidance.selected().len();
                let total = req.guidance.total();
                let chars = req.guidance.chars();
                add(
                    &tr_format!(
                        "本次附加 {count} / {total} 条设计要求，共 {chars} 字",
                        "Sending {count} of {total} design rules · {chars} chars"
                    ),
                    LILAC,
                );
                for (i, rule) in req.guidance.selected().enumerate() {
                    let (sample, _) = guidelines_ui::preview(&rule.text, width - 60.);
                    add(&format!("{}. {sample}", i + 1), INK);
                }
                add(tr("本次需求", "Current request"), LILAC);
            }
            add(&req.brief, MUTED);
            let scope = &req.scope;
            if scope.skipped > 0 {
                add(
                    &tr_format!(
                        "已跳过 {} 个不可读或疑似敏感文件",
                        "Skipped {} unreadable or sensitive files",
                        scope.skipped
                    ),
                    MUTED,
                );
            }
            if scope.partial {
                add(tr("仅匹配了部分文件，请核对范围", "Partial search. Check the scope."), BAD)
            }
            for edit in [true, false] {
                let names = scope.paths(edit);
                if names.is_empty() {
                    continue;
                }
                let title =
                    if edit { tr("允许修改", "Editable") } else { tr("只读参考", "Read only") };
                let color = if edit { LILAC } else { GOOD };
                add(&format!("{title}   ·   {}", names.len()), color);
                for name in names {
                    let reason = scope.choices[name].reason();
                    let label = format!("{name}   ·   {reason}");
                    if review_lines(&label, width).len() == 1 {
                        add(&label, INK)
                    } else {
                        add(name, INK);
                        add(&reason, MUTED)
                    }
                }
            }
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
            add(&copy.folder().to_string_lossy(), MUTED);
        }
        Step::Brief | Step::Files => (),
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
            .when(!p.busy() && matches!(p.step, Step::Overview | Step::Brief), |d| {
                d.child(
                    row()
                        .gap(3.)
                        .child(guidelines_ui::button_rules(v, compact_mode))
                        .child(settings_ui::gear(v)),
                )
            })
            .child(row().child(ico(FOLDER, 16., LILAC)).child(txt(
                compact(
                    &project,
                    (w - self.title_inset - if compact_mode { 236. } else { 450. }).min(550.),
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
        let drafting = p.step == Step::Brief && !busy;
        self.typing = drafting;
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
                Step::Brief | Step::Consent => {
                    if drafting {
                        tools = tools.child(txt(
                            format!("{} / 1500", p.brief.chars().count()),
                            12.,
                            MUTED,
                            520,
                        ));
                    }
                    if !drafting && p.request.as_ref().is_some_and(|r| r.guidance.selected().len() > 0) {
                        tools = tools.child(action(
                            button(tr("核对总要求", "Review rules"), 130., FIELD, BOOK),
                            v,
                            "existing-review-rules",
                            Nova::review_rules,
                        ));
                    }
                    let label = if drafting {
                        tr("手动选文件", "Pick manually")
                    } else {
                        tr("调整范围", "Adjust access")
                    };
                    tools = tools.child(action(
                        button(label, 140., FIELD, SLIDERS),
                        v,
                        "existing-adjust",
                        Nova::adjust_scope,
                    ));
                }
                Step::Files => {
                    let label = if p.filter.is_empty() {
                        tr("筛选", "Filter")
                    } else {
                        tr("清除筛选", "Clear filter")
                    };
                    tools = tools
                        .child(txt(
                            tr_format!("已选 {} / 8", "Selected {} / 8", p.scope.choices.len()),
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
                                copy.open()?;
                            }
                            Ok(())
                        },
                    ));
                }
            }
        }
        let stacked_tools = compact_mode && !busy;
        let start = top + if stacked_tools { 46. } else { 0. };
        card = card.child(if stacked_tools {
            pos(pad, top, inner, 36.).child(tools)
        } else {
            pos(pad, text_top + 4., inner, 36.).justify_end().child(tools)
        });
        let error = if self.status.is_empty() { 0. } else { if narrow { 25. } else { 50. } };
        let row_height = if selecting {
            if narrow { 34. } else { 42. }
        } else if narrow || matches!(p.step, Step::Review | Step::Brief) {
            24.
        } else {
            32.
        };
        let available = pager - start - error - 10.;
        let count = ((available / row_height).floor() as usize).max(1);
        let mut list = details(p, inner - 30.);
        if drafting {
            let mut content = p.brief.clone();
            content.insert_str(p.caret, &format!("{}│", self.composing));
            let ranges = review_lines(&content, inner - 32.);
            if p.follow_caret {
                p.page = ranges.partition_point(|r| r.end <= p.caret + self.composing.len()) / count;
                p.follow_caret = false;
            }
            let color = if self.select_all { LILAC } else { INK };
            list.extend(ranges.into_iter().map(|r| (content[r].to_owned(), color)));
            if p.brief.is_empty() && self.composing.is_empty() {
                list.clear();
                for hint in [
                    tr("│  输入或粘贴开发需求…", "│  Describe a change or paste a request…"),
                    "",
                    tr(
                        "例如，给背包加一个按品质排序的按钮。",
                        "Try adding a button to sort inventory by rarity.",
                    ),
                    tr(
                        "工作室会推荐修改目标和只读参考文件。",
                        "Review suggested edits and reference files before sharing.",
                    ),
                ] {
                    for r in review_lines(hint, inner - 32.) {
                        list.push((hint[r].to_owned(), if list.is_empty() { LILAC } else { MUTED }))
                    }
                }
            }
        }
        let files = if selecting {
            p.file_order
                .iter()
                .map(|&i| (i, &p.report.sources[i]))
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
                let choice = p.scope.choices.get(&file.path);
                let mut controls = row().gap(5.);
                for edit in [false, true] {
                    let on = choice.is_some_and(|c| c.edit == edit);
                    let label = if edit { tr("可改", "Edit") } else { tr("只读", "Read") };
                    let color = if on { if edit { PRIMARY } else { GOOD } } else { FIELD };
                    controls = controls.child(action(
                        chip(if compact_mode { 48. } else { 68. }, 27., color).child(txt(
                            label,
                            12.,
                            if on { ON_PRIMARY } else { MUTED },
                            590,
                        )),
                        v,
                        (if edit { "existing-edit" } else { "existing-read" }, index),
                        move |s| {
                            s.status.clear();
                            s.existing_panel()?.select(index, edit)
                        },
                    ));
                }
                let mut left = row().child(txt(
                    compact(&file.path, inner - if compact_mode { 148. } else { 284. }),
                    13.,
                    if choice.is_some() { LILAC } else { INK },
                    530,
                ));
                if !compact_mode {
                    left = left.child(txt(format!("{} KiB", file.bytes.div_ceil(1024)), 12., MUTED, 460))
                }
                item.rounded(8.)
                    .bg(c(if choice.is_some() { ACTIVE } else { BG }))
                    .justify_between()
                    .child(left)
                    .child(controls)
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
                Step::Consent | Step::Files => tr("改需求", "Edit brief"),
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
                if next_page { tr("请先翻页", "Read next page") } else { next },
                if compact_mode { 144. } else { 168. },
                PRIMARY,
                "",
            );
            let primary = if next_page
                || (total == 0 && !selecting)
                || (selecting && !p.scope.can_edit())
                || (drafting && (p.brief.trim().is_empty() || !self.composing.is_empty()))
            {
                primary.opacity(0.45).id("existing-next")
            } else {
                action(primary, v, "existing-next", move |s| {
                    if s.existing_panel()?.step != stage {
                        return Ok(());
                    }
                    s.existing_next()
                })
            };
            let back = action(
                button(back, if compact_mode { 100. } else { 128. }, FIELD, ""),
                v,
                "existing-back",
                Nova::existing_back,
            );
            // Put final confirmation away from the previous click location.
            let (a, b) = if matches!(stage, Step::Confirm | Step::Consent) {
                (primary, back)
            } else {
                (back, primary)
            };
            card = card.child(pos(pad, foot, inner, 36.).justify_between().child(a).child(b));
        }
        studio_sky::studio(w, h).child(header).child(card)
    }
}
