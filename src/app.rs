use std::borrow::Cow;
use std::path::PathBuf;

use anyhow::Result;
use ratatui::layout::Rect;

use crate::{file, selection::Selection, theme::Theme};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoticeKind {
    Info,
    Success,
    Warning,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    pub text: String,
    pub kind: NoticeKind,
}

impl Notice {
    pub fn info(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            kind: NoticeKind::Info,
        }
    }

    pub fn success(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            kind: NoticeKind::Success,
        }
    }

    pub fn warning(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            kind: NoticeKind::Warning,
        }
    }
}

#[derive(Debug)]
pub struct App {
    pub path: PathBuf,
    pub body: String,
    pub scroll: u16,
    pub lines: usize,
    pub viewport: u16,
    pub theme: Theme,
    pub notice: Option<Notice>,
    pub should_quit: bool,
    pub selection: Option<Selection>,
    pub body_area: Rect,
}

impl App {
    pub fn new(path: PathBuf, theme: Theme) -> Result<Self> {
        let body = file::read(&path)?;
        Ok(Self {
            path,
            body,
            scroll: 0,
            lines: 0,
            viewport: 0,
            theme,
            notice: None,
            should_quit: false,
            selection: None,
            body_area: Rect::default(),
        })
    }

    pub fn title(&self) -> String {
        self.path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| self.path.display().to_string())
    }

    pub fn is_mermaid(&self) -> bool {
        self.path
            .extension()
            .and_then(|extension| extension.to_str())
            .is_some_and(|extension| {
                extension.eq_ignore_ascii_case("mermaid") || extension.eq_ignore_ascii_case("mmd")
            })
    }

    /// The body as a markdown document. Standalone Mermaid files are wrapped
    /// in a fenced block so they go through the same rendering path as
    /// Mermaid blocks embedded in markdown.
    pub fn document(&self) -> Cow<'_, str> {
        if self.is_mermaid() {
            Cow::Owned(format!(
                "````mermaid\n{}\n````\n",
                self.body.trim_end_matches('\n')
            ))
        } else {
            Cow::Borrowed(&self.body)
        }
    }

    pub fn set_viewport(&mut self, lines: usize, height: u16) {
        self.lines = lines;
        self.viewport = height;
        self.clamp();
    }

    pub fn clamp(&mut self) {
        self.scroll = self.scroll.min(self.max_scroll());
    }

    pub fn max_scroll(&self) -> u16 {
        let max = self.lines.saturating_sub(usize::from(self.viewport));
        u16::try_from(max).unwrap_or(u16::MAX)
    }

    pub fn page(&self) -> u16 {
        self.viewport.saturating_sub(1).max(1)
    }

    pub fn scroll_down(&mut self, rows: u16) {
        self.scroll = self.scroll.saturating_add(rows).min(self.max_scroll());
    }

    pub fn scroll_up(&mut self, rows: u16) {
        self.scroll = self.scroll.saturating_sub(rows);
    }

    pub fn top(&mut self) {
        self.scroll = 0;
    }

    pub fn bottom(&mut self) {
        self.scroll = self.max_scroll();
    }

    pub fn percent(&self) -> u16 {
        let max = self.max_scroll();
        if max == 0 {
            100
        } else {
            (u32::from(self.scroll) * 100 / u32::from(max)) as u16
        }
    }

    /// The 1-based number of the last line currently on screen.
    pub fn last_line(&self) -> usize {
        (usize::from(self.scroll) + usize::from(self.viewport)).min(self.lines)
    }

    pub fn at_bottom(&self) -> bool {
        self.scroll >= self.max_scroll()
    }

    pub fn reload(&mut self) {
        match file::read(&self.path) {
            Ok(body) => {
                self.body = body;
                self.clamp();
                self.notice = Some(Notice::success(format!("Reloaded {}", self.title())));
            }
            Err(error) => self.notice = Some(Notice::warning(format!("{error:#}"))),
        }
    }
}
