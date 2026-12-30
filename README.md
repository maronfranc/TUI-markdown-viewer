# tui-markdown-viewer

A simple single-page terminal markdown and Mermaid viewer written in Rust.

Point it at a markdown file or a standalone Mermaid file, relative or absolute,
and it renders the file in the terminal with a scrollable view.

## Usage

```sh
tui-markdown-viewer README.md
tui-markdown-viewer /absolute/path/to/notes.md
tui-markdown-viewer diagram.mermaid
tui-markdown-viewer diagram.mmd
```

The path is validated before the viewer opens: it must exist and be a regular
file that can be read as UTF-8 text.

## Mermaid

Fenced code blocks tagged `mermaid` are rendered as Unicode text diagrams when
they fit the viewport width. Standalone `.mermaid` and `.mmd` files are treated
as one diagram. Unsupported diagram types, invalid syntax, or diagrams too wide
for the terminal fall back to showing the original source block.

## Keys

| Key | What it does |
|---|---|
| `j` / `↓` | Scroll down three lines |
| `k` / `↑` | Scroll up three lines |
| `d` / `PageDown` / `Space` | Scroll down one page |
| `u` / `PageUp` | Scroll up one page |
| `g` / `Home` | Jump to the top |
| `G` / `End` | Jump to the bottom |
| `r` | Reload the file from disk |
| `q` / `Esc` / `Ctrl-C` | Quit (`Esc` first clears a selection) |

## Mouse

Click and drag across the rendered text to select it. Releasing the button
copies the selection to the clipboard with OSC 52, which most modern terminals
support (including over SSH), and confirms it in the status bar. The wheel
scrolls the document. Hold `Shift` while dragging to use your terminal's own
selection instead.

## Theme

Colours live in [`theme.json`](theme.json) at the project root. Every key is
optional and uses hex (`"e5a55a"`) or an RGB triplet (`"229, 165, 90"`); any key
you leave out keeps its default. There is no configuration page in the app.

At runtime the viewer reads the first `theme.json` it finds in this order:

1. the path in the `MDV_THEME` environment variable,
2. the current working directory,
3. the directory of the executable.

If none is found, the copy embedded at build time from the project root is
used. An invalid file falls back to the defaults and shows a warning in the
status bar.

## Development

```sh
cargo run -- README.md
cargo test
cargo clippy --all-targets -- -D warnings
```
