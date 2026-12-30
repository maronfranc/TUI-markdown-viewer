pub mod markdown;

use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Layout, Rect},
    style::{Modifier, Style},
    text::Span,
    widgets::{Block, Paragraph},
};

use crate::{
    app::{App, NoticeKind},
    selection,
};

pub const SEGMENT: &str = " · ";
pub const WRAP_MARK: &str = "…";
pub const DIVIDER: char = '─';

const HINTS: &[&str] = &[
    "j/k: scroll",
    "d/u: page",
    "g/G: top/bottom",
    "drag: copy",
    "r: reload",
    "q: quit",
];

pub fn draw(frame: &mut Frame<'_>, app: &mut App) {
    let area = frame.area();
    frame.render_widget(
        Block::new().style(Style::default().fg(app.theme.text).bg(app.theme.background)),
        area,
    );
    let [header_area, body_area, status_area] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(0),
        Constraint::Length(1),
    ])
    .areas(area);
    // The body updates the viewport and line count, so it is drawn before the
    // header reads them.
    body(frame, body_area, app);
    if let Some(selection) = app.selection {
        selection::highlight(
            frame.buffer_mut(),
            app.body_area,
            selection,
            Style::default().add_modifier(Modifier::REVERSED),
        );
    }
    header(frame, header_area, app);
    statusbar(frame, status_area, app);
}

fn header(frame: &mut Frame<'_>, area: Rect, app: &App) {
    frame.render_widget(
        Block::new().style(Style::default().bg(app.theme.surface)),
        area,
    );
    let info = format!(
        " {}%{SEGMENT}{}/{} ",
        app.percent(),
        app.last_line(),
        app.lines
    );
    let room = usize::from(area.width).saturating_sub(info.chars().count() + 1);
    let title = truncate(&format!(" {}", app.title()), room);
    frame.render_widget(
        Paragraph::new(Span::styled(title, app.theme.primary_style())),
        area,
    );
    let info_style = if app.at_bottom() {
        Style::default().fg(app.theme.success)
    } else {
        app.theme.muted_text_style()
    };
    frame.render_widget(
        Paragraph::new(Span::styled(info, info_style)).alignment(Alignment::Right),
        area,
    );
}

fn body(frame: &mut Frame<'_>, area: Rect, app: &mut App) {
    app.body_area = area;
    if area.width == 0 || area.height == 0 {
        return;
    }
    if app.body.trim().is_empty() {
        app.set_viewport(0, area.height);
        frame.render_widget(
            Paragraph::new(Span::styled("Empty file", app.theme.muted_text_style())),
            area,
        );
        return;
    }
    let document = app.document();
    let text = markdown::view_text(
        &document,
        area.width,
        app.theme.is_light(),
        app.theme.muted_text_style(),
        app.theme.primary,
    );
    drop(document);
    app.set_viewport(text.lines.len(), area.height);
    frame.render_widget(Paragraph::new(text).scroll((app.scroll, 0)), area);
}

fn statusbar(frame: &mut Frame<'_>, area: Rect, app: &App) {
    frame.render_widget(
        Block::new().style(Style::default().bg(app.theme.surface)),
        area,
    );
    let hints = truncate(
        &fit_segments(HINTS, usize::from(area.width)),
        usize::from(area.width),
    );
    let hint_width = hints.chars().count() + 1;
    if let Some(notice) = &app.notice {
        let style = match notice.kind {
            NoticeKind::Info => app.theme.muted_text_style(),
            NoticeKind::Success => Style::default().fg(app.theme.success),
            NoticeKind::Warning => Style::default().fg(app.theme.warning),
        };
        let room = usize::from(area.width).saturating_sub(hint_width);
        frame.render_widget(
            Paragraph::new(Span::styled(
                truncate(&format!(" {}", notice.text), room),
                style,
            )),
            area,
        );
    }
    frame.render_widget(
        Paragraph::new(Span::styled(
            format!("{hints} "),
            app.theme.muted_text_style(),
        ))
        .alignment(Alignment::Right),
        area,
    );
}

pub fn fit_segments<S: AsRef<str>>(segments: &[S], room: usize) -> String {
    let mut text = String::new();
    for segment in segments {
        let segment = segment.as_ref();
        let candidate = if text.is_empty() {
            segment.to_string()
        } else {
            format!("{text}{SEGMENT}{segment}")
        };
        if candidate.chars().count() > room && !text.is_empty() {
            break;
        }
        text = candidate;
    }
    text
}

pub fn truncate(text: &str, width: usize) -> String {
    if width == 0 {
        return String::new();
    }
    if text.chars().count() <= width {
        return text.to_string();
    }
    let mut cut: String = text.chars().take(width - 1).collect();
    cut.push('…');
    cut
}
