//! Fixed target and output lists. Narrow windows share one pane.
use super::*;
use crate::workspace::building::{Job, Panel};
const CHECK: &str = "M4 12l5 5L20 6";
const RED: u32 = 0xff998d;

fn platform(key: &str) -> &str {
    match key {
        "web" => "Web",
        "windows" => "Windows",
        "macos" => "macOS",
        "linux" => "Linux",
        "ios" => "iOS",
        "ios-sim" => tr("iOS 模拟器", "iOS Simulator"),
        "android" => "Android",
        "wechat" => tr("微信小程序", "WeChat"),
        _ => key,
    }
}
fn signing(key: &str) -> &str {
    match key {
        "ad-hoc" => tr("本机临时签名", "Ad hoc"),
        "none" => tr("无", "None"),
        "unsigned" => tr("未签名", "Unsigned"),
        "debug" => tr("调试签名", "Debug"),
        "simulator" => tr("模拟器", "Simulator"),
        _ => key,
    }
}

fn tabs(v: &Entity<Nova>, panel: &Panel, width: f32, narrow: bool) -> Div {
    let mut bar = row().gap(8.);
    let n = if narrow { 3 } else { 2 };
    let selected = if narrow && panel.detail { 2 } else { usize::from(panel.records) };
    for (i, name) in [tr("平台", "Targets"), tr("构建记录", "Builds"), tr("详情", "Details")]
        .into_iter()
        .enumerate()
        .take(n)
    {
        let b = chip((width + 8.) / n as f32 - 8., 36., if i == selected { ACTIVE } else { FIELD })
            .child(txt(name, 13., INK, 590));
        bar = bar.child(action(b, v, ("build-tab", i), move |s| {
            let p = s.builds_mut()?;
            if i != 2 {
                p.records = i == 1;
            }
            p.detail = i == 2;
            Ok(())
        }));
    }
    bar
}

impl Nova {
    pub(super) fn build_screen(&mut self, v: &Entity<Self>, w: f32, h: f32) -> Div {
        let narrow = w < 850.;
        let top = if narrow { 112. } else { 64. };
        let height = h - top - 48.;
        let list_top = if narrow { 12. } else { 60. };
        self.builds_mut().unwrap().size = (((height - list_top - 56.) / 68.).floor() as usize).max(1);
        let p = self.builds().unwrap();
        let inset = self.title_inset;
        let mut header = row()
            .gap(10.)
            .child(action(ico_btn(PREV), v, "build-back", Nova::hide_builds))
            .child(txt(tr("构建中心", "Build center"), 18., INK, 680));
        if !narrow && let Some(report) = &p.report {
            header = header.child(ico(FORWARD, 14., MUTED)).child(txt(
                cap(&report.name, w - inset - 450.),
                14.,
                MUTED,
                530,
            ));
        }
        let actions = row()
            .gap(8.)
            .child(action(
                if narrow {
                    ico_btn(COPY)
                } else {
                    button(tr("复制报告", "Copy report"), 137., FIELD, COPY)
                },
                v,
                "build-copy",
                |s| {
                    s.builds_mut()?.copy_report()?;
                    s.note(tr("已复制到剪贴板", "Report copied"));
                    Ok(())
                },
            ))
            .child(action(ico_btn(ROTATE), v, "build-refresh", |s| s.build_job(Job::Refresh)));
        let mut root = studio_sky::studio(w, h).child(
            pos(inset + 14., 0., w - inset - 28., 62.)
                .items_center()
                .justify_between()
                .child(header)
                .child(actions),
        );
        if narrow {
            root = root.child(pos(12., 62., w - 24., 38.).child(tabs(v, p, w - 24., true)));
        }
        let left = if narrow { w - 24. } else { (w * 0.36).clamp(356., 460.) };
        let right = if narrow { w - 24. } else { w - 36. - left };
        if !narrow || !p.detail {
            root = root.child(pos(12., top, left, height).child(p.list(v, left, height, list_top, narrow)));
        }
        if !narrow || p.detail {
            root = root.child(pos(w - right - 12., top, right, height).child(p.details(v, right, height)));
        }
        let (message, color) = if let Some(job) = p.current {
            (
                match job {
                    Job::Refresh => tr("正在检查工程和构建环境…", "Checking project and build tools…"),
                    Job::Export => tr("正在打包并校验源文件…", "Building and verifying sources…"),
                    _ => tr("正在核对产物…", "Verifying output…"),
                }
                .into(),
                LILAC,
            )
        } else if let Some(m) = &p.problem {
            (m.clone(), RED)
        } else if !self.status.is_empty() {
            (self.status.clone(), if self.alert { RED } else { GREEN })
        } else if p.history.unreadable > 0 {
            (
                tr_format!("有 {} 条构建记录无法读取", "{} unreadable build records", p.history.unreadable),
                GOLD,
            )
        } else {
            (tr("各次构建单独保存在 Builds 目录中。", "Each build has its own folder.").into(), MUTED)
        };
        root.child(
            pos(20., h - 42., w - 40., 35.)
                .items_center()
                .child(ico(if color == RED { WARNING } else { FOLDER }, 16., color))
                .child(div().w(8.))
                .child(txt(cap(&message, w - 76.), 13., color, 510)),
        )
    }
}

fn empty(w: f32, h: f32, records: bool, busy: bool) -> Div {
    let label = if busy {
        tr("加载中…", "Loading…")
    } else if records {
        tr("还没有构建记录", "No builds yet")
    } else {
        tr("预检失败，请检查报告", "Could not load preflight. Check the report.")
    };
    pos(12., (h - 72.) * 0.5, w - 24., 66.).justify_center().child(
        v_flex()
            .items_center()
            .gap(10.)
            .child(ico(if records { CLOCK } else { EXPORT }, 24., LILAC))
            .child(txt(cap(label, w - 28.), 14., MUTED, 520)),
    )
}

fn field(y: f32, w: f32, key: &str, value: &str, color: u32) -> Div {
    pos(23., y, w - 46., 32.).items_center().justify_between().child(txt(key, 13., MUTED, 510)).child(txt(
        cap(value, w - 152.),
        14.,
        color,
        570,
    ))
}

fn message(y: f32, w: f32, text: &str, color: u32, lines: usize) -> Div {
    let mut rest = text.trim();
    let mut block = v_flex().gap(4.).w(w - 46.).overflow_hidden();
    for i in 0..lines {
        let mut part = cap(rest, w - 50.);
        if part == rest || i + 1 == lines {
            block = block.child(txt(part, 13., color, 530));
            break;
        }
        if let Some(prefix) = part.strip_suffix('…') {
            let split = prefix.rfind(' ').filter(|n| *n > prefix.len() / 2).unwrap_or(prefix.len());
            part.truncate(split);
        }
        rest = rest[part.len()..].trim_start();
        block = block.child(txt(part, 13., color, 530));
    }
    pos(23., y, w - 46., lines as f32 * 23.).child(block)
}

impl Panel {
    fn list(&self, v: &Entity<Nova>, w: f32, h: f32, top: f32, narrow: bool) -> Div {
        let mut pane = frame(w, h);
        if !narrow {
            pane = pane.child(pos(12., 12., w - 24., 36.).child(tabs(v, self, w - 24., false)));
        }
        let max = self.len().div_ceil(self.size).max(1);
        let page = (self.selected() / self.size).min(max - 1);
        let start = page * self.size;
        for i in start..self.len().min(start + self.size) {
            let (title, detail, icon, color) = if self.records {
                let b = &self.history.items[i];
                (
                    b.artifact.as_str(),
                    format!(
                        "{}  ·  {}  ·  {}",
                        platform(&b.target),
                        versions_ui::age(b.created_at),
                        &b.sha256[..8]
                    ),
                    CLOCK,
                    LILAC,
                )
            } else {
                let t = &self.report.as_ref().unwrap().targets[i];
                let (detail, icon, color) = if t.ready {
                    (tr("可构建", "Ready"), CHECK, GREEN)
                } else if !t.enabled {
                    (tr("工程未启用", "Disabled in project"), SLIDERS, MUTED)
                } else {
                    (tr("需要处理", "Needs attention"), WARNING, GOLD)
                };
                let label = if w < 400. { platform(t.target) } else { t.label };
                (label, detail.to_owned(), icon, color)
            };
            let selected = i == self.selected();
            let entry = subtle(row().w(w - 22.).h(62.).px(11.).gap(11.))
                .when(selected, |d| d.bg(c(ACTIVE)))
                .child(badge(icon, color))
                .child(
                    v_flex()
                        .gap(4.)
                        .w(w - 118.)
                        .overflow_hidden()
                        .child(txt(cap(title, w - 112.), 14., INK, 600))
                        .child(txt(cap(&detail, w - 106.), 12., color, 490)),
                )
                .child(ico(FORWARD, 14., if selected { LILAC } else { MUTED }));
            pane = pane.child(pos(10., top + (i - start) as f32 * 68., w - 22., 62.).child(action(
                entry,
                v,
                ("build-item", i),
                move |s| {
                    s.builds_mut()?.choose(i, true);
                    Ok(())
                },
            )));
        }
        if self.len() == 0 {
            pane = pane.child(empty(w, h, self.records, self.busy()));
        }
        let turn = |n: usize| {
            move |s: &mut Nova| {
                if n != page {
                    let p = s.builds_mut()?;
                    p.choose(n * p.size, false);
                }
                Ok(())
            }
        };
        pane.child(
            pos(12., h - 49., w - 24., 36.).justify_center().child(
                row()
                    .gap(12.)
                    .child(action(
                        ico_btn(PREV).when(page == 0, |d| d.opacity(0.35)),
                        v,
                        "build-prev",
                        turn(page.saturating_sub(1)),
                    ))
                    .child(txt(format!("{} / {max}", page + 1), 13., INK, 540))
                    .child(action(
                        ico_btn(FORWARD).when(page + 1 == max, |d| d.opacity(0.35)),
                        v,
                        "build-next",
                        turn((page + 1).min(max - 1)),
                    )),
            ),
        )
    }

    fn details(&self, v: &Entity<Nova>, w: f32, h: f32) -> Div {
        let mut pane = frame(w, h);
        let (name, caption, version, engine, hash) = if self.records {
            let Some(b) = self.record() else { return pane.child(empty(w, h, true, self.busy())) };
            (
                &b.artifact,
                format!("{}   ·   {}", platform(&b.target), versions_ui::age(b.created_at)),
                &b.version,
                b.engine_version.as_str(),
                &b.source_hash,
            )
        } else {
            let (Some(r), Some(t)) = (&self.report, self.target()) else {
                return pane.child(empty(w, h, false, self.busy()));
            };
            (&r.title, t.label.to_owned(), &r.version, r.engine_version, &r.source_hash)
        };
        pane = pane
            .child(pos(23., 22., w - 46., 24.).child(txt(cap(&caption, w - 64.), 14., LILAC, 620)))
            .child(pos(23., 53., w - 46., 36.).child(txt(cap(name, (w - 44.) * 0.63), 22., INK, 660)))
            .child(pos(23., 98., w - 46., 1.).child(line(w - 46.)))
            .child(field(117., w, tr("游戏版本", "Version"), version, INK))
            .child(field(154., w, tr("引擎", "Engine"), engine, INK))
            .child(field(191., w, tr("源文件摘要", "Source hash"), &hash[..16], INK));
        let controls = if self.records {
            let b = self.record().unwrap();
            let same = self.report.as_ref().map(|r| r.source_hash == *hash);
            let (state, color) = match same {
                _ if b.settings.is_some() => (tr("含试玩参数", "Playtest settings"), GOLD),
                Some(true) => (tr("与当前预检一致", "Matches preflight"), GREEN),
                Some(false) => (tr("与当前预检不同", "Differs from preflight"), GOLD),
                None => (tr("未预检", "Unchecked"), MUTED),
            };
            pane = pane
                .child(field(228., w, tr("构建来源", "Sources"), state, color))
                .child(field(265., w, tr("主产物", "Output"), &bytes(b.bytes), INK))
                .child(field(302., w, tr("签名方式", "Signing"), signing(&b.signing), INK))
                .child(pos(23., 355., w - 46., 22.).child(txt("SHA-256", 13., MUTED, 530)))
                .child(message(382., w, &b.sha256, INK, 3));
            if self.verified.is_some() {
                pane = pane.child(message(458., w, tr("校验通过", "Verification passed"), GREEN, 1));
            }
            let half = (w - 56.) / 2.;
            row()
                .gap(10.)
                .child(action(button(tr("校验", "Verify"), half, FIELD, CHECK), v, "build-verify", |s| {
                    s.build_job(Job::Verify)
                }))
                .child(action(
                    button(tr("校验并定位", "Verify & show"), half, PRIMARY, FOLDER),
                    v,
                    "build-locate",
                    |s| s.build_job(Job::Locate),
                ))
        } else {
            let r = self.report.as_ref().unwrap();
            let t = self.target().unwrap();
            let state = if r.draft_changed {
                tr("有草稿 · 仅打包正式入口", "Draft excluded")
            } else {
                tr("正式入口", "Active game")
            };
            let size = tr_format!("{} 个文件  ·  {}", "{} files  ·  {}", r.file_count, bytes(r.bytes));
            pane = pane
                .child(field(228., w, tr("工程大小", "Project size"), &size, INK))
                .child(field(
                    265.,
                    w,
                    tr("玩法", "Game"),
                    &format!("{}  ·  {}", r.dimension, super::super::center_ui::kind(&r.kind)),
                    INK,
                ))
                .child(field(
                    302.,
                    w,
                    tr("打包范围", "Selection"),
                    state,
                    if r.draft_changed { GOLD } else { INK },
                ))
                .child(pos(23., 355., w - 46., 22.).child(txt(
                    tr("平台说明", "Target notes"),
                    13.,
                    MUTED,
                    530,
                )))
                .child(message(382., w, t.note, LILAC, 2));
            let (label, color) = if let Some(m) = &t.problem {
                (m.as_str(), GOLD)
            } else {
                (tr("静态预检通过", "Static checks passed"), GREEN)
            };
            pane = pane.child(message(
                440.,
                w,
                label,
                color,
                ((h - 524.) / 23.).floor().clamp(1., 4.) as usize,
            ));
            let build = button(tr("开始构建", "Build game"), w - 46., PRIMARY, EXPORT);
            if t.ready && !self.busy() {
                action(build, v, "build-export", |s| s.build_job(Job::Export))
            } else {
                build.opacity(0.4)
            }
        };
        pane.child(pos(23., h - 75., w - 46., 1.).child(line(w - 46.)))
            .child(pos(23., h - 56., w - 46., 36.).child(controls))
    }
}
