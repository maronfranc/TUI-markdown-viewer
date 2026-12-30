use crossterm::event::{
    KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use ratatui::{buffer::Buffer, layout::Position};

use crate::{
    app::{App, Notice},
    selection::{Point, Selection, selected_text},
};

const SCROLL_ROWS: u16 = 3;

pub fn handle_key(app: &mut App, key: KeyEvent) {
    if key.kind == KeyEventKind::Release {
        return;
    }
    // A selection can be dismissed with Esc without leaving the viewer.
    if app.selection.take().is_some() && key.code == KeyCode::Esc {
        return;
    }
    let page = app.page();
    match key.code {
        KeyCode::Esc | KeyCode::Char('q') => app.should_quit = true,
        KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => {
            app.should_quit = true;
        }
        KeyCode::Down | KeyCode::Char('j') => app.scroll_down(SCROLL_ROWS),
        KeyCode::Up | KeyCode::Char('k') => app.scroll_up(SCROLL_ROWS),
        KeyCode::PageDown | KeyCode::Char('d') | KeyCode::Char(' ') => app.scroll_down(page),
        KeyCode::PageUp | KeyCode::Char('u') => app.scroll_up(page),
        KeyCode::Home | KeyCode::Char('g') => app.top(),
        KeyCode::End | KeyCode::Char('G') => app.bottom(),
        KeyCode::Char('r') => app.reload(),
        _ => {}
    }
}

/// Handle a mouse event against the last drawn frame.
///
/// Returns the selected text when a drag is released, so the caller can put it
/// on the clipboard.
pub fn handle_mouse(app: &mut App, mouse: MouseEvent, buffer: &Buffer) -> Option<String> {
    let area = app.body_area;
    match mouse.kind {
        MouseEventKind::Down(MouseButton::Left) => {
            app.selection = None;
            if area.contains(Position::new(mouse.column, mouse.row)) {
                app.selection = Some(Selection::new(point(area, mouse.column, mouse.row)));
            }
            None
        }
        MouseEventKind::Drag(MouseButton::Left) => {
            let mut selection = app.selection?;
            if mouse.row < area.y {
                app.scroll_up(1);
            } else if mouse.row >= area.y.saturating_add(area.height) {
                app.scroll_down(1);
            }
            selection.extend(point(area, mouse.column, mouse.row));
            app.selection = Some(selection);
            None
        }
        MouseEventKind::Up(MouseButton::Left) => {
            let mut selection = app.selection?;
            selection.extend(point(area, mouse.column, mouse.row));
            let text = (!selection.is_empty())
                .then(|| selected_text(buffer, area, selection))
                .flatten();
            let Some(text) = text else {
                app.selection = None;
                return None;
            };
            app.selection = Some(selection);
            app.notice = Some(Notice::success(copied(&text)));
            Some(text)
        }
        MouseEventKind::ScrollUp => {
            app.selection = None;
            app.scroll_up(SCROLL_ROWS);
            None
        }
        MouseEventKind::ScrollDown => {
            app.selection = None;
            app.scroll_down(SCROLL_ROWS);
            None
        }
        _ => None,
    }
}

/// The event's cell as a point relative to the document area, clamped to it.
fn point(area: ratatui::layout::Rect, column: u16, row: u16) -> Point {
    Point::new(row.saturating_sub(area.y), column.saturating_sub(area.x)).clamp(area)
}

fn copied(text: &str) -> String {
    let lines = text.lines().count();
    if lines > 1 {
        return format!("Copied {lines} lines");
    }
    let chars = text.chars().count();
    format!("Copied {chars} char{}", if chars == 1 { "" } else { "s" })
}
