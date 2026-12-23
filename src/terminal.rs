use eframe::egui::{self, Color32, FontFamily, FontId, Pos2, Rect, Vec2};
use std::collections::VecDeque;

#[derive(Clone)]
pub struct TerminalTheme {
    pub bg: Color32,
    pub fg: Color32,
    pub cursor: Color32,
    pub subtle: Color32,
    pub ansi: [Color32; 16],
    pub dark: bool,
}

fn c(hex: u32) -> Color32 {
    Color32::from_rgb(((hex >> 16) & 0xff) as u8, ((hex >> 8) & 0xff) as u8, (hex & 0xff) as u8)
}

pub fn terminal_theme(mode: &str) -> TerminalTheme {
    if mode == "dark" {
        TerminalTheme {
            bg: c(0x0B1220),
            fg: c(0xE2E8F0),
            cursor: c(0x60A5FA),
            subtle: c(0x1E293B),
            ansi: [
                c(0x1E293B), c(0xF87171), c(0x34D399), c(0xFBBF24),
                c(0x60A5FA), c(0xA78BFA), c(0x22D3EE), c(0xE2E8F0),
                c(0x64748B), c(0xFCA5A5), c(0x6EE7B7), c(0xFDE68A),
                c(0x93C5FD), c(0xC4B5FD), c(0x67E8F9), c(0xF8FAFC),
            ],
            dark: true,
        }
    } else {
        TerminalTheme {
            bg: c(0xFFFFFF),
            fg: c(0x1E293B),
            cursor: c(0x2563EB),
            subtle: c(0xF1F5F9),
            ansi: [
                c(0x1E293B), c(0xDC2626), c(0x059669), c(0xB45309),
                c(0x2563EB), c(0x7C3AED), c(0x0891B2), c(0x64748B),
                c(0x475569), c(0xEF4444), c(0x10B981), c(0xD97706),
                c(0x3B82F6), c(0x8B5CF6), c(0x06B6D4), c(0x94A3B8),
            ],
            dark: false,
        }
    }
}

fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let lerp = |x: u8, y: u8| -> u8 { (x as f32 + (y as f32 - x as f32) * t).round() as u8 };
    Color32::from_rgb(lerp(a.r(), b.r()), lerp(a.g(), b.g()), lerp(a.b(), b.b()))
}

fn adapt_rgb(rgb: Color32, dark: bool) -> Color32 {
    let lum = (0.2126 * rgb.r() as f32 + 0.7152 * rgb.g() as f32 + 0.0722 * rgb.b() as f32) / 255.0;
    if dark {
        if lum < 0.22 {
            mix(rgb, Color32::from_rgb(226, 232, 240), 0.55)
        } else {
            rgb
        }
    } else if lum > 0.72 {
        mix(rgb, Color32::from_rgb(30, 41, 59), 0.55)
    } else {
        rgb
    }
}

fn indexed_color(idx: u8, theme: &TerminalTheme) -> Color32 {
    if idx < 16 {
        return theme.ansi[idx as usize];
    }
    let idx = idx - 16;
    if idx >= 216 {
        let v = 8 + (idx - 216) as u8 * 10;
        return adapt_rgb(Color32::from_rgb(v, v, v), theme.dark);
    }
    let r = idx / 36;
    let g = (idx % 36) / 6;
    let b = idx % 6;
    let comp = |v: u8| -> u8 {
        if v == 0 { 0 } else { 55 + v * 40 }
    };
    adapt_rgb(Color32::from_rgb(comp(r), comp(g), comp(b)), theme.dark)
}

fn map_color(col: vt100::Color, theme: &TerminalTheme, default: Color32) -> Color32 {
    match col {
        vt100::Color::Default => default,
        vt100::Color::Idx(i) => indexed_color(i, theme),
        vt100::Color::Rgb(r, g, b) => adapt_rgb(Color32::from_rgb(r, g, b), theme.dark),
    }
}

/// 去除终端输出中的 ANSI 转义序列（CSI / OSC / 字符集切换）与控制字符，用于导出纯文本日志。
pub fn strip_ansi(input: &str) -> String {
    let chars: Vec<char> = input.chars().collect();
    let mut out = String::with_capacity(input.len());
    let mut i = 0usize;
    while i < chars.len() {
        let c = chars[i];
        if c == '\x1b' {
            i += 1;
            if i >= chars.len() {
                break;
            }
            match chars[i] {
                '[' => {
                    i += 1;
                    while i < chars.len() {
                        let ch = chars[i];
                        i += 1;
                        if ('@'..='~').contains(&ch) {
                            break;
                        }
                    }
                }
                ']' => {
                    i += 1;
                    while i < chars.len() {
                        if chars[i] == '\x07' {
                            i += 1;
                            break;
                        }
                        if chars[i] == '\x1b' && i + 1 < chars.len() && chars[i + 1] == '\\' {
                            i += 2;
                            break;
                        }
                        i += 1;
                    }
                }
                '(' | ')' | '*' | '+' => {
                    i += 2;
                }
                _ => {
                    i += 1;
                }
            }
        } else if c == '\r' {
            i += 1;
        } else if c == '\x08' {
            if out.ends_with(' ') {
                out.pop();
            }
            i += 1;
        } else if c == '\n' || c == '\t' || !c.is_control() {
            out.push(c);
            i += 1;
        } else {
            i += 1;
        }
    }
    out
}

pub struct TerminalState {
    pub parser: vt100::Parser,
    pub cols: u16,
    pub rows: u16,
    pub scrollback: usize,
    max_scrollback: usize,
}

impl TerminalState {
    pub fn new(rows: u16, cols: u16) -> Self {
        let rows = rows.max(4);
        let cols = cols.max(20);
        let max_scrollback = 3000;
        Self {
            parser: vt100::Parser::new(rows, cols, max_scrollback),
            cols,
            rows,
            scrollback: 0,
            max_scrollback,
        }
    }

    pub fn process(&mut self, data: &[u8]) {
        self.parser.process(data);
        if self.scrollback != 0 {
            self.scrollback = 0;
            self.parser.set_scrollback(0);
        }
    }

    pub fn resize(&mut self, rows: u16, cols: u16) -> bool {
        let rows = rows.max(4);
        let cols = cols.max(20);
        if rows == self.rows && cols == self.cols {
            return false;
        }
        self.rows = rows;
        self.cols = cols;
        self.parser.set_size(rows, cols);
        self.scrollback = 0;
        self.parser.set_scrollback(0);
        true
    }

    pub fn scroll_lines(&mut self, delta: i32) {
        let current = self.scrollback as i32;
        let target = (current + delta).clamp(0, self.max_scrollback as i32) as usize;
        if target != self.scrollback {
            self.scrollback = target;
            self.parser.set_scrollback(target);
        }
    }

    pub fn scroll_to_bottom(&mut self) {
        if self.scrollback != 0 {
            self.scrollback = 0;
            self.parser.set_scrollback(0);
        }
    }

    pub fn visible_text(&self) -> String {
        let screen = self.parser.screen();
        let mut out = String::new();
        for r in 0..self.rows {
            let mut line = String::new();
            for col in 0..self.cols {
                if let Some(cell) = screen.cell(r, col) {
                    if cell.is_wide_continuation() {
                        continue;
                    }
                    let s = cell.contents();
                    if s.is_empty() {
                        line.push(' ');
                    } else {
                        line.push_str(&s);
                    }
                }
            }
            out.push_str(line.trim_end());
            out.push('\n');
        }
        out.trim_end().to_string()
    }
}

pub struct TerminalRender {
    pub response: egui::Response,
    pub size_changed: Option<(u16, u16)>,
    pub cols: u16,
    pub rows: u16,
    pub content_rect: Rect,
}

fn font_family_for(bold: bool, italic: bool) -> FontFamily {
    match (bold, italic) {
        (false, false) => FontFamily::Monospace,
        (true, false) => FontFamily::Name("mono_bold".into()),
        (false, true) => FontFamily::Name("mono_italic".into()),
        (true, true) => FontFamily::Name("mono_bold_italic".into()),
    }
}

#[derive(Copy, Clone, PartialEq, Eq)]
struct Style {
    fg: Color32,
    bold: bool,
    italic: bool,
    underline: bool,
}

pub fn render_terminal(
    ui: &mut egui::Ui,
    id_salt: impl std::hash::Hash,
    state: &mut TerminalState,
    theme: &TerminalTheme,
    font_size: f32,
    cursor_on: bool,
) -> TerminalRender {
    let id = ui.make_persistent_id(id_salt);
    let desired = ui.available_size();
    let (rect, _) = ui.allocate_exact_size(desired, egui::Sense::hover());
    let response = ui.interact(rect, id, egui::Sense::click());
    let painter = ui.painter().with_clip_rect(rect);
    painter.rect_filled(rect, 10.0, theme.bg);

    let mono = FontId::new(font_size, FontFamily::Monospace);
    let cell_w = ui
        .fonts(|f| f.glyph_width(&mono, 'M'))
        .max(5.0);
    let row_h = (font_size * 1.48).round().max(14.0);
    let pad_x = 14.0;
    let pad_y = 12.0;
    let cols = (((rect.width() - pad_x * 2.0) / cell_w).floor() as i32).clamp(20, 400) as u16;
    let rows = (((rect.height() - pad_y * 2.0) / row_h).floor() as i32).clamp(4, 200) as u16;
    let changed = state.resize(rows, cols);
    let size_changed = if changed { Some((cols, rows)) } else { None };

    // 鼠标滚轮回看历史
    if response.hovered() {
        let delta_y = ui.input(|i| i.raw_scroll_delta.y);
        if delta_y.abs() > 0.5 {
            let lines = (delta_y / row_h).round() as i32;
            if lines != 0 {
                state.scroll_lines(lines);
            }
        }
    }

    let screen = state.parser.screen();
    let (cur_row, cur_col) = screen.cursor_position();
    let show_cursor = cursor_on
        && !screen.hide_cursor()
        && state.scrollback == 0
        && cur_row < state.rows
        && cur_col < state.cols;
    let origin = Pos2::new(rect.left() + pad_x, rect.top() + pad_y);
    let content_rect = Rect::from_min_size(origin, Vec2::new(cols as f32 * cell_w, rows as f32 * row_h));

    for row in 0..state.rows {
        let mut run = String::new();
        let mut run_style: Option<Style> = None;
        let mut run_start: u16 = 0;
        let base_y = origin.y + row as f32 * row_h;
        let center_y = base_y + row_h * 0.5 - 0.5;

        let flush = |painter: &egui::Painter, text: &str, style: Style, start_col: u16| {
            if text.is_empty() {
                return;
            }
            let family = font_family_for(style.bold, style.italic);
            let font_id = FontId::new(font_size, family);
            let x = origin.x + start_col as f32 * cell_w;
            painter.text(Pos2::new(x, center_y), egui::Align2::LEFT_CENTER, text, font_id, style.fg);
            if style.underline {
                let w = text.chars().count() as f32 * cell_w;
                let y = base_y + row_h - 3.5;
                painter.line_segment(
                    [Pos2::new(x, y), Pos2::new(x + w, y)],
                    egui::Stroke::new(1.0_f32, style.fg),
                );
            }
        };

        for col in 0..state.cols {
            let Some(cell) = screen.cell(row, col) else { break };
            if cell.is_wide_continuation() {
                continue;
            }
            let is_cursor = show_cursor && row == cur_row && col == cur_col;
            let raw_fg = cell.fgcolor();
            let raw_bg = cell.bgcolor();
            let bold = cell.bold();
            let italic = cell.italic();
            let underline = cell.underline();
            let inverse = cell.inverse();

            let mut fg = match raw_fg {
                vt100::Color::Default => theme.fg,
                vt100::Color::Idx(i) if bold && i < 8 => theme.ansi[(i + 8) as usize],
                other => map_color(other, theme, theme.fg),
            };
            let mut bg = map_color(raw_bg, theme, theme.bg);
            if inverse {
                std::mem::swap(&mut fg, &mut bg);
            }
            if is_cursor {
                fg = Color32::WHITE;
                bg = theme.cursor;
            }

            let wide = cell.is_wide();
            let span_units = if wide { 2.0 } else { 1.0 };

            if bg != theme.bg {
                let x0 = origin.x + col as f32 * cell_w;
                let bg_rect = Rect::from_min_size(
                    Pos2::new(x0, base_y),
                    Vec2::new(cell_w * span_units, row_h),
                );
                if is_cursor {
                    painter.rect_filled(bg_rect.expand2(Vec2::new(0.0, 1.0)), 3.0, bg);
                } else {
                    painter.rect_filled(bg_rect, 0.0, bg);
                }
            }

            let style = Style { fg, bold, italic, underline };
            let text = cell.contents();
            if wide {
                if let Some(rs) = run_style.take() {
                    flush(&painter, &run, rs, run_start);
                    run.clear();
                }
                if !text.is_empty() {
                    if bg != theme.bg && !is_cursor {
                        let x0 = origin.x + col as f32 * cell_w;
                        let bg_rect = Rect::from_min_size(Pos2::new(x0, base_y), Vec2::new(cell_w * 2.0, row_h));
                        painter.rect_filled(bg_rect, 0.0, bg);
                    }
                    let family = font_family_for(bold, italic);
                    let font_id = FontId::new(font_size, family);
                    painter.text(
                        Pos2::new(origin.x + col as f32 * cell_w, center_y),
                        egui::Align2::LEFT_CENTER,
                        &text,
                        font_id,
                        fg,
                    );
                    if underline {
                        let y = base_y + row_h - 3.5;
                        painter.line_segment(
                            [Pos2::new(origin.x + col as f32 * cell_w, y), Pos2::new(origin.x + (col as f32 + 2.0) * cell_w, y)],
                            egui::Stroke::new(1.0_f32, fg),
                        );
                    }
                }
            } else {
                match run_style {
                    Some(rs) if rs == style => {
                        if text.is_empty() {
                            run.push(' ');
                        } else {
                            run.push_str(&text);
                        }
                    }
                    Some(rs) => {
                        flush(&painter, &run, rs, run_start);
                        run.clear();
                        run_style = Some(style);
                        run_start = col;
                        run.push_str(if text.is_empty() { " " } else { &text });
                    }
                    None => {
                        run_style = Some(style);
                        run_start = col;
                        run.push_str(if text.is_empty() { " " } else { &text });
                    }
                }
            }
        }
        if let Some(rs) = run_style {
            flush(&painter, &run, rs, run_start);
        }
    }

    TerminalRender {
        response,
        size_changed,
        cols,
        rows,
        content_rect,
    }
}

pub fn terminal_input_from_events(ctx: &egui::Context) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    let events = ctx.input(|i| i.events.clone());
    for ev in events {
        match ev {
            egui::Event::Text(t) => {
                out.extend_from_slice(t.as_bytes());
            }
            egui::Event::Paste(t) => {
                let normalized = t.replace("\r\n", "\r").replace('\n', "\r");
                out.extend_from_slice(normalized.as_bytes());
            }
            egui::Event::Key { key, pressed: true, modifiers, .. } => {
                use egui::Key::*;
                if modifiers.ctrl && !modifiers.alt {
                    match key {
                        C | V | X if modifiers.shift => {
                            // 交给应用层处理复制 / 粘贴
                        }
                        A => out.push(0x01),
                        B => out.push(0x02),
                        C => out.push(0x03),
                        D => out.push(0x04),
                        E => out.push(0x05),
                        F => out.push(0x06),
                        G => out.push(0x07),
                        H => out.push(0x08),
                        I => out.push(0x09),
                        J => out.push(0x0a),
                        K => {
                            // Ctrl+K 保留给应用的命令面板
                        }
                        L => out.push(0x0c),
                        M => out.push(0x0d),
                        N => out.push(0x0e),
                        O => out.push(0x0f),
                        P => out.push(0x10),
                        Q => out.push(0x11),
                        R => out.push(0x12),
                        S => out.push(0x13),
                        T => out.push(0x14),
                        U => out.push(0x15),
                        V => out.push(0x16),
                        W => out.push(0x17),
                        X => out.push(0x18),
                        Y => out.push(0x19),
                        Z => out.push(0x1a),
                        _ => {}
                    }
                    continue;
                }
                if modifiers.alt {
                    if key == Backspace {
                        out.extend_from_slice(b"\x1b\x7f");
                        continue;
                    }
                }
                match key {
                    Enter => out.push(b'\r'),
                    Backspace => out.push(0x7f),
                    Tab => {
                        if modifiers.shift {
                            out.extend_from_slice(b"\x1b[Z");
                        } else {
                            out.push(b'\t');
                        }
                    }
                    Escape => out.push(0x1b),
                    ArrowUp => out.extend_from_slice(b"\x1b[A"),
                    ArrowDown => out.extend_from_slice(b"\x1b[B"),
                    ArrowRight => out.extend_from_slice(b"\x1b[C"),
                    ArrowLeft => out.extend_from_slice(b"\x1b[D"),
                    Home => out.extend_from_slice(b"\x1b[H"),
                    End => out.extend_from_slice(b"\x1b[F"),
                    PageUp => out.extend_from_slice(b"\x1b[5~"),
                    PageDown => out.extend_from_slice(b"\x1b[6~"),
                    Insert => out.extend_from_slice(b"\x1b[2~"),
                    Delete => out.extend_from_slice(b"\x1b[3~"),
                    F1 => out.extend_from_slice(b"\x1bOP"),
                    F2 => out.extend_from_slice(b"\x1bOQ"),
                    F3 => out.extend_from_slice(b"\x1bOR"),
                    F4 => out.extend_from_slice(b"\x1bOS"),
                    F5 => out.extend_from_slice(b"\x1b[15~"),
                    F6 => out.extend_from_slice(b"\x1b[17~"),
                    F7 => out.extend_from_slice(b"\x1b[18~"),
                    F8 => out.extend_from_slice(b"\x1b[19~"),
                    F9 => out.extend_from_slice(b"\x1b[20~"),
                    F10 => out.extend_from_slice(b"\x1b[21~"),
                    F11 => out.extend_from_slice(b"\x1b[23~"),
                    F12 => out.extend_from_slice(b"\x1b[24~"),
                    _ => {}
                }
            }
            _ => {}
        }
    }
    out
}

/// 终端输出环形缓冲，仅用于调试
#[allow(dead_code)]
pub struct ByteRing {
    pub data: VecDeque<u8>,
    pub cap: usize,
}

#[allow(dead_code)]
impl ByteRing {
    pub fn new(cap: usize) -> Self {
        Self { data: VecDeque::with_capacity(cap), cap }
    }
    pub fn push(&mut self, bytes: &[u8]) {
        for b in bytes {
            if self.data.len() >= self.cap {
                self.data.pop_front();
            }
            self.data.push_back(*b);
        }
    }
}