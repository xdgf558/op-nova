use super::*;
use crate::workfile::proposals::Kind as Type;
use crate::workspace::inbox::{Inbox, Mode, Request};

const CORAL: u32 = 0xff9686;

fn label(kind: Type) -> &'static str {
    match kind {
        Type::Battle => tr("战斗规则", "Battle"),
        Type::Balance => tr("数值调整", "Balance"),
        Type::Draft => tr("玩法草稿", "Game draft"),
    }
}
fn pages(v: &Entity<Nova>, fields: bool, i: usize, size: usize, count: usize) -> Div {
    let n = count.div_ceil(size).max(1);
    let page = (i / size).min(n - 1);
    let key = if fields { "inbox-fields" } else { "inbox-pages" };
    let change = |forward| {
        move |s: &mut Nova| {
            let next = if forward { (page + 1).min(n - 1) } else { page.saturating_sub(1) };
            if s.inbox_mut()?.mode == Mode::Read && next != page {
                if fields {
                    s.inbox_mut()?.field = next * size;
                } else {
                    s.proposal_request(Request::Select(next * size))?;
                    s.inbox_mut()?.details = false;
                }
            }
            Ok(())
        }
    };
    row()
        .gap(10.)
        .child(action(ico_btn(PREV).when(page == 0, |d| d.opacity(0.35)), v, (key, 0), change(false)))
        .child(txt(format!("{} / {n}", page + 1), 13., INK, 540))
        .child(action(ico_btn(FORWARD).when(page + 1 == n, |d| d.opacity(0.35)), v, (key, 1), change(true)))
}
fn ready(mode: Mode) -> impl Fn(&mut Nova) -> Result<()> + 'static {
    move |s| {
        let p = s.inbox_mut()?;
        p.mode = mode;
        p.details = true;
        Ok(())
    }
}
impl Nova {
    pub(super) fn inbox_screen(&mut self, v: &Entity<Self>, w: f32, h: f32) -> Div {
        let compact = w < 850.;
        let y = if compact { 112. } else { 64. };
        let height = h - y - 48.;
        let p = self.inbox_mut().unwrap();
        if p.reader.is_some() {
            return p.read_screen(v, w, h);
        }
        p.per_page = (((height - 157.) / 66.).floor() as usize).max(1);
        p.page_size = (((height - 201.) / 114.).floor() as usize).max(1);
        let p = self.inbox().unwrap();
        let inset = self.title_inset;
        let mut title = row()
            .gap(10.)
            .child(action(ico_btn(PREV), v, "inbox-back", Nova::proposal_back))
            .child(txt(tr("修改提案", "Proposals"), 18., INK, 670));
        if !compact && let Some(a) = &self.design.active {
            title = title.child(ico(FORWARD, 14., MUTED)).child(txt(
                cap(&a.meta.name, w - inset - 362.),
                14.,
                MUTED,
                510,
            ));
        }
        let mut root = studio_sky::studio(w, h).child(
            pos(14. + inset, 0., w - inset - 28., 62.).items_center().justify_between().child(title).child(
                action(ico_btn(ROTATE), v, "inbox-refresh", |s| {
                    s.inbox_mut()?.mode = Mode::Read;
                    s.proposal_request(Request::Load)
                }),
            ),
        );
        if compact {
            let mut tabs = row().gap(8.);
            for (detail, title) in [(false, tr("待处理", "Pending")), (true, tr("查看变化", "Changes"))]
            {
                tabs = tabs.child(action(
                    chip((w - 32.) / 2., 36., if detail == p.details { ACTIVE } else { FIELD })
                        .child(txt(title, 13., INK, 560)),
                    v,
                    if detail { "inbox-diff" } else { "inbox-list" },
                    move |s| {
                        let p = s.inbox_mut()?;
                        p.details = detail;
                        p.mode = Mode::Read;
                        Ok(())
                    },
                ));
            }
            root = root.child(pos(12., 62., w - 24., 38.).child(tabs));
        }
        let left = if compact { w - 24. } else { (w * 0.33).clamp(331., 453.) };
        let right = if compact { w - 24. } else { w - left - 36. };
        if !compact || !p.details {
            root = root.child(pos(12., y, left, height).child(p.pending_list(v, left, height)));
        }
        if !compact || p.details {
            let panel = if p.mode == Mode::Compose {
                self.request_screen(v, p, right, height)
            } else {
                p.compare(v, right, height)
            };
            root = root.child(pos(w - right - 12., y, right, height).child(panel));
        }
        let (note, tone) = if p.busy() {
            (
                if p.mode == Mode::Compose {
                    tr("正在生成数值提案…", "Generating proposal…")
                } else {
                    tr("正在核对工程…", "Checking project…")
                }
                .to_owned(),
                LILAC,
            )
        } else if let Some(e) = &p.error {
            (e.replace(['\n', '\r'], " "), CORAL)
        } else if !self.status.is_empty() {
            (self.status.clone(), if self.alert { CORAL } else { GREEN })
        } else if p.queue.unreadable > 0 {
            (
                tr_format!(
                    "已跳过 {} 份损坏或不属于此工程的提案",
                    "Skipped {} unreadable or foreign proposals",
                    p.queue.unreadable
                ),
                GOLD,
            )
        } else {
            (
                tr("采用前自动保存快照 · 拒绝不会改变游戏", "A snapshot is saved before applying")
                    .to_owned(),
                MUTED,
            )
        };
        root.child(
            pos(19., h - 42., w - 38., 34.)
                .items_center()
                .child(ico(if tone == CORAL { WARNING } else { CLOCK }, 16., tone))
                .child(div().w(8.))
                .child(txt(cap(&note, w - 69.), 13., tone, 510)),
        )
    }

    fn request_screen(&self, v: &Entity<Self>, p: &Inbox, w: f32, h: f32) -> Div {
        let mut pane = frame(w, h);
        let pack = p.pack.as_deref().unwrap_or_default();
        let tip = tr("例如：潜伏者生命值提高到 100", "Example: give the crawler 100 HP");
        let draft = format!("{}{}{}", p.prompt, self.composing, if self.typing { "│" } else { "" });
        let field = action(
            chip(w - 38., 42., if self.typing { ACTIVE } else { FIELD })
                .px(12.)
                .justify_start()
                .overflow_hidden()
                .child(txt(
                    if draft.is_empty() { cap(tip, w - 62.) } else { tail(&draft, w - 64.) },
                    14.,
                    if draft.is_empty() { MUTED } else { INK },
                    510,
                )),
            v,
            "inbox-prompt",
            |s| {
                s.typing = true;
                Ok(())
            },
        );
        let count = p.route.candidates.len();
        let provider = match count {
            0 => tr("未配置文本工具", "No text tool configured").to_owned(),
            1 => tr("下一页核对工具及模型", "Review the tool and model next").to_owned(),
            _ => tr_format!(
                "下一页核对全部 {count} 个工具及模型",
                "Review all {count} tools and models next"
            ),
        };
        for (y, text, color, size) in [
            (20., tr("用 AI 调整数值", "AI balance request").to_owned(), INK, 17.),
            (59., pack.to_owned(), LILAC, 14.),
            (126., tr("调整要求", "What would you change?").to_owned(), INK, 14.),
            (212., tip.to_owned(), MUTED, 13.),
            (281., tr("文本工具", "Text tools").to_owned(), INK, 14.),
            (312., provider, LILAC, 13.),
            (
                367.,
                tr("发送你的要求、对象 ID 与可调数值。", "Sends your request, IDs and editable stats.")
                    .to_owned(),
                MUTED,
                13.,
            ),
            (
                395.,
                tr("由已配置的工具生成，采用前保持原样。", "Review the result before applying it.")
                    .to_owned(),
                MUTED,
                13.,
            ),
        ] {
            pane = pane.child(pos(19., y, w - 38., 24.).child(txt(cap(&text, w - 38.), size, color, 550)));
        }
        pane.child(pos(19., 157., w - 38., 44.).child(field)).child(
            pos(18., h - 58., w - 36., 37.)
                .justify_between()
                .child(action(
                    button(tr("取消", "Cancel"), 89., FIELD, ""),
                    v,
                    "inbox-compose-cancel",
                    Nova::proposal_back,
                ))
                .child(action(
                    button(tr("核对请求", "Review request"), 157., PRIMARY, PROPOSAL),
                    v,
                    "inbox-inspect",
                    |s| {
                        s.inbox_mut()?.inspect_request()?;
                        s.typing = false;
                        s.composing.clear();
                        Ok(())
                    },
                )),
        )
    }
}

impl Inbox {
    fn read_screen(&mut self, v: &Entity<Nova>, width: f32, height: f32) -> Div {
        let r = self.reader.as_mut().unwrap();
        let (w, h) = ((width - 24.).min(930.), height - 78.);
        r.layout(((w - 56.) / 14.).floor() as usize, ((h - 191.) / 21.).floor() as usize);
        let title = if r.sending {
            tr("确认发送范围", "Review recipients")
        } else {
            tr("完整字段变化", "Full change")
        };
        let mut card = frame(w, h).child(pos(20., 17., w - 40., 26.).child(txt(title, 17., INK, 630)));
        for (i, line) in r.visible().enumerate() {
            let (color, weight) = if !r.sending && line == tr("采用后", "After") {
                (GREEN, 610)
            } else if !r.sending
                && [
                    tr("文件", "File"),
                    tr("字段位置", "Field path"),
                    tr("对象", "Object"),
                    tr("当前", "Before"),
                ]
                .contains(&line)
            {
                (LILAC, 610)
            } else if r.sending && line.starts_with("   ") {
                (LILAC, 500)
            } else if r.sending && line.split_once(". ").is_some_and(|(n, _)| n.parse::<usize>().is_ok()) {
                (INK, 640)
            } else {
                (INK, 490)
            };
            card = card
                .child(pos(20., 59. + i as f32 * 21., w - 40., 21.).child(txt(line, 13., color, weight)));
        }
        let last = r.page + 1 == r.count();
        let turn = |next| {
            move |s: &mut Nova| {
                if let Some(r) = &mut s.inbox_mut()?.reader {
                    r.turn(next);
                }
                Ok(())
            }
        };
        let pages = row()
            .child(action(
                ico_btn(PREV).when(r.page == 0, |b| b.opacity(0.35)),
                v,
                "reader-prev",
                turn(false),
            ))
            .child(txt(format!("{} / {}", r.page + 1, r.count()), 13., LILAC, 560))
            .child(action(ico_btn(FORWARD).when(last, |b| b.opacity(0.35)), v, "reader-next", turn(true)));
        card = card.child(pos(14., h - 118., w - 28., 37.).justify_center().child(pages));
        let mut controls = row().w(w - 36.).justify_between().child(action(
            button(tr("返回", "Back"), 96., FIELD, PREV),
            v,
            "reader-close",
            Nova::proposal_back,
        ));
        if r.sending && last {
            controls = controls.child(action(
                button(tr("发送并生成", "Send request"), 151., PRIMARY, PROPOSAL),
                v,
                "inbox-send",
                |s| s.proposal_request(Request::Generate),
            ));
        } else if !last {
            controls = controls.child(action(
                button(tr("下一页", "Next page"), 137., FIELD, FORWARD),
                v,
                "reader-more",
                turn(true),
            ));
        }
        card = card.child(pos(18., h - 58., w - 36., 37.).child(controls));
        studio_sky::studio(width, height).child(pos((width - w) * 0.5, 58., w, h).child(card))
    }

    fn pending_list(&self, v: &Entity<Nova>, w: f32, h: f32) -> Div {
        let entries = &self.queue.items;
        let mut pane = frame(w, h).child(pos(19., 15., w - 38., 25.).child(txt(
            tr_format!("待处理  ·  {}", "Pending  ·  {}", entries.len()),
            14.,
            INK,
            620,
        )));
        let start = self.selected / self.per_page * self.per_page;
        for (i, item) in entries.iter().enumerate().skip(start).take(self.per_page) {
            let selected = i == self.selected;
            let (glyph, tone) = match item.kind {
                Type::Battle => (SWORD, GOLD),
                Type::Balance => (SLIDERS, GREEN),
                Type::Draft => (BOOK, LILAC),
            };
            let small =
                format!("{} · {} · {}", label(item.kind), versions_ui::age(item.created_at), &item.id[..7]);
            let row = subtle(row().w(w - 22.).h(60.).px(11.).gap(10.))
                .when(selected, |d| d.bg(c(ACTIVE)))
                .child(badge(glyph, tone))
                .child(
                    v_flex()
                        .gap(6.)
                        .w(w - 105.)
                        .overflow_hidden()
                        .child(txt(cap(&item.label, w - 110.), 14., INK, 600))
                        .child(txt(cap(&small, w - 104.), 12., MUTED, 490)),
                )
                .child(ico(FORWARD, 14., if selected { LILAC } else { MUTED }));
            pane = pane.child(pos(10., 46. + (i - start) as f32 * 66., w - 22., 60.).child(action(
                row,
                v,
                ("inbox-item", i),
                move |s| {
                    s.inbox_mut()?.mode = Mode::Read;
                    s.proposal_request(Request::Select(i))
                },
            )));
        }
        if entries.is_empty() && !self.busy() {
            pane = pane.child(
                pos(12., h * 0.5 - 84., w - 24., 80.).justify_center().child(
                    v_flex()
                        .gap(9.)
                        .items_center()
                        .child(ico(PROPOSAL, 25., LILAC))
                        .child(txt(tr("暂无待处理的提案", "No pending proposals"), 15., INK, 600))
                        .child(txt(
                            tr("生成玩法或战斗规则后在这里审阅", "Review new game and battle drafts here"),
                            13.,
                            MUTED,
                            490,
                        )),
                ),
            );
        }
        pane = pane.child(pos(12., h - 108., w - 24., 35.).justify_center().child(pages(
            v,
            false,
            self.selected,
            self.per_page,
            entries.len(),
        )));
        let buttons = row()
            .gap(9.)
            .child(action(
                button(tr("从草稿创建", "From draft"), (w - 39.) / 2., FIELD, BOOK),
                v,
                "inbox-draft",
                |s| {
                    s.inbox_mut()?.mode = Mode::Read;
                    s.proposal_request(Request::Draft)
                },
            ))
            .child(action(
                button(tr("AI 调整数值", "AI balance"), (w - 39.) / 2., FIELD, SLIDERS)
                    .when(self.pack.is_none(), |d| d.opacity(0.55)),
                v,
                "inbox-compose",
                |s| {
                    if s.inbox_mut()?.pack.is_none() {
                        s.inbox_mut()?.error = Some(
                            tr("请先在资源里选择内容包 JSON", "First select a content pack in Files")
                                .into(),
                        );
                        return Ok(());
                    }
                    let config = crate::routing::Settings::load()?;
                    s.inbox_mut()?.route = crate::routing::resolve(&config, 0, false);
                    s.inbox_mut()?.mode = Mode::Compose;
                    s.inbox_mut()?.details = true;
                    s.inbox_mut()?.error = None;
                    s.typing = true;
                    Ok(())
                },
            ));
        pane.child(pos(14., h - 58., w - 28., 38.).child(buttons))
    }
    fn compare(&self, v: &Entity<Nova>, w: f32, h: f32) -> Div {
        let mut pane = frame(w, h);
        let Some(current) = self.current() else {
            return pane.child(
                pos(18., h * 0.5 - 48., w - 36., 90.).justify_center().child(
                    v_flex()
                        .items_center()
                        .gap(10.)
                        .child(ico(SLIDERS, 25., LILAC))
                        .child(txt(
                            tr("选择提案比较修改前后的内容", "Select a proposal to compare changes"),
                            14.,
                            INK,
                            560,
                        ))
                        .child(txt(
                            tr(
                                "调整关卡数值请先选择内容包 JSON",
                                "For AI balance, select a content pack first",
                            ),
                            13.,
                            MUTED,
                            490,
                        )),
                ),
            );
        };
        let n = self.count();
        let note = self.review.as_ref().map_or_else(
            || label(current.kind).to_owned(),
            |d| {
                let files = d.files.len();
                let f = if files == 1 { "file" } else { "files" };
                let unit = if n == 1 { "change" } else { "changes" };
                tr_format!("{files} 个文件 · {n} 项变化", "{files} {f} · {n} {unit}")
            },
        );
        let mut header = row().w(w - 36.).justify_between().child(
            v_flex()
                .gap(6.)
                .child(txt(cap(&current.label, w - 84.), 15., INK, 620))
                .child(txt(note, 13., LILAC, 510)),
        );
        if self.review.is_some() {
            header = header.child(action(ico_btn(COPY), v, "inbox-copy", |s| {
                if let Some(d) = &s.inbox_mut()?.review {
                    crate::tools::copy(&serde_json::to_string_pretty(d)?)?;
                    s.note(tr("已复制完整变更", "Copied full comparison"));
                }
                Ok(())
            }));
        }
        pane = pane.child(pos(17., 14., w - 34., 48.).child(header));
        if let Some(diff) = &self.review {
            let start = self.field / self.page_size * self.page_size;
            for (i, field) in diff.fields.iter().enumerate().skip(start).take(self.page_size) {
                let text = |value: &Option<serde_json::Value>| {
                    let s = match value {
                        None => "—".into(),
                        Some(serde_json::Value::String(s)) => s.chars().take(240).collect(),
                        Some(other) => other.to_string(),
                    };
                    cap(&s.replace(['\n', '\r', '\t'], " "), w - 119.)
                };
                let line = |name: &str, tone: u32, value: &Option<serde_json::Value>| {
                    row()
                        .gap(6.)
                        .child(div().w(59.).child(txt(name.to_owned(), 12., tone, 540)))
                        .child(txt(text(value), 13., tone, 510))
                };
                let path = if let Some(subject) = &field.subject {
                    let name = match field.pointer.rsplit('/').next().unwrap_or("") {
                        "hp" => tr("生命值", "HP"),
                        "speed" => tr("移动速度", "Speed"),
                        "range" => tr("攻击距离", "Range"),
                        "damage" => tr("伤害", "Damage"),
                        "qty" => tr("掉落数量", "Quantity"),
                        "cooldown" => tr("冷却时间", "Cooldown"),
                        "capacity" => tr("弹匣容量", "Capacity"),
                        key => key,
                    };
                    let category = match field.pointer.split('/').nth(1) {
                        Some("rewards") => tr("奖励", "Reward"),
                        Some("enemies") => tr("敌人", "Enemy"),
                        Some("weapons") => tr("武器", "Weapon"),
                        _ => "NPC",
                    };
                    format!("{category}  ·  {subject}  ·  {name}")
                } else if field.pointer.is_empty() {
                    field.file.clone()
                } else {
                    format!("{}  ·  {}", field.file, field.pointer)
                };
                let file = diff.files.iter().position(|f| f.path == field.file).unwrap_or(0) + 1;
                let location = format!("#{file}  {}  ·  {}", field.pointer, field.file);
                let block = subtle(v_flex().gap(6.).px(13.).py(10.).w(w - 26.).h(107.).overflow_hidden())
                    .bg(c(if self.field == i { ACTIVE } else { FIELD }))
                    .child(txt(cap(&path, w - 52.), 13., INK, 610))
                    .child(txt(cap(&location, w - 52.), 12., LILAC, 480))
                    .child(line(tr("当前", "Before"), MUTED, &field.before))
                    .child(line(tr("采用后", "After"), GREEN, &field.after));
                pane = pane.child(pos(12., 74. + (i - start) as f32 * 114., w - 24., 108.).child(action(
                    block,
                    v,
                    ("inbox-field", i),
                    move |s| s.inbox_mut()?.inspect_field(i),
                )));
            }
            pane = pane.child(pos(12., h - 124., w - 24., 34.).justify_center().child(pages(
                v,
                true,
                self.field,
                self.page_size,
                n,
            )));
        } else if !self.busy() {
            let msg = self.error.as_deref().unwrap_or(tr("请刷新后再比较", "Refresh to compare again"));
            pane = pane.child(
                pos(12., h * 0.5 - 71., w - 24., 105.).justify_center().child(
                    v_flex()
                        .items_center()
                        .gap(11.)
                        .child(ico(WARNING, 25., GOLD))
                        .child(txt(cap(msg, w - 42.), 13., INK, 530))
                        .child(txt(
                            tr("可拒绝这份提案或选择其他提案", "Reject it or choose another proposal"),
                            13.,
                            MUTED,
                            500,
                        )),
                ),
            );
        }
        let reject = self.mode == Mode::Reject;
        let buttons = if self.mode == Mode::Read {
            let mut row = row().w(w - 36.).justify_between().child(action(
                button(tr("拒绝", "Reject"), 94., FIELD, CLOSE),
                v,
                "inbox-reject",
                ready(Mode::Reject),
            ));
            if self.review.is_some() {
                row = row.child(action(
                    button(tr("采用提案", "Apply proposal"), 157., PRIMARY, PROPOSAL),
                    v,
                    "inbox-accept",
                    ready(Mode::Accept),
                ));
            }
            row
        } else {
            row()
                .w(w - 36.)
                .justify_between()
                .child(action(
                    button(tr("取消", "Cancel"), 91., FIELD, ""),
                    v,
                    "inbox-cancel",
                    Nova::proposal_back,
                ))
                .child(action(
                    button(
                        if reject {
                            tr("确认拒绝", "Confirm reject")
                        } else {
                            tr("确认采用", "Confirm apply")
                        },
                        158.,
                        if reject { 0xa0444b } else { PRIMARY },
                        "",
                    ),
                    v,
                    "inbox-confirm",
                    |s| s.proposal_request(Request::Decide),
                ))
        };
        let info = match self.mode {
            Mode::Reject => tr("从待处理列表移除，保留工程原样", "Remove from the queue. No edits."),
            Mode::Accept => {
                tr("采用所有页的变化，先保存安全快照", "Apply all pages. Save a snapshot first.")
            }
            _ if self.review.is_none() => "",
            _ => tr("点击字段查看详情，右上角复制全部", "Select a change for details"),
        };
        pane.child(pos(18., h - 81., w - 36., 20.).child(txt(
            info,
            12.,
            if self.mode == Mode::Read { MUTED } else { GOLD },
            520,
        )))
        .child(pos(17., h - 56., w - 34., 37.).child(buttons))
    }
}
