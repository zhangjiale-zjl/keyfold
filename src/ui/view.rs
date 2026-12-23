use super::{art, editor::Field, icon::Icon, paint::*, state::*, theme::*};
use std::cell::RefCell;

pub const DEFAULT_WIDTH: i32 = 1080;
pub const DEFAULT_HEIGHT: i32 = 700;
pub const MIN_WIDTH: i32 = 850;
pub const MIN_HEIGHT: i32 = 566;
pub const TITLE_HEIGHT: f32 = 40.;
pub const SYS_W: f32 = 44.;
pub const SYS_H: f32 = 36.;
pub const SYS_COUNT: f32 = 3.;
pub const SYS_WIDTH: f32 = SYS_W * SYS_COUNT;
pub const NARROW: f32 = 980.;
pub const RAIL: f32 = 204.;
pub const RAIL_COMPACT: f32 = 76.;
pub const LIST: f32 = 324.;
pub const ACTION_H: f32 = 38.;

#[derive(Debug, Copy, Clone)]
pub struct Hit {
    pub action: Action,
    pub area: Rect,
    pub hint: &'static str,
}

pub struct TextTrack {
    pub area: Rect,
    pub field: Field,
    pub offset: usize,
    pub capacity: usize,
    pub lines: Vec<std::ops::Range<usize>>,
    pub rows: Vec<(f32, Vec<(f32, usize)>)>,
}

impl TextTrack {
    pub fn position(&self, (x, y): Point) -> usize {
        self.rows
            .iter()
            .min_by(|(a, _), (b, _)| (a - y).abs().total_cmp(&(b - y).abs()))
            .and_then(|(_, row)| row.iter().min_by(|(a, _), (b, _)| (a - x).abs().total_cmp(&(b - x).abs())))
            .map_or(0, |(_, pos)| *pos)
    }
}

#[derive(Default)]
pub struct Frame {
    pub hits: Vec<Hit>,
    pub(crate) cards: Vec<(crate::vault::EntryId, Rect)>,
    pub(crate) card_capacity: usize,
    pub inputs: Vec<TextTrack>,
    pub caret: Option<Point>,
    pub list: Rect,
    pub detail: Rect,
    pub list_capacity: usize,
    pub detail_max: usize,
    pub backup_capacity: usize,
}

impl Frame {
    pub(super) fn card_at(&self, point: Point) -> Option<crate::vault::EntryId> {
        self.cards.iter().find(|(_, r)| r.contains(point)).map(|(id, _)| *id)
    }

    pub fn at(&self, point: Point) -> Option<Action> {
        self.hits
            .iter()
            .rev()
            .find(|hit| hit.area.contains(point))
            .map(|hit| hit.action)
            .or_else(|| self.card_at(point).map(Action::Select))
    }

    pub fn area(&self, action: Action) -> Option<Rect> {
        self.hits.iter().find(|hit| hit.action == action).map(|hit| hit.area)
    }

    pub fn tab(&self, focused: Option<Action>, reverse: bool) -> Option<Action> {
        let mut actions = Vec::new();
        for action in self.hits.iter().map(|h| h.action) {
            if !matches!(action, Action::Minimize | Action::Maximize | Action::Close)
                && !actions.contains(&action)
            {
                actions.push(action);
            }
        }
        actions.sort_by_key(|action| !matches!(action, Action::Focus(_)));
        if actions.is_empty() {
            return None;
        }
        let at = actions.iter().position(|a| Some(*a) == focused);
        let index = match (at, reverse) {
            (None, true) | (Some(0), true) => actions.len() - 1,
            (None, false) => 0,
            (Some(n), true) => n - 1,
            (Some(n), false) => (n + 1) % actions.len(),
        };
        Some(actions[index])
    }
}

#[derive(Default)]
pub struct Renderer {
    plate: Option<Canvas>,
}

impl Renderer {
    pub fn draw(&mut self, c: &Canvas, app: &mut App) -> Frame {
        let view = View { c, app, frame: RefCell::default() };
        c.fill(c.bounds(), WHITE);
        if matches!(app.page, Page::Create | Page::Unlock) {
            let w = view.auth_width();
            let pixels = (w * c.scale).round() as i32;
            if self
                .plate
                .as_ref()
                .is_none_or(|p| p.width != pixels || p.height != c.height || p.scale != c.scale)
            {
                self.plate = Canvas::new(pixels, c.height, c.scale);
                if let Some(plate) = &self.plate {
                    art::plate(plate);
                }
            }
            if let Some(plate) = &self.plate {
                c.blit(plate, 0., 0.);
            } else {
                c.fill(rect(0., 0., w, c.bounds().h), NIGHT);
            }
            view.auth();
        } else {
            self.plate = None;
            view.workspace();
        }
        if app.dialog != Dialog::None {
            *view.frame.borrow_mut() = Frame::default();
            view.dialog();
        }
        view.system_buttons();
        if let Some(popup) = app.popup.as_ref() {
            *view.frame.borrow_mut() = Frame::default();
            view.popup(popup);
        }
        if app.show_hint {
            view.hint();
        }
        view.toast();
        let frame = view.frame.into_inner();
        if frame.list_capacity > 0 {
            app.list_capacity = frame.list_capacity;
            app.list_offset = app.list_offset.min(app.list_len().saturating_sub(app.list_capacity));
        }
        if frame.card_capacity > 0 {
            app.card_capacity = frame.card_capacity;
        }
        if frame.backup_capacity > 0 {
            app.backup_capacity = frame.backup_capacity;
            app.backup_offset = app.backup_offset.min(app.backups.len().saturating_sub(app.backup_capacity));
        }
        app.detail_max = frame.detail_max;
        app.detail_offset = app.detail_offset.min(frame.detail_max);
        frame
    }
}

pub(super) struct View<'a> {
    pub c: &'a Canvas,
    pub app: &'a App,
    pub frame: RefCell<Frame>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Style {
    Primary,
    Secondary,
    Ghost,
    Danger,
}

impl View<'_> {
    pub fn hit(&self, action: Action, area: Rect, hint: &'static str) {
        if area.w <= 0. || area.h <= 0. {
            return;
        }
        self.frame.borrow_mut().hits.push(Hit { action, area, hint });
        if self.app.focus == Some(action) && self.app.keyboard_focus && !matches!(action, Action::Focus(_)) {
            const OUTSET: f32 = -2.;
            self.c.border(area.inset(OUTSET, OUTSET), CORNER, BRIGHT_BLUE, FOCUS);
        }
    }

    pub fn hovered(&self, action: Action) -> bool {
        self.app.hover == Some(action)
    }

    pub fn pressed(&self, action: Action) -> bool {
        self.app.pressed == Some(action) && self.hovered(action)
    }

    pub fn icon_button(&self, action: Action, r: Rect, icon: Icon, color: Color, hint: &'static str) {
        let hover = self.hovered(action);
        if hover {
            self.c.round(r, SMALL_CORNER, if self.pressed(action) { OUTLINE } else { FOG });
        }
        let fg = if hover && color == MUTED { BLUE } else { color };
        icon.at(self.c, r, SYMBOL, fg);
        self.hit(action, r, hint);
    }

    pub fn button(&self, action: Action, r: Rect, label: &str, icon: Option<Icon>, style: Style) {
        let hover = self.hovered(action);
        let down = self.pressed(action);
        let (bg, fg) = match style {
            Style::Primary => (
                if down {
                    DEEP_BLUE
                } else if hover {
                    BRIGHT_BLUE
                } else {
                    BLUE
                },
                WHITE,
            ),
            Style::Secondary => (
                if down {
                    OUTLINE
                } else if hover {
                    FOG
                } else {
                    WHITE
                },
                if hover { BLUE } else { TEXT },
            ),
            Style::Danger => (if hover { ALERT.mix(INK, MUTED_TINT) } else { ALERT }, WHITE),
            Style::Ghost => (if hover { WASH } else { WHITE }, BLUE),
        };
        let c = self.c;
        if style != Style::Ghost || hover {
            c.round(r, CORNER, bg);
        }
        if style == Style::Secondary {
            c.border(r, CORNER, OUTLINE, HAIR);
        }
        let face = if r.h >= BUTTON_HEIGHT { EMPHASIS } else { LABEL };
        if let Some(icon) = icon {
            let width = c.measure(label, face);
            let gap = TIGHT;
            let start = r.cx() - (width + SYMBOL + gap) * HALF;
            icon.draw(c, start + SYMBOL * HALF, r.cy(), SYMBOL, fg);
            c.text(label, rect(start + SYMBOL + gap, r.y, width + TINY, r.h), face, fg, Align::Left);
        } else {
            c.text(label, r, face, fg, Align::Center);
        }
        self.hit(action, r, "");
    }

    pub fn keycap(&self, area: Rect, text: &str) {
        const RADIUS: f32 = 5.;
        self.c.round(area, RADIUS, FOG);
        self.c.border(area, RADIUS, OUTLINE, HAIR);
        self.c.text(text, area, KEYCAP, MUTED, Align::Center);
    }

    pub fn segments(&self, r: Rect, items: &[(Action, &str)], selected: Action) {
        const INSET: f32 = 3.;
        self.c.round(r, CORNER, FOG);
        let w = (r.w - INSET * BOTH) / items.len() as f32;
        for (i, &(action, label)) in items.iter().enumerate() {
            let area = rect(r.x + INSET + w * i as f32, r.y + INSET, w, r.h - INSET * BOTH);
            let active = action == selected;
            if active {
                self.c.round(area, SMALL_CORNER, WHITE);
                self.c.border(area, SMALL_CORNER, OUTLINE, HAIR);
            }
            let color = if active || self.hovered(action) { BLUE } else { MUTED };
            self.c.text(label, area, if active { LABEL } else { REGULAR }, color, Align::Center);
            self.hit(action, area, "");
        }
    }

    fn system_buttons(&self) {
        const SIZE: f32 = 16.;
        const CLOSE: Color = Color::rgb(0xd83c51);
        let start = self.c.bounds().right() - SYS_WIDTH;
        let maximize = if self.app.maximized { Icon::Unmaximize } else { Icon::Maximize };
        for (i, (action, icon)) in
            [(Action::Minimize, Icon::Minus), (Action::Maximize, maximize), (Action::Close, Icon::Cross)]
                .into_iter()
                .enumerate()
        {
            let height = if self.app.vault().is_open() { super::workspace::TOOLBAR } else { SYS_H };
            let area = rect(start + SYS_W * i as f32, 0., SYS_W, height);
            let close = action == Action::Close;
            let hover = self.hovered(action);
            if hover {
                self.c.fill(area, if close { CLOSE } else { RULE });
            }
            icon.at(self.c, area, SIZE, if close && hover { WHITE } else { TEXT });
            let hint = match action {
                Action::Close if self.app.runs_in_background() => "关闭到托盘 · Ctrl+Q 退出",
                Action::Close => "退出 Keyfold",
                Action::Minimize => "最小化并锁定",
                _ => "",
            };
            self.hit(action, area, hint);
        }
    }

    fn hint(&self) {
        const H: f32 = 30.;
        const SIDE: f32 = 20.;
        let frame = self.frame.borrow();
        let Some(hit) = frame.hits.iter().find(|h| Some(h.action) == self.app.hover && !h.hint.is_empty())
        else {
            return;
        };
        let b = self.c.bounds();
        let w = self.c.measure(hit.hint, SMALL) + SIDE;
        let x = (hit.area.cx() - w * HALF).clamp(TIGHT, (b.w - w - TIGHT).max(TIGHT));
        let y = if hit.area.bottom() + H + GAP > b.h {
            hit.area.y - H - TIGHT
        } else {
            hit.area.bottom() + TIGHT
        };
        let r = rect(x, y, w, H);
        self.c.round(r, SMALL_CORNER, INK);
        self.c.text(hit.hint, r, SMALL, WHITE, Align::Center);
    }

    fn toast(&self) {
        const H: f32 = 42.;
        const PAD: f32 = 54.;
        const BOTTOM: f32 = 26.;
        const SHADE: u8 = 22;
        let (text, error) = if let Some(toast) = &self.app.toast {
            (toast.text, toast.error)
        } else if self.app.lock_warning {
            ("即将锁定，点击或按键可继续使用。", false)
        } else {
            return;
        };
        let b = self.c.bounds();
        let w = self.c.measure(text, REGULAR) + PAD;
        let r = rect(b.cx() - w * HALF, b.bottom() - BOTTOM - H, w, H);
        self.c.round(r.offset(0., TINY), CORNER, INK.alpha(SHADE));
        self.c.round(r, CORNER, if error { ALERT } else { INK });
        let (icon, color) = if error {
            (Icon::Alert, WHITE)
        } else if self.app.lock_warning {
            (Icon::Clock, MINT)
        } else {
            (Icon::Check, MINT)
        };
        icon.draw(self.c, r.x + GUTTER, r.cy(), SYMBOL, color);
        self.c.text(
            text,
            rect(r.x + GUTTER + PADDING, r.y, w - GUTTER - PADDING, H),
            REGULAR,
            WHITE,
            Align::Left,
        );
    }
}
