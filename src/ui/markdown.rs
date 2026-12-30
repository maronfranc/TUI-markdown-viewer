use std::borrow::Cow;
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

use crate::ui::{DIVIDER, WRAP_MARK};
use pulldown_cmark::{Event as MarkdownEvent, Options as ParseOptions, Parser, Tag, TagEnd};
use ratatui::{
    layout::Alignment,
    style::{Color, Style},
    text::{Line, Span, Text},
};
use tui_markdown::{AlertKind, BuiltinCodeTheme, Options, StyleSheet, from_str_with_options};
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

const CODE_FENCE_MARK: &str = "\u{0}\u{0}";
const BLANK_BEFORE_MARK: &str = "\u{0}b";
const BLANK_AFTER_MARK: &str = "\u{0}a";
const BLANK_BOTH_MARK: &str = "\u{0}b\u{0}a";
const HARD_BREAK: &str = "  ";
const RULE: &str = "---";

#[derive(Debug, Clone)]
pub struct Sheet {
    primary: Color,
    heading_marks: Arc<Vec<u8>>,
    heading_cursor: Arc<AtomicUsize>,
    light: bool,
}

impl Sheet {
    fn base(primary: Color, heading_marks: Vec<u8>, light: bool) -> Self {
        Self {
            primary,
            heading_marks: Arc::new(heading_marks),
            heading_cursor: Arc::new(AtomicUsize::new(0)),
            light,
        }
    }
}

impl StyleSheet for Sheet {
    fn heading(&self, level: u8) -> Style {
        let weight = match level {
            1 => Style::new().bold().underlined(),
            2 => Style::new().bold(),
            _ => Style::new().italic(),
        };
        weight.fg(self.primary)
    }

    fn heading_marker(&self, _level: u8) -> &str {
        let index = self.heading_cursor.fetch_add(1, Ordering::Relaxed);
        match self.heading_marks.get(index).copied().unwrap_or(0) {
            1 => BLANK_BEFORE_MARK,
            2 => BLANK_AFTER_MARK,
            3 => BLANK_BOTH_MARK,
            _ => "",
        }
    }

    fn code_block_fence(&self) -> &str {
        CODE_FENCE_MARK
    }

    fn code(&self) -> Style {
        Style::new()
            .fg(self.primary)
            .bg(code_background(self.light))
    }

    fn link(&self) -> Style {
        Style::new().fg(self.primary).underlined()
    }

    fn blockquote(&self) -> Style {
        Style::new().dim().italic()
    }

    fn table_header(&self) -> Style {
        Style::new().bold().fg(self.primary)
    }

    fn table_border(&self) -> Style {
        Style::new().dim()
    }

    fn alert(&self, _kind: AlertKind) -> Style {
        Style::new().fg(self.primary)
    }

    fn definition_term(&self) -> Style {
        Style::new().bold()
    }

    fn html(&self) -> Style {
        Style::new().dim()
    }
}

pub fn render_text(
    body: &str,
    width: u16,
    light: bool,
    mark: Style,
    primary: Color,
) -> Text<'static> {
    let (marked, heading_marks) = blank_marks(body);
    let options = Options::new(Sheet::base(primary, heading_marks, light))
        .table_width(width)
        .code_theme(code_theme(light));
    let body = hard_breaks(&marked);
    without_blank_marks(pane_rows(
        from_str_with_options(&body, &options),
        width,
        mark,
        primary,
        light,
    ))
}

fn blank_marks(body: &str) -> (Cow<'_, str>, Vec<u8>) {
    let mut insertions: Vec<(usize, &'static str)> = Vec::new();
    let mut heading_marks = Vec::new();
    let mut heading_before = false;
    let mut list_depth = 0usize;
    let mut pending_list = false;

    for (event, range) in Parser::new_ext(body, parse_options()).into_offset_iter() {
        match event {
            MarkdownEvent::Start(Tag::Heading { .. }) => {
                heading_before = !blank_preceding(body, range.start);
            }
            MarkdownEvent::End(TagEnd::Heading(_)) => {
                heading_marks.push(
                    u8::from(heading_before) | u8::from(!blank_following(body, range.end)) << 1,
                );
            }
            MarkdownEvent::Start(Tag::List(_)) => {
                if list_depth == 0 {
                    pending_list = true;
                }
                list_depth += 1;
            }
            MarkdownEvent::End(TagEnd::List(_)) => {
                list_depth = list_depth.saturating_sub(1);
            }
            MarkdownEvent::Start(Tag::Item) if pending_list => {
                pending_list = false;
                if !blank_preceding(body, range.start)
                    && let Some(at) = item_line_end(body, range.start)
                {
                    insertions.push((at, BLANK_BEFORE_MARK));
                }
            }
            _ => {}
        }
    }

    (insert_marks(body, insertions), heading_marks)
}

fn item_line_end(body: &str, start: usize) -> Option<usize> {
    let bytes = body.as_bytes();
    let line_end = body[start..].find('\n').map_or(body.len(), |at| start + at);
    let mut at = start;
    while at < line_end && matches!(bytes[at], b' ' | b'\t') {
        at += 1;
    }
    let marker_end = if matches!(bytes.get(at), Some(b'-' | b'*' | b'+')) {
        at + 1
    } else {
        let digits = at;
        while at < line_end && bytes[at].is_ascii_digit() {
            at += 1;
        }
        if at == digits || !matches!(bytes.get(at), Some(b'.' | b')')) {
            return None;
        }
        at + 1
    };
    let mut content = marker_end;
    while content < line_end && matches!(bytes[content], b' ' | b'\t') {
        content += 1;
    }
    if content == marker_end || content >= line_end {
        return None;
    }
    let mut end = line_end;
    while end > content && matches!(bytes[end - 1], b' ' | b'\t' | b'\r') {
        end -= 1;
    }
    if end > content && bytes[end - 1] == b'\\' && bytes.get(end - 2) != Some(&b'\\') {
        end -= 1;
    }
    Some(end)
}

fn insert_marks<'a>(body: &'a str, mut insertions: Vec<(usize, &'static str)>) -> Cow<'a, str> {
    if insertions.is_empty() {
        return Cow::Borrowed(body);
    }
    insertions.sort_by_key(|(at, _)| std::cmp::Reverse(*at));
    let mut marked = body.to_owned();
    for (at, mark) in insertions {
        let at = at.min(marked.len());
        marked.insert_str(at, mark);
    }
    Cow::Owned(marked)
}

fn blank_preceding(body: &str, offset: usize) -> bool {
    let head = body.get(..offset).unwrap_or("");
    let line_start = head.rfind('\n').map_or(0, |index| index + 1);
    let before = &body[..line_start];
    let before = before.strip_suffix('\n').unwrap_or(before);
    let before = before.strip_suffix('\r').unwrap_or(before);
    let previous = before.rsplit_once('\n').map_or(before, |(_, line)| line);
    is_blank_line(previous)
}

fn blank_following(body: &str, offset: usize) -> bool {
    let rest = body.get(offset..).unwrap_or("");
    if rest.is_empty() {
        return true;
    }
    let following = rest.split_once('\n').map_or(rest, |(line, _)| line);
    is_blank_line(following)
}

fn is_blank_line(line: &str) -> bool {
    line.chars().all(|c| c.is_whitespace() || c == '>')
}

fn without_blank_marks(text: Text<'_>) -> Text<'static> {
    let mut lines: Vec<Line<'static>> = Vec::with_capacity(text.lines.len());
    let mut drop_next_blank = false;
    for line in text.lines {
        let (line, before, after) = stripped(line);
        if is_blank_row(&line) {
            if drop_next_blank {
                drop_next_blank = false;
            } else {
                lines.push(line);
            }
            continue;
        }
        drop_next_blank = false;
        if before && lines.last().is_some_and(is_blank_row) {
            lines.pop();
        }
        if after {
            drop_next_blank = true;
        }
        lines.push(line);
    }
    Text {
        style: text.style,
        alignment: text.alignment,
        lines,
    }
}

fn stripped(line: Line<'_>) -> (Line<'static>, bool, bool) {
    let mut before = false;
    let mut after = false;
    let mut spans = Vec::with_capacity(line.spans.len());
    for span in line.spans {
        let mut content = span.content.into_owned();
        let mut marked = false;
        if content.contains(BLANK_BEFORE_MARK) {
            before = true;
            marked = true;
            content = content.replace(BLANK_BEFORE_MARK, "");
        }
        if content.contains(BLANK_AFTER_MARK) {
            after = true;
            marked = true;
            content = content.replace(BLANK_AFTER_MARK, "");
        }
        if marked && content.ends_with(' ') {
            content.pop();
        }
        spans.push(Span::styled(content, span.style));
    }
    (
        Line {
            style: line.style,
            alignment: line.alignment,
            spans,
        },
        before,
        after,
    )
}

fn is_blank_row(line: &Line<'_>) -> bool {
    line.spans
        .iter()
        .all(|span| span.content.chars().all(|c| c.is_whitespace() || c == '>'))
}

fn hard_breaks(body: &str) -> Cow<'_, str> {
    let mut wrapped: Option<String> = None;
    let mut copied = 0;
    for (event, range) in Parser::new_ext(body, parse_options()).into_offset_iter() {
        if !matches!(event, MarkdownEvent::SoftBreak) {
            continue;
        }
        let wrapped = wrapped.get_or_insert_with(|| String::with_capacity(body.len()));
        wrapped.push_str(&body[copied..range.start]);
        wrapped.push_str(HARD_BREAK);
        wrapped.push_str(&body[range.clone()]);
        copied = range.end;
    }
    match wrapped {
        Some(mut wrapped) => {
            wrapped.push_str(&body[copied..]);
            Cow::Owned(wrapped)
        }
        None => Cow::Borrowed(body),
    }
}

fn parse_options() -> ParseOptions {
    ParseOptions::ENABLE_STRIKETHROUGH
        | ParseOptions::ENABLE_TASKLISTS
        | ParseOptions::ENABLE_HEADING_ATTRIBUTES
        | ParseOptions::ENABLE_YAML_STYLE_METADATA_BLOCKS
        | ParseOptions::ENABLE_SUPERSCRIPT
        | ParseOptions::ENABLE_SUBSCRIPT
        | ParseOptions::ENABLE_MATH
        | ParseOptions::ENABLE_FOOTNOTES
        | ParseOptions::ENABLE_DEFINITION_LIST
        | ParseOptions::ENABLE_GFM
        | ParseOptions::ENABLE_TABLES
}

fn pane_rows(
    text: Text<'_>,
    width: u16,
    mark: Style,
    primary: Color,
    light: bool,
) -> Text<'static> {
    let background = code_background(light);
    let diagram = Style::default().fg(primary);
    let mut in_code = false;
    let mut mermaid: Option<Vec<Line<'static>>> = None;
    let mut lines = Vec::with_capacity(text.lines.len());
    for line in text.lines {
        let content = line_text(&line);
        if content.contains(CODE_FENCE_MARK) {
            if in_code {
                if let Some(source) = mermaid.take() {
                    push_mermaid(&mut lines, source, width, diagram, background);
                }
                in_code = false;
            } else {
                in_code = true;
                if fence_language(&content).is_some_and(|lang| lang.eq_ignore_ascii_case("mermaid"))
                {
                    mermaid = Some(Vec::new());
                }
            }
            if is_fence(&content) {
                continue;
            }
        }
        if let Some(source) = &mut mermaid {
            source.push(own(line));
        } else if in_code || !is_rule(&line, &content) {
            lines.push(pane_row(line, width, in_code, background));
        } else {
            lines.push(rule_row(line, width, mark));
        }
    }
    if let Some(source) = mermaid {
        push_mermaid(&mut lines, source, width, diagram, background);
    }
    Text {
        style: text.style,
        alignment: text.alignment,
        lines,
    }
}

fn pane_row(line: Line<'_>, width: u16, in_code: bool, background: Color) -> Line<'static> {
    let mut owned = own(line);
    if in_code {
        let fill = Style::default().bg(background);
        owned.style = owned.style.patch(fill);
        for span in &mut owned.spans {
            span.style = span.style.patch(fill);
        }
        let pad = usize::from(width).saturating_sub(owned.width());
        if pad > 0 {
            owned.spans.push(Span::styled(" ".repeat(pad), fill));
        }
    }
    owned
}

fn push_mermaid(
    lines: &mut Vec<Line<'static>>,
    source: Vec<Line<'static>>,
    width: u16,
    diagram: Style,
    background: Color,
) {
    let source_text = source.iter().map(line_text).collect::<Vec<_>>().join("\n");
    match vt_mermaid::render(strip_frontmatter(&source_text), width) {
        Ok(canvas) => lines.extend(
            canvas
                .lines(vt_mermaid::GlyphSet::Unicode)
                .map(|line| Line::from(Span::styled(line.trim_end().to_owned(), diagram))),
        ),
        Err(_) => lines.extend(
            source
                .into_iter()
                .map(|line| pane_row(line, width, true, background)),
        ),
    }
}

/// Mermaid files may start with YAML frontmatter for configuration and
/// theming. The text renderer has no use for it, so skip it when present.
fn strip_frontmatter(source: &str) -> &str {
    let mut lines = source.split_inclusive('\n');
    let Some(first) = lines.next() else {
        return source;
    };
    if first.trim() != "---" {
        return source;
    }
    let mut end = first.len();
    for line in lines {
        end += line.len();
        if line.trim() == "---" {
            return source[end..].trim_start_matches(['\r', '\n']);
        }
    }
    source
}

fn fence_language(content: &str) -> Option<&str> {
    content
        .trim()
        .strip_prefix(CODE_FENCE_MARK)?
        .split_whitespace()
        .next()
}

fn is_fence(content: &str) -> bool {
    content.trim().starts_with(CODE_FENCE_MARK)
}

fn is_rule(line: &Line<'_>, content: &str) -> bool {
    content == RULE
        && line.style == Style::default()
        && line.spans.iter().all(|span| span.style == Style::default())
}

fn rule_row(line: Line<'_>, width: u16, mark: Style) -> Line<'static> {
    Line {
        style: line.style,
        alignment: line.alignment,
        spans: vec![Span::styled(
            DIVIDER.to_string().repeat(usize::from(width)),
            mark,
        )],
    }
}

fn line_text(line: &Line<'_>) -> String {
    line.spans
        .iter()
        .map(|span| span.content.as_ref())
        .collect()
}

pub fn view_text(
    body: &str,
    width: u16,
    light: bool,
    mark: Style,
    primary: Color,
) -> Text<'static> {
    wrap(
        render_text(body, width, light, mark, primary),
        usize::from(width),
        mark,
    )
}

pub fn wrap(text: Text<'_>, width: usize, mark: Style) -> Text<'static> {
    if width == 0 {
        return Text::default();
    }
    let mut lines = Vec::with_capacity(text.lines.len());
    for line in text.lines {
        lines.extend(wrap_line(line, width, mark));
    }
    Text {
        style: text.style,
        alignment: text.alignment,
        lines,
    }
}

fn wrap_line(line: Line<'_>, width: usize, mark: Style) -> Vec<Line<'static>> {
    if line.width() <= width {
        return vec![own(line)];
    }
    let flat = Flat::new(&line, hanging(&line, width));
    let room = width
        .saturating_sub(flat.lead)
        .saturating_sub(WRAP_MARK.chars().count())
        .max(1);
    let mut rows = Vec::new();
    let mut start = flat.indent;
    let mut opens = true;
    while start < flat.atoms.len() {
        let cut = flat.cut(start, room);
        rows.push(flat.row(line.style, line.alignment, opens, start, cut));
        opens = false;
        start = cut;
        while flat.atoms.get(start).is_some_and(Atom::is_blank) {
            start += 1;
        }
    }
    let last = rows.len().saturating_sub(1);
    for (index, row) in rows.iter_mut().enumerate() {
        if index != last {
            seal(row, width, mark);
        }
    }
    if let Some(background) = line.style.bg {
        let fill = Style::default().bg(background);
        for row in &mut rows {
            for span in &mut row.spans {
                span.style = span.style.patch(fill);
            }
            let pad = width.saturating_sub(row.width());
            if pad > 0 {
                row.spans.push(Span::styled(" ".repeat(pad), fill));
            }
        }
    }
    rows
}

fn seal(row: &mut Line<'static>, width: usize, mark: Style) {
    let pad = width.saturating_sub(row.width() + 1);
    row.spans.push(Span::raw(" ".repeat(pad)));
    row.spans.push(Span::styled(WRAP_MARK, mark));
}

fn hanging(line: &Line<'_>, width: usize) -> usize {
    let text = line_text(line);
    let spaces = text.chars().take_while(|c| c.is_whitespace()).count();
    let rest = &text[spaces..];
    let bullet = matches!(rest.chars().next(), Some('-' | '*' | '+'));
    let digits = rest.chars().take_while(|c| c.is_ascii_digit()).count();
    let tail = &rest[digits..];
    let marker = if bullet && rest[1..].starts_with(' ') {
        2
    } else if digits > 0
        && matches!(tail.chars().next(), Some('.' | ')'))
        && tail[1..].starts_with(' ')
    {
        digits + 2
    } else {
        0
    };
    let indent = (spaces + marker).min(text.len());
    UnicodeWidthStr::width(&text[..indent]).min(width.saturating_sub(1))
}

fn own(line: Line<'_>) -> Line<'static> {
    Line {
        style: line.style,
        alignment: line.alignment,
        spans: line
            .spans
            .into_iter()
            .map(|span| Span::styled(span.content.into_owned(), span.style))
            .collect(),
    }
}

struct Piece {
    text: String,
    style: Style,
}

struct Atom {
    piece: usize,
    from: usize,
    to: usize,
    at: usize,
    width: usize,
    blank: bool,
}

impl Atom {
    fn is_blank(&self) -> bool {
        self.blank
    }
}

struct Flat {
    pieces: Vec<Piece>,
    atoms: Vec<Atom>,
    indent: usize,
    lead: usize,
}

impl Flat {
    fn new(line: &Line<'_>, hanging: usize) -> Self {
        let mut pieces = Vec::new();
        let mut atoms = Vec::new();
        let mut base = 0usize;
        for span in &line.spans {
            let piece = pieces.len();
            pieces.push(Piece {
                text: span.content.to_string(),
                style: span.style,
            });
            for (from, grapheme) in pieces[piece].text.grapheme_indices(true) {
                atoms.push(Atom {
                    piece,
                    from,
                    to: from + grapheme.len(),
                    at: base + from + grapheme.len(),
                    width: UnicodeWidthStr::width(grapheme),
                    blank: grapheme.chars().all(char::is_whitespace),
                });
            }
            base += pieces[piece].text.len();
        }
        let indent = atoms.iter().take_while(|atom| atom.at <= hanging).count();
        let lead = atoms[..indent].iter().map(|atom| atom.width).sum();
        Self {
            pieces,
            atoms,
            indent,
            lead,
        }
    }

    fn cut(&self, start: usize, room: usize) -> usize {
        let mut used = 0usize;
        let mut limit = start;
        let mut space = None;
        while let Some(atom) = self.atoms.get(limit) {
            if used + atom.width > room {
                break;
            }
            used += atom.width;
            if atom.blank {
                space = Some(limit + 1);
            }
            limit += 1;
        }
        if limit == start {
            return start + 1;
        }
        if limit == self.atoms.len() {
            return limit;
        }
        space.filter(|cut| *cut > start).unwrap_or(limit)
    }

    fn row(
        &self,
        style: Style,
        alignment: Option<Alignment>,
        opens: bool,
        start: usize,
        cut: usize,
    ) -> Line<'static> {
        let mut spans: Vec<Span<'static>> = Vec::new();
        let mut group = String::new();
        let mut painted = Style::default();
        let marker = if opens {
            &self.atoms[..self.indent]
        } else {
            &[]
        };
        if !opens {
            group.push_str(&" ".repeat(self.lead));
        }
        for atom in marker.iter().chain(&self.atoms[start..cut]) {
            let piece = &self.pieces[atom.piece];
            if piece.style != painted && !group.is_empty() {
                spans.push(Span::styled(std::mem::take(&mut group), painted));
            }
            painted = piece.style;
            group.push_str(&piece.text[atom.from..atom.to]);
        }
        if !group.is_empty() {
            spans.push(Span::styled(group, painted));
        }
        Line {
            style,
            alignment,
            spans,
        }
    }
}

pub fn code_theme(light: bool) -> BuiltinCodeTheme {
    if light {
        BuiltinCodeTheme::Base16OceanLight
    } else {
        BuiltinCodeTheme::Base16OceanDark
    }
}

fn code_background(light: bool) -> Color {
    if light {
        Color::Rgb(230, 230, 240)
    } else {
        Color::Rgb(30, 30, 40)
    }
}
