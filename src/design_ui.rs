use super::*;
use crate::design::Task;
// Keep byte ranges so wrapping a word also moves the caret to the right line.
pub(super) fn wrap(s: &str, max: f32) -> Vec<std::ops::Range<usize>> {
    let mut lines = Vec::new();
    let mut start = 0;
    let mut width = 0.;
    let mut word_start = None;
    for (at, ch) in s.char_indices() {
        if ch == '\n' {
            lines.push(start..at);
            start = at + 1;
            width = 0.;
            word_start = None;
            continue;
        }
        let n = if ch.is_ascii() { 0.59 } else { 1. };
        if at > start && width + n > max && !ch.is_ascii_whitespace() {
            // CJK and words wider than the field can break at a character.
            let (end, used) = word_start.take().filter(|_| ch.is_ascii_graphic()).unwrap_or((at, width));
            lines.push(start..end);
            start = end;
            width -= used;
        }
        width += n;
        if ch.is_whitespace() || !ch.is_ascii() {
            word_start = Some((at + ch.len_utf8(), width));
        }
    }
    lines.push(start..s.len());
    lines
}

#[test]
fn wrap_brief_in_both_languages() {
    let s = "Build a planet\n星球🌍轨道战斗";
    let lines = wrap(s, 4.5);
    let text = lines.iter().map(|r| &s[r.clone()]).collect::<Vec<_>>();
    assert_eq!(text, ["Build a ", "planet", "星球🌍轨", "道战斗"]);
    let long = "Nova abcdefghijkl";
    let pieces = wrap(long, 4.5).into_iter().map(|r| &long[r]).collect::<Vec<_>>();
    assert_eq!(pieces, ["Nova ", "abcdefg", "hijkl"]);
    assert_eq!(pieces.concat(), long);
}

fn ideas() -> [(&'static str, &'static str, &'static str); studio_sky::COUNT] {
    [
        (
            tr("轨道守卫", "Orbital Guard"),
            tr(
                "我想驾驶一架小飞船，守住星球上空的最后一座灯塔。",
                "I pilot a small ship guarding the last beacon above the planet.",
            ),
            tr(
                "敌舰轮番逼近，我要在开火、蓄能和撑起护盾之间做选择。",
                "As each fleet closes in, I can fire, charge up or raise my shields.",
            ),
        ),
        (
            tr("云端邮局", "Sky Mail"),
            tr(
                "做一款慢节奏的飞行游戏，玩家给漂浮的小岛送信。",
                "A slow-paced flying game about delivering mail to floating islands.",
            ),
            tr(
                "每封回信都会改变航线，最后能拼出一张会唱歌的地图。",
                "Each reply changes my route until the paths form a singing map.",
            ),
        ),
        (
            tr("深海回声", "Deep Echoes"),
            tr(
                "我想让玩家驾驶潜水艇，在黑暗的海沟里寻找失联的船队。",
                "Pilot a submarine into a dark trench to find a missing fleet.",
            ),
            tr(
                "声呐能照亮残骸，也会惊醒藏在礁石后的巨兽。",
                "Sonar reveals wrecks, but it also wakes the beasts behind the reef.",
            ),
        ),
        (
            tr("森林夜班车", "Midnight Tram"),
            tr(
                "玩家开着末班电车穿过森林，乘客都是迷路的小动物。",
                "Drive the last tram through a forest full of lost animals.",
            ),
            tr(
                "听它们讲故事，猜出正确的车站，天亮前把大家送回家。",
                "Listen to their stories to find each stop and get them home by dawn.",
            ),
        ),
        (
            tr("潮汐港", "Harbor Shift"),
            tr(
                "在潮汐港经营小船队，给群岛上的居民运送货物。",
                "Run a small shipping fleet serving an island town.",
            ),
            tr(
                "根据潮汐安排航线，在风暴到来前完成委托。",
                "Time your route with the tides to beat the storm.",
            ),
        ),
        (
            tr("星潮突围", "Star Surge"),
            tr("挥动水晶剑，在星龙的围攻下守住遗迹。", "Defend the ruins with a crystal blade."),
            tr(
                "收集星屑强化技能，击败最后一波星龙。",
                "Gather stardust to power up and survive the final wave.",
            ),
        ),
    ]
}

impl Nova {
    fn inspiration(&self, v: &Entity<Self>, w: f32, bottom: f32) -> Div {
        let index = self.design.idea % studio_sky::COUNT;
        let (title, a, b) = ideas()[index];
        let (line1, line2) = match index {
            0 => (
                tr("驾驶星舰，守护最后一座灯塔。", "Pilot a starship. Defend the last beacon."),
                tr("在开火、蓄能与护盾之间做出选择。", "Fire, recharge, or raise your shields."),
            ),
            1 => (
                tr("飞往云端的岛屿，给居民们送信。", "Deliver letters to the floating islands."),
                tr("用回信拼出一张会唱歌的地图。", "Turn replies into a map that sings."),
            ),
            2 => (
                tr("潜入深海，寻找失联的船队。", "Dive deep to find the lost fleet."),
                tr("小心，声呐也会唤醒沉睡的巨兽。", "Your sonar might wake a sleeping giant."),
            ),
            3 => (
                tr("驾驶末班电车，穿过夜色中的森林。", "Drive the last tram through the forest."),
                tr("听乘客的故事，送迷路的小动物回家。", "Find each lost animal’s stop before dawn."),
            ),
            4 => (
                tr("驾驶渔船，为群岛居民运送货物。", "Deliver cargo to the islanders."),
                tr("算准潮汐，赶在风暴来临前靠岸。", "Read the tides to outrun the storm."),
            ),
            _ => (
                tr("挥动水晶剑，守住最后的遗迹。", "Defend the ruins with a crystal blade."),
                tr("收集星屑，迎战从天而降的星龙。", "Gather stardust to face the sky dragons."),
            ),
        };
        let small = w < 640.;
        let scale = (w / 1530.).min((bottom - 76.) / 672.).clamp(0.65, 1.24);
        let x = if small { 24. } else { w * 0.092 };
        let y = (68. + (bottom - 68.) * 0.55 - 166. * scale).max(80.);
        let area = w - x * 2.;
        let hint = (18. * scale).max(12.);
        let size = (23. * scale).max(14.).min(area / if crate::i18n::english() { 24. } else { 19. });
        let title_size = (84. * scale).min(area / if crate::i18n::english() { 8.7 } else { 5.2 });
        let button = (46. * scale).max(35.);
        let control = |width: f32| {
            row()
                .h(button)
                .w(width)
                .justify_center()
                .rounded_full()
                .border_1()
                .border_color(Color::rgba_u8(232, 224, 255, 0.68))
                .bg(Color::rgba_u8(13, 14, 39, 0.29))
                .hover(|d| d.bg(c(ACTIVE)))
        };
        let label = if self.design.text.is_empty() {
            tr("使用示例", "Use idea")
        } else {
            tr("追加示例", "Append idea")
        };
        pos(x, y, area, 340. * scale)
            .child(
                pos(0., 0., area, 26. * scale)
                    .flex_row()
                    .items_center()
                    .gap(20. * scale)
                    .child(div().h(2.).w(38. * scale).bg(c(LILAC)))
                    .child(txt(tr("灵感示例", "Inspiration"), hint, INK, 560))
                    .child(txt(format!("{:02} / {:02}", index + 1, studio_sky::COUNT), hint, INK, 440)),
            )
            .child(
                pos(-3., 46. * scale, area, 111. * scale)
                    .items_center()
                    .child(txt(title, title_size, INK, 730)),
            )
            .child(pos(0., 172. * scale, area, 34. * scale).child(txt(line1, size, INK, 420)))
            .child(pos(0., 208. * scale, area, 34. * scale).child(txt(line2, size, INK, 420)))
            .child(
                pos(0., 284. * scale, area, button)
                    .flex_row()
                    .items_center()
                    .gap(16. * scale)
                    .child(action(
                        control(button).child(ico("M15 5l-7 7 7 7", hint + 2., INK)),
                        v,
                        "idea-prev",
                        |s| {
                            s.design.idea = (s.design.idea + studio_sky::COUNT - 1) % studio_sky::COUNT;
                            Ok(())
                        },
                    ))
                    .child(action(
                        control(button).child(ico("M9 5l7 7-7 7", hint + 2., INK)),
                        v,
                        "shuffle",
                        |s| {
                            s.design.idea = (s.design.idea + 1) % studio_sky::COUNT;
                            Ok(())
                        },
                    ))
                    .when(self.composing.is_empty(), |d| {
                        d.child(action(
                            control((166. * scale).max(124.))
                                .mx(14. * scale)
                                .child(txt(label, hint, INK, 560))
                                .child(ico("M6 18L18 6M7 6h11v11", hint, INK)),
                            v,
                            "example",
                            move |s| {
                                let prefix = &s.design.text;
                                let sep = if prefix.is_empty() { "" } else { "\n" };
                                s.design.replace(&s.lib, format!("{prefix}{sep}{a}\n{b}"), true)?;
                                s.typing = true;
                                Ok(())
                            },
                        ))
                    }),
            )
    }

    fn brief_box(&self, v: &Entity<Self>, w: f32, h: f32, size: f32) -> Div {
        let hint = self.design.text.is_empty() && self.composing.is_empty();
        let mut content = self.design.text.clone();
        if self.typing && !hint {
            content.insert_str(self.design.caret, &format!("{}│", self.composing));
        }
        let lines = wrap(&content, (w - 4.) / size);
        let step = size * 1.47;
        let visible = ((h / step).floor() as usize).max(1);
        let limit = lines.len().saturating_sub(visible);
        let offset = if self.typing {
            let caret = self.design.caret + self.composing.len();
            lines.partition_point(|line| line.start <= caret).saturating_sub(visible)
        } else {
            self.design.scroll.min(limit)
        };
        let mut input = v_flex().w(w).h(h).overflow_hidden().gap(0.);
        if hint {
            let placeholder = if w < 288. {
                tr("写下游戏构想…", "Describe your game…")
            } else {
                tr("你想做一款什么样的游戏？", "What game do you want to make?")
            };
            input = input.child(
                row()
                    .h(step)
                    .gap(12.)
                    .child(div().w(3.).h(size * 1.25).rounded(2.).bg(c(LILAC)))
                    .child(txt(placeholder, size, 0xd5d5ed, 460)),
            );
        } else {
            for line in lines.iter().skip(offset).take(visible) {
                input = input.child(div().w_full().h(step).flex_shrink_0().child(txt(
                    &content[line.clone()],
                    size,
                    if self.select_all { LILAC } else { INK },
                    460,
                )));
            }
        }
        let state = v.clone();
        action(
            input.on_scroll_wheel(move |e, _, app| {
                if limit == 0 {
                    return false;
                }
                state.update(app, |s, cx| {
                    s.typing = false;
                    s.design.scroll =
                        if e.delta_y > 0. { (offset + 1).min(limit) } else { offset.saturating_sub(1) };
                    cx.notify()
                });
                true
            }),
            v,
            "brief",
            |s| {
                s.typing = true;
                s.design.editing = true;
                Ok(())
            },
        )
    }
    fn tasks(&self, v: &Entity<Self>, width: f32, height: f32) -> Div {
        let plan = self.design.plan.as_ref().unwrap();
        let inner = width - 48.;
        let mut panel = glass(v_flex().w(width).h(height).p(23.).gap(14.), 0.94).child(
            row()
                .w(inner)
                .justify_between()
                .child(txt(short(&plan.title, ((inner - 136.) / 24.) as usize), 24., INK, 700))
                .child(action(
                    chip(106., 32., FIELD).child(txt(tr("修改整体描述", "Edit brief"), 12., INK, 550)),
                    v,
                    "edit-brief",
                    |s| {
                        s.design.editing = true;
                        s.typing = true;
                        Ok(())
                    },
                )),
        );
        for line in wrap(&plan.pitch, inner / 14. - 2.).into_iter().take(2) {
            panel = panel.child(txt(&plan.pitch[line], 14., 0xc9cbe1, 450))
        }
        let count = if height > 568. { 4 } else { 3 };
        let pages = plan.tasks.len().div_ceil(count).max(1);
        let page = self.design.page.min(pages - 1);
        panel = panel.child(
            row()
                .w(inner)
                .justify_between()
                .child(
                    row()
                        .gap(if inner < 510. { 5. } else { 14. })
                        .when(inner >= 510., |d| {
                            d.child(txt(
                                tr_format!("制作清单   ·   {} 项", "Tasks   ·   {}", plan.tasks.len()),
                                14.,
                                LILAC,
                                650,
                            ))
                        })
                        .child(action(
                            chip(if inner < 380. { 89. } else { 124. }, 33., PRIMARY)
                                .when(inner >= 380., |d| d.child(ico(PHOTO, 16., ON_PRIMARY)))
                                .child(txt(tr("生成美术", "Generate art"), 13., ON_PRIMARY, 630)),
                            v,
                            "art-plan",
                            Nova::show_art,
                        ))
                        .child(action(
                            chip(if inner < 380. { 78. } else { 112. }, 33., FIELD)
                                .when(inner >= 380., |d| d.child(ico(ROUTE, 16., INK)))
                                .child(txt(tr("调度制作", "Task queue"), 13., INK, 600)),
                            v,
                            "queue",
                            |s| {
                                s.show_dispatch(3);
                                Ok(())
                            },
                        )),
                )
                .child(
                    row()
                        .child(action(ico_btn("M14 6l-6 6 6 6"), v, "task-prev", move |s| {
                            s.design.page = page.saturating_sub(1);
                            Ok(())
                        }))
                        .child(txt(format!("{} / {pages}", page + 1), 12., MUTED, 500))
                        .child(action(ico_btn("M10 6l6 6-6 6"), v, "task-next", move |s| {
                            s.design.page = (page + 1).min(pages - 1);
                            Ok(())
                        })),
                ),
        );
        for (i, t) in plan.tasks.iter().enumerate().skip(page * count).take(count) {
            let task: Task = t.clone();
            let (icon, kind) = match t.kind.as_str() {
                "battle" => (SWORD, tr("战斗脚本", "Battle script")),
                "model" => (CUBE, tr("3D 模型", "3D model")),
                _ => (PHOTO, tr("图像", "Image")),
            };
            let label = v_flex()
                .gap(6.)
                .w(inner - 108.)
                .child(row().child(txt(kind, 12., LILAC, 500)).child(txt(&t.name, 15., INK, 600)))
                .child(txt(&t.brief, 13., MUTED, 450));
            panel = panel.child(action(
                chip(inner, 78., FIELD)
                    .px(14.)
                    .rounded(12.)
                    .justify_between()
                    .child(ico(icon, 21., LILAC))
                    .child(label)
                    .child(ico("M9 5l7 7-7 7", 16., INK)),
                v,
                ("task", i),
                move |s| s.task(&task),
            ));
        }
        panel
    }
    fn dimensions(&self, v: &Entity<Self>, scale: f32) -> Div {
        let pref = crate::design::preference(&self.lib);
        let size = (17. * scale).max(13.);
        let mut controls = row().gap(9. * scale);
        for (key, name, symbol) in
            [("auto", tr("自动", "Auto"), SPARK), ("2D", "2D", PHOTO), ("3D", "3D", CUBE)]
        {
            let selected = pref == key;
            let button = row()
                .w(if key == "auto" { 108. * scale } else { 96. * scale })
                .h((44. * scale).max(34.))
                .justify_center()
                .gap(7. * scale)
                .rounded_full()
                .border_1()
                .border_color(if selected { c(0xd1a4ff) } else { Color::rgba_u8(229, 222, 255, 0.18) })
                .bg(if selected {
                    Color::rgba_u8(168, 121, 224, 0.26)
                } else {
                    Color::rgba_u8(15, 15, 38, 0.18)
                })
                .hover(|d| d.bg(c(ACTIVE)))
                .child(ico(symbol, size + 3., if selected { LILAC } else { INK }))
                .child(txt(name, size, INK, 560));
            controls = controls.child(action(button, v, key, move |s| {
                crate::design::change_dimension(&s.lib, key)?;
                s.design.flat = crate::design::flat(&s.lib);
                s.design.draft_flat = crate::design::draft_flat(&s.lib);
                s.design.plan = crate::design::read_plan(&s.lib, &s.design.text);
                s.design.page = 0;
                Ok(())
            }));
        }
        controls
    }
    fn reference_strip(&self, v: &Entity<Self>, width: f32) -> Div {
        let mut strip = row().w(width).h(50.).gap(8.);
        let tile = ((width + 8.) / self.design.refs.len().max(1) as f32 - 8.).min(148.);
        for (index, reference) in self.design.refs.iter().enumerate() {
            let id = reference.item.id.clone();
            let pic = crate::art::Media::Photo(reference.bytes.clone(), reference.key, reference.ratio);
            let label = if reference.item.video {
                tr_format!("视频 · {}帧", "Video · {}", reference.item.frames)
            } else {
                tr("图片", "Image").into()
            };
            let preview = row()
                .gap(5.)
                .h(42.)
                .child(div().w(if tile < 84. { 25. } else { 40. }).h(40.).child(Art {
                    media: Some(pic),
                    camera: Camera::default(),
                    main: false,
                }))
                .when(tile >= 138., |d| d.child(txt(label, 11., INK, 530)));
            strip = strip.child(
                chip(tile, 48., if self.design.preview_ref == index { ACTIVE } else { FIELD })
                    .gap(3.)
                    .child(action(preview, v, ("preview-ref", index), move |s| {
                        s.design.preview_ref = index;
                        Ok(())
                    }))
                    .child(action(
                        subtle(row().h(34.).w(22.).justify_center()).child(ico(CLOSE, 15., INK)),
                        v,
                        format!("remove-{id}"),
                        move |s| s.remove_ref(&id),
                    )),
            );
        }
        strip
    }

    fn design_dock(&self, v: &Entity<Self>, area: Rect, scale: f32) -> Div {
        let (w, h) = (area.size.x, area.size.y);
        let stacked = w < 610.;
        let compact = w < 800.;
        let pad = if stacked { 16. } else { 42. * scale };
        let size = (17. * scale).max(13.);
        let top = if stacked { 16. } else { 30. * scale };
        let refs = if self.design.refs.is_empty() { 0. } else { 60. };
        let action_h = (55. * scale).max(41.);
        let y = h - action_h - if stacked { 15. } else { 25. * scale };
        let row_y = if stacked { y - 50. } else { y };
        let counter = (98. * scale).max(86.);
        let input_w = w - pad * 2. - counter;
        let mut dock = glass(pos(area.origin.x, area.origin.y, w, h), 0.61)
            .rounded(24.)
            .border_color(c(if self.typing { LILAC } else { 0x9696b5 }))
            .child(pos(pad, top, input_w, row_y - top - refs - 6.).child(self.brief_box(
                v,
                input_w,
                row_y - top - refs - 6.,
                if self.design.text.is_empty() { (22. * scale).max(14.) } else { (19. * scale).max(14.) },
            )))
            .child(pos(w - pad - counter + 13., top, counter, 27.).justify_end().child(txt(
                format!("{} / 5000", self.design.text.chars().count()),
                (16. * scale).max(11.),
                0xe3e3f7,
                450,
            )));
        if !crate::existing::inspection(&self.design.text) {
            dock = dock
                .child(pos(w - pad - 76., top + 27., 80., 30.).child(guidelines_ui::preview_button(v, 4)));
        }
        if refs > 0. {
            dock = dock.child(
                pos(pad, row_y - refs, w - pad * 2., 52.).child(self.reference_strip(v, w - pad * 2.)),
            );
        }
        let media = action(
            subtle(row().h(40.).gap(10. * scale))
                .child(ico(PHOTO, size + 9., INK))
                .when(!compact, |d| d.child(txt(tr("图片或视频", "Paste media"), size, INK, 540))),
            v,
            "paste-visual",
            Nova::paste_brief,
        );
        let options = row()
            .gap(if compact { 10. } else { 30. * scale })
            .child(media)
            .child(divider(22. * scale))
            .child(self.dimensions(v, scale));
        let primary_w = if stacked {
            w - 2. * pad
        } else if !compact && crate::i18n::english() {
            // Keep room for both the English action and its accelerator.
            (340. * scale).max(266.)
        } else if !compact {
            (282. * scale).max(232.)
        } else {
            282. * scale
        };
        let label = if self.busy.is_some() {
            tr("正在生成…", "Generating…")
        } else if crate::existing::inspection(&self.design.text) {
            tr("本机检查", "Inspect locally")
        } else {
            tr("AI 生成游戏", "Generate game")
        };
        let generate = action(
            chip(primary_w, action_h, PRIMARY)
                .rounded(14.)
                .gap(12. * scale)
                .child(ico(SPARK, size + 7., ON_PRIMARY))
                .child(txt(label, (20. * scale).max(14.), ON_PRIMARY, 670))
                .when(!compact, |d| {
                    d.child(txt(
                        if cfg!(target_os = "macos") { "Cmd + Enter" } else { "Ctrl + Enter" },
                        (13. * scale).max(11.),
                        0x392755,
                        540,
                    ))
                }),
            v,
            "split",
            |s| s.run(4),
        );
        dock.child(pos(pad, row_y, w - pad * 2., action_h).items_center().child(options)).child(
            pos(if stacked { pad } else { w - 25. * scale - primary_w }, y, primary_w, action_h)
                .child(generate),
        )
    }

    fn draft_screen(&self, v: &Entity<Self>, w: f32, h: f32) -> Div {
        let scale = (w / 1530.).min(h / 1028.).clamp(0.75, 1.22);
        let width = if w < 950. { w - 32. } else { (w * 0.845).min(1580.) };
        let x = (w - width) * 0.5;
        let references = !self.design.refs.is_empty();
        let mut height = if width < 610. { 219. } else { 216. * scale };
        if references {
            height += 60.;
        }
        if self.design.text.lines().count() > 2 || self.design.text.chars().count() > (width / 15.) as usize
        {
            height = (height + 0.18 * h).min(h - 365.);
        }
        let y = h - height - (h * 0.063).clamp(44., 84.);
        let area = Rect::xywh(x, y, width, height);
        let top_end = if self.design.plan.is_some() { y - 48. } else { y };
        let mut body = div()
            .size_full()
            .bg(c(BG))
            .child(studio_sky::scene(
                w,
                h,
                self.design.idea,
                Some(area),
                if references { 0.36 } else { 0. },
            ))
            .child(self.bar(v, w));
        if let Some(item) = self.design.refs.get(self.design.preview_ref) {
            let maxh = (top_end - 130.).max(1.);
            let ph = maxh.min((width - 32.) / item.ratio);
            let pw = ph * item.ratio;
            let pic = crate::art::Media::Photo(item.bytes.clone(), item.key, item.ratio);
            body = body.child(
                glass(pos((w - pw) * 0.5 - 6., (top_end + 60. - ph) * 0.5 - 6., pw + 12., ph + 12.), 0.84)
                    .rounded(14.)
                    .child(pos(5., 5., pw, ph).child(Art {
                        media: Some(pic),
                        camera: Camera::default(),
                        main: false,
                    })),
            );
        } else if top_end > 307. {
            body = body.child(self.inspiration(v, w, top_end));
        }
        if self.design.plan.is_some() {
            body = body.child(pos(x, y - 48., 160., 38.).child(action(
                chip(152., 36., FIELD).child(ico(BACK, 15., LILAC)).child(txt(
                    tr("返回制作清单", "Back to tasks"),
                    13.,
                    INK,
                    560,
                )),
                v,
                "manual",
                |s| {
                    s.design.editing = false;
                    Ok(())
                },
            )));
        }
        body.child(self.design_dock(v, area, scale))
    }

    pub(super) fn design_screen(&self, v: &Entity<Self>, w: f32, h: f32) -> Div {
        if self.design.plan.is_none() || self.design.editing {
            return self.draft_screen(v, w, h);
        }
        let narrow = w < 950.;
        let width = if narrow { w - 32. } else { (w * 0.57).clamp(618., 850.) };
        let height = (h - 177.).clamp(488., 620.);
        let left = if narrow { 16. } else { (w * 0.065).min(140.) };
        let y = 60. + (h - 90. - height) * 0.44;
        let mut body = div().size_full().bg(c(BG));
        if let Some(media) = self.bound.get("background").and_then(|s| self.cache.get(s)) {
            body = body
                .child(studio_sky::backdrop(w, h, Some(media)))
                .child(pos(0., 0., w, h).bg(Color::rgba_u8(7, 10, 25, 0.38)));
        } else {
            body = body.child(studio_sky::scene(w, h, self.design.idea, None, 0.28));
        }
        if !narrow && let Some(game) = self.design.playable().and_then(|p| p.game.as_ref()) {
            let x = left + width + 32.;
            let pw = (w - x - 32.).min(605.);
            body = body.child(self.preview(v, game, Rect::xywh((w + x - 32. - pw) * 0.5, y, pw, height)));
        }
        body.child(self.bar(v, w)).child(pos(left, y, width, height).child(self.tasks(v, width, height)))
    }
}
