use super::{
    editor::{Editor, Field},
    icon::Icon,
    paint::*,
    state::Action,
    theme::*,
    view::{TextTrack, View},
};
use std::ops::Range;
use unicode_segmentation::UnicodeSegmentation;
use zeroize::Zeroizing;

pub const ROW_H: f32 = 23.;
const PAD_X: f32 = 14.;
const PAD_Y: f32 = 10.;
const ICON_PAD: f32 = 43.;
const EYE_PAD: f32 = 42.;
const SEARCH_CAP: f32 = 63.;
const FOCUS_GLOW: f32 = 3.;
const GLOW_ALPHA: u8 = 25;
const MASK: &str = "•";
const CARET_WIDTH: f32 = 1.5;
const CARET_HEIGHT: f32 = 18.;
const END_GAP: f32 = 3.;
const TAB_WIDTH: f32 = 4.;
const HINT_HEIGHT: f32 = 22.;
const HINT_W: f32 = 48.;
const MASK_FACE: Font = Font::Body(17);
const SELECTED: Color = Color::rgb(0xd7e2ff);

struct Metrics<'a> {
    canvas: &'a Canvas,
    face: Font,
    masked: bool,
    mono: f32,
    dot: f32,
}

impl<'a> Metrics<'a> {
    fn new(canvas: &'a Canvas, face: Font, masked: bool) -> Self {
        let mono = canvas.measure("0", face);
        let dot = canvas.measure(MASK, MASK_FACE);
        Self { canvas, face, masked, mono, dot }
    }

    fn width(&self, g: &str) -> f32 {
        if self.masked {
            return self.dot;
        }
        if g == "\t" {
            return self.mono * TAB_WIDTH;
        }
        if g.is_ascii() && matches!(self.face, Font::Mono(_)) {
            return self.mono;
        }
        self.canvas.measure(g, self.face)
    }

    fn rows(&self, text: &str, width: f32) -> Vec<Range<usize>> {
        let mut rows = Vec::new();
        let mut start = 0;
        let mut x = 0.;
        for (at, ch) in text.grapheme_indices(true) {
            if matches!(ch, "\n" | "\r" | "\r\n") {
                rows.push(start..at);
                start = at + ch.len();
                x = 0.;
                continue;
            }
            let w = self.width(ch);
            if x + w > width && at != start {
                rows.push(start..at);
                start = at;
                x = 0.;
            }
            x += w;
        }
        rows.push(start..text.len());
        rows
    }

    fn single(&self, editor: &Editor, width: f32) -> Range<usize> {
        let mut start = 0;
        let mut x = 0.;
        for (at, g) in editor.text()[..editor.cursor()].grapheme_indices(true).rev() {
            x += self.width(g);
            if x > width - END_GAP {
                start = at + g.len();
                break;
            }
        }
        start..editor.text().len()
    }

    fn positions(&self, text: &str, range: Range<usize>, r: Rect) -> Vec<(f32, usize)> {
        let mut x = r.x;
        let mut positions = vec![(x, range.start)];
        for (i, ch) in text[range.clone()].grapheme_indices(true) {
            x += self.width(ch);
            positions.push((x, range.start + i + ch.len()));
            if x > r.right() {
                break;
            }
        }
        positions
    }
}

pub(super) fn lines(c: &Canvas, text: &str, face: Font, width: f32) -> Vec<Range<usize>> {
    Metrics::new(c, face, false).rows(text, width)
}

fn row_text(c: &Canvas, r: Rect, text: &str, face: Font, masked: bool) {
    if masked {
        let dots = MASK.repeat(text.graphemes(true).count());
        c.text(&dots, r, face, INK, Align::Raw);
    } else if text.contains('\t') {
        let expanded = Zeroizing::new(text.replace('\t', "    "));
        c.text(&expanded, r, face, INK, Align::Raw);
    } else {
        c.text(text, r, face, INK, Align::Raw);
    }
}

impl View<'_> {
    pub fn input(&self, field: Field, area: Rect, placeholder: &str, prefix: Option<Icon>) {
        let app = self.app;
        let c = self.c;
        let focused = app.field() == Some(field) && app.active;
        let search = field == Field::Search;
        let editor = app.editor(field);
        let empty = editor.text().is_empty();
        let visible = app.shown == Some(field);
        let masked = field.sensitive() && !visible;
        let action = Action::Focus(field);
        if focused {
            c.round(area.inset(-FOCUS_GLOW, -FOCUS_GLOW), CORNER + FOCUS_GLOW, BLUE.alpha(GLOW_ALPHA));
        }
        c.round(area, CORNER, if search && !focused { FOG } else { WHITE });
        let border = if focused {
            BLUE
        } else if self.hovered(action) {
            SUBTLE
        } else {
            OUTLINE
        };
        c.border(area, CORNER, border, if focused { FOCUS } else { HAIR });
        self.hit(action, area, "");
        let left = if let Some(icon) = prefix {
            icon.draw(c, area.x + GUTTER, area.cy(), SYMBOL, if focused { BLUE } else { MUTED });
            ICON_PAD
        } else {
            PAD_X
        };
        let right = if search && empty {
            let cap = rect(area.right() - HINT_W - GAP, area.cy() - HINT_HEIGHT * HALF, HINT_W, HINT_HEIGHT);
            self.keycap(cap, "Ctrl K");
            SEARCH_CAP
        } else if search || field.sensitive() {
            let top = if field.multiline() { area.y + TINY } else { area.cy() - ICON_BUTTON * HALF };
            let box_area = rect(area.right() - ICON_BUTTON - TINY, top, ICON_BUTTON, ICON_BUTTON);
            if search {
                self.icon_button(Action::ClearSearch, box_area, Icon::Cross, MUTED, "清空搜索");
            } else {
                let icon = if visible { Icon::EyeOff } else { Icon::Eye };
                let hint = if visible { "隐藏" } else { "显示 12 秒" };
                self.icon_button(
                    Action::Show(field),
                    box_area,
                    icon,
                    if visible { BLUE } else { MUTED },
                    hint,
                );
            }
            EYE_PAD
        } else {
            PAD_X
        };
        let body = rect(area.x + left, area.y, area.w - left - right, area.h);
        let body = if field.multiline() { body.inset(0., PAD_Y) } else { body };
        if empty {
            let ph = if field.multiline() { rect(body.x, body.y, body.w, ROW_H) } else { body };
            c.text(placeholder, ph, REGULAR, SUBTLE, Align::Left);
        }
        self.input_text(field, body, focused, masked);
    }

    fn input_text(&self, field: Field, area: Rect, focused: bool, masked: bool) {
        let c = self.c;
        let editor = self.app.editor(field);
        let face = if masked {
            MASK_FACE
        } else if field == Field::Value {
            CODE
        } else {
            BODY
        };
        let metrics = Metrics::new(c, face, masked);
        let text = editor.text();
        let cursor = editor.cursor();
        let multiline = field.multiline();
        let rows = if multiline {
            metrics.rows(text, area.w - END_GAP)
        } else {
            std::iter::once(metrics.single(editor, area.w)).collect()
        };
        let active = rows.iter().rposition(|row| row.start <= cursor).unwrap_or(0);
        let capacity = if multiline { (area.h / ROW_H).floor().max(1.) as usize } else { 1 };
        let auto = if focused { (active + 1).saturating_sub(capacity) } else { 0 };
        let offset = editor.scroll.unwrap_or(auto).min(rows.len().saturating_sub(capacity));
        let selection = editor.selection();
        let mut track = TextTrack { area, field, offset, capacity, lines: Vec::new(), rows: Vec::new() };
        c.clip(area, || {
            for (i, row) in rows.iter().enumerate().skip(offset).take(capacity) {
                let y =
                    if multiline { area.y + (i - offset) as f32 * ROW_H } else { area.cy() - ROW_H * HALF };
                let r = rect(area.x, y, area.w, ROW_H);
                let positions = metrics.positions(text, row.clone(), r);
                let (_, end) = positions.last().copied().unwrap_or((area.x, row.start));
                let at = |offset: usize| {
                    positions.iter().find(|(_, index)| *index >= offset).map_or(area.right(), |(x, _)| *x)
                };
                if focused && !selection.is_empty() && selection.end > row.start && selection.start < end {
                    let left = at(selection.start.max(row.start));
                    c.fill(rect(left, y, at(selection.end.min(end)) - left, ROW_H), SELECTED);
                }
                row_text(c, r, &text[row.start..end], face, masked);
                if focused && i == active {
                    let left = at(cursor);
                    self.frame.borrow_mut().caret = Some((left, r.bottom()));
                    let caret = rect(left, r.cy() - CARET_HEIGHT * HALF, CARET_WIDTH, CARET_HEIGHT);
                    c.fill(caret, BLUE);
                }
                track.rows.push((r.cy(), positions));
            }
        });
        if rows.len() > capacity {
            const TRACK_W: f32 = 3.;
            const MIN_THUMB: f32 = 8.;
            let height = (area.h * capacity as f32 / rows.len() as f32).max(MIN_THUMB);
            let top = area.y + (area.h - height) * offset as f32 / (rows.len() - capacity) as f32;
            c.round(rect(area.right() + TINY, top, TRACK_W, height), TRACK_W * HALF, OUTLINE);
        }
        if multiline {
            track.lines = rows;
        }
        self.frame.borrow_mut().inputs.push(track);
    }
}
