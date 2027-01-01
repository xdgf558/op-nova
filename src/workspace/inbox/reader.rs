//! Fixed-page inspection of one complete change or all possible request recipients.
use super::*;
use std::ops::Range;

// Show one reversible JSON string per JavaScript line. A CR-only line
// terminator can end a comment just like LF. Never drop either byte.
fn script_lines(s: &str) -> Result<String> {
    let mut result = String::with_capacity(s.len());
    let mut start = 0;
    let mut push = |line: &str| -> Result<()> {
        if !result.is_empty() {
            result.push('\n');
        }
        result.push_str(
            &serde_json::to_string(line)?.replace('\u{2028}', "\\u2028").replace('\u{2029}', "\\u2029"),
        );
        Ok(())
    };
    for (i, c) in s.char_indices() {
        if !matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}') || c == '\r' && s[i..].starts_with("\r\n") {
            continue;
        }
        let end = i + c.len_utf8();
        push(&s[start..end])?;
        start = end;
    }
    if start < s.len() || s.is_empty() {
        push(&s[start..])?;
    }
    Ok(result)
}

#[derive(Default)]
pub struct Reader {
    pub sending: bool,
    text: String,
    lines: Vec<Range<usize>>,
    pages: Vec<Range<usize>>,
    columns: usize,
    rows: usize,
    pub page: usize,
}
impl Reader {
    pub fn layout(&mut self, columns: usize, rows: usize) {
        let (columns, rows) = (columns.max(1), rows.max(1));
        if self.columns == columns && self.rows == rows {
            return;
        }
        // A larger window must not enable Send while skipping earlier recipients.
        self.page = 0;
        self.rows = rows;
        self.columns = columns;
        self.lines.clear();
        let mut start = 0;
        let mut n = 0;
        for (i, c) in self.text.char_indices() {
            if c == '\n' {
                self.lines.push(start..i);
                start = i + 1;
                n = 0;
                continue;
            }
            // A column fits a full-width ideograph. Reserve the same space
            // for wide Latin capitals, less for ordinary ASCII identifiers.
            let units = match c {
                'W' | 'M' | '@' | '%' | '#' | '&' | 'm' | 'w' => 14,
                'A'..='Z' => 11,
                ' '..='~' => 9,
                _ => 14,
            };
            if n + units > columns * 14 {
                self.lines.push(start..i);
                start = i;
                n = 0;
            }
            n += units;
        }
        if start < self.text.len() {
            self.lines.push(start..self.text.len());
        }
        self.pages.clear();
        let mut start = 0;
        while start < self.lines.len() {
            let mut end = (start + rows).min(self.lines.len());
            if self.sending
                && end < self.lines.len()
                && let Some(split) = (start + 1..=end).rev().find(|&i| self.lines[i].is_empty())
            {
                // Keep a provider and its model together whenever they fit.
                end = split;
            }
            self.pages.push(start..end);
            start = end;
            while self.lines.get(start).is_some_and(Range::is_empty) {
                start += 1;
            }
        }
    }
    pub fn count(&self) -> usize {
        self.pages.len()
    }
    pub fn visible(&self) -> impl Iterator<Item = &str> {
        self.lines[self.pages[self.page].clone()].iter().map(|r| &self.text[r.clone()])
    }
    pub fn turn(&mut self, next: bool) {
        self.page = if next {
            (self.page + 1).min(self.count().saturating_sub(1))
        } else {
            self.page.saturating_sub(1)
        };
    }
}
impl Inbox {
    pub fn inspect_field(&mut self, i: usize) -> Result<()> {
        if self.busy() {
            return Ok(());
        }
        let field = self.review.as_ref().and_then(|r| r.fields.get(i)).context("No such change")?;
        let value = |v: &Option<serde_json::Value>| -> Result<String> {
            Ok(match v {
                None => tr("不存在", "Absent").into(),
                Some(serde_json::Value::String(s)) if field.file == "scripts/main.js" => script_lines(s)?,
                Some(v) => serde_json::to_string_pretty(v)?,
            })
        };
        let mut text = format!("{}\n{}", tr("文件", "File"), field.file);
        if !field.pointer.is_empty() {
            text.push_str(&format!("\n\n{}\n{}", tr("字段位置", "Field path"), field.pointer));
        }
        if let Some(id) = &field.subject {
            text.push_str(&format!("\n\n{}\n{id}", tr("对象", "Object")));
        }
        text.push_str(&format!(
            "\n\n{}\n{}\n\n{}\n{}",
            tr("当前", "Before"),
            value(&field.before)?,
            tr("采用后", "After"),
            value(&field.after)?
        ));
        self.field = i;
        self.reader = Some(Reader { text, ..Default::default() });
        Ok(())
    }
    pub fn inspect_request(&mut self) -> Result<()> {
        if self.busy() {
            return Ok(());
        }
        ensure!(self.mode == Mode::Compose, "Open the request form first");
        ensure!(crate::play::valid(self.prompt.trim(), 400), tr("请输入调整要求", "Enter your request"));
        ensure!(!self.route.candidates.is_empty(), tr("请先配置文本工具", "Configure a text tool first"));
        let pack = self.pack.as_ref().context("Select a content pack")?;
        let mut text = format!(
            "{}\n{}\n\n{}\n",
            serde_json::to_string(pack)?,
            self.prompt.trim(),
            tr("以下工具按顺序尝试，成功后停止", "Tools are tried in order until one succeeds")
        );
        for (i, target) in self.route.candidates.iter().enumerate() {
            let model = if target.model.is_empty() {
                tr("工具默认模型", "Tool default").to_owned()
            } else {
                serde_json::to_string(&target.model)?
            };
            text.push_str(&format!(
                "\n{}. {}\n   {}  {}\n",
                i + 1,
                serde_json::to_string(&target.provider)?,
                tr("模型", "Model"),
                model
            ));
        }
        self.reader = Some(Reader { text, sending: true, ..Default::default() });
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn script_details_preserve_javascript_line_boundaries_and_bytes() -> Result<()> {
        let src = "// boost\rscore += 10\r\n\tlet label = \"地堡\";\n// 中文\u{2028}run();\u{2029}// end";
        let shown = script_lines(src)?;
        assert_eq!(shown.lines().count(), 6);
        assert_eq!(shown.lines().next(), Some("\"// boost\\r\""));
        assert_eq!(shown.lines().nth(1), Some("\"score += 10\\r\\n\""));
        let lines =
            shown.lines().map(serde_json::from_str::<String>).collect::<serde_json::Result<Vec<_>>>()?;
        assert_eq!(lines.concat(), src);
        Ok(())
    }
    #[test]
    fn long_recipient_list_is_disclosed_in_order() -> Result<()> {
        let mut inbox = Inbox {
            mode: Mode::Compose,
            pack: Some("content/test.json".into()),
            prompt: "test".into(),
            ..Default::default()
        };
        for i in 0..20 {
            inbox.route.candidates.push(crate::routing::Target::new(
                &format!("收件人{i}"),
                &format!("{}-{i}", "model".repeat(36)),
            ));
        }
        inbox.inspect_request()?;
        let viewer = inbox.reader.as_mut().unwrap();
        viewer.layout(18, 13);
        assert!(viewer.count() > 10);
        let mut pages = String::new();
        for i in 0..viewer.count() {
            assert_eq!(viewer.page, i);
            pages.extend(viewer.visible());
            viewer.turn(true);
        }
        assert_eq!(pages, viewer.text.replace('\n', ""));
        assert!(pages.contains("收件人19"));
        assert_eq!(viewer.page + 1, viewer.count());
        viewer.layout(22, 18);
        assert_eq!(viewer.page, 0);
        Ok(())
    }
}
