use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
};

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use ratatui::{
    Terminal,
    backend::TestBackend,
    style::{Color, Modifier, Style},
};
use tui_markdown_viewer::{
    app::{App, NoticeKind},
    file, input,
    theme::{self, Theme},
    ui,
    ui::markdown,
};

static NEXT: AtomicUsize = AtomicUsize::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "tui-markdown-viewer-test-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn app_with(body: &str) -> (TempDir, App) {
    app_named(body, "doc.md")
}

fn app_named(body: &str, name: &str) -> (TempDir, App) {
    let dir = TempDir::new();
    let path = dir.path().join(name);
    fs::write(&path, body).unwrap();
    let app = App::new(path, Theme::dark()).unwrap();
    (dir, app)
}

fn text_lines(text: ratatui::text::Text<'_>) -> Vec<String> {
    text.lines
        .iter()
        .map(|line| {
            line.spans
                .iter()
                .map(|span| span.content.as_ref())
                .collect()
        })
        .collect()
}

#[test]
fn a_relative_path_resolves_against_the_given_base() {
    let dir = TempDir::new();
    fs::write(dir.path().join("notes.md"), "# Notes\n").unwrap();
    let resolved = file::resolve_from(Path::new("notes.md"), dir.path()).unwrap();
    assert_eq!(resolved, dir.path().join("notes.md"));
}

#[test]
fn an_absolute_path_is_kept() {
    let dir = TempDir::new();
    let path = dir.path().join("notes.md");
    fs::write(&path, "# Notes\n").unwrap();
    let resolved = file::resolve_from(&path, Path::new("/")).unwrap();
    assert_eq!(resolved, path);
}

#[test]
fn a_missing_path_is_rejected() {
    let dir = TempDir::new();
    let error = file::resolve_from(Path::new("gone.md"), dir.path()).unwrap_err();
    assert!(error.to_string().contains("does not exist"));
}

#[test]
fn a_directory_is_rejected() {
    let dir = TempDir::new();
    let error = file::resolve_from(dir.path(), Path::new("/")).unwrap_err();
    assert!(error.to_string().contains("is not a file"));
}

#[test]
fn an_invalid_utf8_file_is_rejected() {
    let dir = TempDir::new();
    let path = dir.path().join("bad.md");
    fs::write(&path, [0xff, 0xfe]).unwrap();
    let error = App::new(path, Theme::dark()).unwrap_err();
    assert!(error.to_string().contains("UTF-8"));
}

#[test]
fn scrolling_clamps_to_the_document() {
    let (_dir, mut app) = app_with(&"line\n".repeat(100));
    app.set_viewport(100, 10);
    assert_eq!(app.max_scroll(), 90);
    app.scroll_down(1000);
    assert_eq!(app.scroll, 90);
    app.scroll_up(5);
    assert_eq!(app.scroll, 85);
    app.top();
    assert_eq!(app.scroll, 0);
    assert_eq!(app.percent(), 0);
    app.bottom();
    assert_eq!(app.scroll, 90);
    assert_eq!(app.percent(), 100);
}

#[test]
fn the_line_counter_tracks_the_viewport_and_the_bottom() {
    let (_dir, mut app) = app_with(&"line\n".repeat(100));
    app.set_viewport(100, 10);
    assert_eq!(app.last_line(), 10);
    assert!(!app.at_bottom());
    app.scroll_down(5);
    assert_eq!(app.last_line(), 15);
    app.bottom();
    assert_eq!(app.last_line(), 100);
    assert!(app.at_bottom());
}

#[test]
fn a_short_document_starts_at_the_bottom() {
    let (_dir, mut app) = app_with("# Title\n");
    app.set_viewport(1, 10);
    assert_eq!(app.last_line(), 1);
    assert!(app.at_bottom());
}

#[test]
fn j_and_k_scroll_three_lines() {
    let (_dir, mut app) = app_with(&"line\n".repeat(100));
    app.set_viewport(100, 10);
    input::handle_key(
        &mut app,
        KeyEvent::new(KeyCode::Char('j'), KeyModifiers::NONE),
    );
    assert_eq!(app.scroll, 3);
    input::handle_key(
        &mut app,
        KeyEvent::new(KeyCode::Char('k'), KeyModifiers::NONE),
    );
    assert_eq!(app.scroll, 0);
}

#[test]
fn a_short_document_cannot_scroll() {
    let (_dir, mut app) = app_with("# Title\n");
    app.set_viewport(1, 10);
    app.bottom();
    assert_eq!(app.scroll, 0);
    assert_eq!(app.percent(), 100);
}

#[test]
fn reload_picks_up_file_changes() {
    let (_dir, mut app) = app_with("first\n");
    fs::write(&app.path, "second\n").unwrap();
    app.reload();
    assert_eq!(app.body, "second\n");
    assert_eq!(
        app.notice.as_ref().map(|notice| notice.kind),
        Some(NoticeKind::Success)
    );
}

#[test]
fn reload_reports_a_missing_file() {
    let (_dir, mut app) = app_with("first\n");
    fs::remove_file(&app.path).unwrap();
    app.reload();
    assert_eq!(app.body, "first\n");
    assert_eq!(
        app.notice.as_ref().map(|notice| notice.kind),
        Some(NoticeKind::Warning)
    );
}

#[test]
fn a_theme_file_overrides_only_the_colours_it_names() {
    let theme = theme::parse(r#"{"primary": "e5a55a"}"#).unwrap();
    assert_eq!(theme.primary, Color::Rgb(229, 165, 90));
    assert_eq!(theme.background, Theme::dark().background);
}

#[test]
fn colours_accept_hex_and_rgb_triplets() {
    assert_eq!(theme::parse_color("#ff0000"), Some(Color::Rgb(255, 0, 0)));
    assert_eq!(
        theme::parse_color("10, 20, 30"),
        Some(Color::Rgb(10, 20, 30))
    );
    assert_eq!(theme::parse_color("nope"), None);
}

#[test]
fn a_light_background_makes_a_light_theme() {
    let theme = theme::parse(r#"{"background": "f8fafc"}"#).unwrap();
    assert!(theme.is_light());
    assert!(!Theme::dark().is_light());
}

#[test]
fn an_invalid_colour_is_an_error() {
    let error = theme::parse(r#"{"primary": "zzz"}"#).unwrap_err();
    assert!(error.contains("primary"));
}

#[test]
fn the_embedded_theme_is_valid() {
    let theme = theme::default_theme();
    assert_eq!(theme.name, "dark amber");
}

#[test]
fn markdown_renders_headings_and_wraps_long_lines() {
    let body = format!("# Title\n\n{}\n", "word ".repeat(20));
    let text = markdown::view_text(
        &body,
        20,
        false,
        Style::default(),
        Color::Rgb(122, 162, 247),
    );
    let lines: Vec<String> = text
        .lines
        .iter()
        .map(|line| {
            line.spans
                .iter()
                .map(|span| span.content.as_ref())
                .collect()
        })
        .collect();
    assert!(lines.iter().any(|line| line.contains("Title")));
    assert!(lines.iter().any(|line| line.ends_with('…')));
}

#[test]
fn mermaid_code_blocks_render_as_text_diagrams() {
    let body = "```mermaid\ngraph LR; A[Build] --> B[Test]\n```\n";
    let text = markdown::view_text(body, 80, false, Style::default(), Color::Rgb(122, 162, 247));
    let lines = text_lines(text);
    let joined = lines.join("\n");
    assert!(joined.contains("Build"));
    assert!(joined.contains("Test"));
    assert!(joined.contains('┌') || joined.contains('│'));
    assert!(!joined.contains("graph LR"));
}

#[test]
fn an_invalid_mermaid_block_falls_back_to_its_source() {
    let body = "```mermaid\nnot a mermaid diagram\n```\n";
    let text = markdown::view_text(body, 80, false, Style::default(), Color::Rgb(122, 162, 247));
    let joined = text_lines(text).join("\n");
    assert!(joined.contains("not a mermaid diagram"));
}

#[test]
fn mermaid_file_extensions_are_recognized() {
    for name in [
        "diagram.mermaid",
        "diagram.mmd",
        "diagram.MMD",
        "diagram.Mermaid",
    ] {
        let (_dir, app) = app_named("graph LR\n  A --> B\n", name);
        assert!(app.is_mermaid(), "{name} should be treated as Mermaid");
    }
    let (_dir, app) = app_with("graph LR\n  A --> B\n");
    assert!(!app.is_mermaid());
}

#[test]
fn a_standalone_mermaid_file_renders_as_a_diagram() {
    let body = "---\ntitle: Auth diagram\nconfig:\n  darkMode: true\n---\ngraph LR\n  A[Build] --> B[Test]\n";
    let (_dir, app) = app_named(body, "diagram.mermaid");
    let document = app.document();
    let text = markdown::view_text(
        &document,
        80,
        false,
        Style::default(),
        Color::Rgb(122, 162, 247),
    );
    let joined = text_lines(text).join("\n");
    assert!(joined.contains("Build"));
    assert!(joined.contains("Test"));
    assert!(!joined.contains("graph LR"));
    assert!(!joined.contains("title: Auth diagram"));
}

#[test]
fn non_mermaid_code_blocks_stay_as_code() {
    let body = "```rust\nfn main() {}\n```\n";
    let text = markdown::view_text(body, 80, false, Style::default(), Color::Rgb(122, 162, 247));
    let joined = text_lines(text).join("\n");
    assert!(joined.contains("fn main() {}"));
}

#[test]
fn the_viewer_draws_the_file_title_and_hints() {
    let (_dir, mut app) = app_with("# Hello\n\nworld\n");
    let mut terminal = Terminal::new(TestBackend::new(100, 10)).unwrap();
    terminal.draw(|frame| ui::draw(frame, &mut app)).unwrap();
    let buffer = terminal.backend().buffer();
    let text: String = buffer.content().iter().map(|cell| cell.symbol()).collect();
    assert!(text.contains("doc.md"));
    assert!(text.contains("Hello"));
    assert!(text.contains("q: quit"));
}

#[test]
fn jumping_to_the_bottom_after_a_draw_reaches_the_last_line() {
    let (_dir, mut app) = app_with(&"line\n".repeat(100));
    let mut terminal = Terminal::new(TestBackend::new(40, 10)).unwrap();
    terminal.draw(|frame| ui::draw(frame, &mut app)).unwrap();
    app.bottom();
    assert!(app.max_scroll() > 0);
    assert_eq!(app.scroll, app.max_scroll());
}

fn header_slash_color(terminal: &Terminal<TestBackend>) -> Color {
    let buffer = terminal.backend().buffer();
    (0..buffer.area.width)
        .filter_map(|column| buffer.cell((column, 0)))
        .find(|cell| cell.symbol() == "/")
        .map(|cell| cell.fg)
        .unwrap()
}

#[test]
fn the_header_counter_turns_success_at_the_bottom() {
    let (_dir, mut app) = app_with(&"line\n".repeat(100));
    let mut terminal = draw(&mut app, 40, 10);
    let buffer = terminal.backend().buffer();
    let header: String = buffer.content()[..usize::from(buffer.area.width)]
        .iter()
        .map(|cell| cell.symbol())
        .collect();
    assert!(header.contains(&format!("/{}", app.lines)));
    assert_eq!(header_slash_color(&terminal), app.theme.muted_text);
    app.bottom();
    terminal.draw(|frame| ui::draw(frame, &mut app)).unwrap();
    assert_eq!(header_slash_color(&terminal), app.theme.success);
}

fn mouse(kind: MouseEventKind, column: u16, row: u16) -> MouseEvent {
    MouseEvent {
        kind,
        column,
        row,
        modifiers: KeyModifiers::NONE,
    }
}

fn draw(app: &mut App, width: u16, height: u16) -> Terminal<TestBackend> {
    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
    terminal.draw(|frame| ui::draw(frame, app)).unwrap();
    terminal
}

#[test]
fn dragging_over_text_selects_and_copies_it() {
    let (_dir, mut app) = app_with("# Hello\n\nworld\n");
    let terminal = draw(&mut app, 40, 10);
    let buffer = terminal.backend().buffer();
    input::handle_mouse(
        &mut app,
        mouse(MouseEventKind::Down(MouseButton::Left), 0, 1),
        buffer,
    );
    input::handle_mouse(
        &mut app,
        mouse(MouseEventKind::Drag(MouseButton::Left), 4, 3),
        buffer,
    );
    let copied = input::handle_mouse(
        &mut app,
        mouse(MouseEventKind::Up(MouseButton::Left), 4, 3),
        buffer,
    );
    assert_eq!(copied.as_deref(), Some("Hello\n\nworld"));
    assert_eq!(
        app.notice.as_ref().map(|notice| notice.kind),
        Some(NoticeKind::Success)
    );
}

#[test]
fn dragging_backwards_copies_in_reading_order() {
    let (_dir, mut app) = app_with("# Hello\n\nworld\n");
    let terminal = draw(&mut app, 40, 10);
    let buffer = terminal.backend().buffer();
    input::handle_mouse(
        &mut app,
        mouse(MouseEventKind::Down(MouseButton::Left), 4, 3),
        buffer,
    );
    input::handle_mouse(
        &mut app,
        mouse(MouseEventKind::Drag(MouseButton::Left), 0, 1),
        buffer,
    );
    let copied = input::handle_mouse(
        &mut app,
        mouse(MouseEventKind::Up(MouseButton::Left), 0, 1),
        buffer,
    );
    assert_eq!(copied.as_deref(), Some("Hello\n\nworld"));
}

#[test]
fn a_click_without_a_drag_copies_nothing() {
    let (_dir, mut app) = app_with("hello\n");
    let terminal = draw(&mut app, 40, 10);
    let buffer = terminal.backend().buffer();
    input::handle_mouse(
        &mut app,
        mouse(MouseEventKind::Down(MouseButton::Left), 2, 1),
        buffer,
    );
    let copied = input::handle_mouse(
        &mut app,
        mouse(MouseEventKind::Up(MouseButton::Left), 2, 1),
        buffer,
    );
    assert_eq!(copied, None);
    assert!(app.selection.is_none());
}

#[test]
fn the_selection_is_highlighted_until_dismissed() {
    let (_dir, mut app) = app_with("hello world\n");
    let mut terminal = draw(&mut app, 40, 10);
    let buffer = terminal.backend().buffer();
    input::handle_mouse(
        &mut app,
        mouse(MouseEventKind::Down(MouseButton::Left), 0, 1),
        buffer,
    );
    input::handle_mouse(
        &mut app,
        mouse(MouseEventKind::Drag(MouseButton::Left), 4, 1),
        buffer,
    );
    input::handle_mouse(
        &mut app,
        mouse(MouseEventKind::Up(MouseButton::Left), 4, 1),
        buffer,
    );
    terminal.draw(|frame| ui::draw(frame, &mut app)).unwrap();
    let buffer = terminal.backend().buffer();
    assert!(
        buffer
            .cell((0, 1))
            .unwrap()
            .modifier
            .contains(Modifier::REVERSED)
    );
    assert!(
        !buffer
            .cell((10, 1))
            .unwrap()
            .modifier
            .contains(Modifier::REVERSED)
    );
    input::handle_key(&mut app, KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
    assert!(!app.should_quit);
    assert!(app.selection.is_none());
    input::handle_key(&mut app, KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
    assert!(app.should_quit);
}

#[test]
fn the_mouse_wheel_scrolls() {
    let (_dir, mut app) = app_with(&"line\n".repeat(100));
    let terminal = draw(&mut app, 40, 10);
    let buffer = terminal.backend().buffer();
    input::handle_mouse(&mut app, mouse(MouseEventKind::ScrollDown, 5, 5), buffer);
    assert_eq!(app.scroll, 3);
    input::handle_mouse(&mut app, mouse(MouseEventKind::ScrollUp, 5, 5), buffer);
    assert_eq!(app.scroll, 0);
}
