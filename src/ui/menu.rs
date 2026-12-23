use super::{
    editor::Field,
    icon::Icon,
    paint::*,
    state::*,
    theme::*,
    view::{Frame, View},
};

const WIDTH: f32 = 202.;
const STEP: f32 = 37.;
const PAD: f32 = 6.;
const OUTSET: f32 = 10.;
const MENU_RADIUS: f32 = 12.;
const SHADOW_ALPHA: u8 = 18;
const LABEL_OFFSET: f32 = 40.;
const MARK_X: f32 = 20.;
const HOTKEY_W: f32 = 62.;

#[derive(Clone, Copy)]
struct Item {
    action: Action,
    title: &'static str,
    icon: Icon,
    hint: &'static str,
}

const fn item(action: Action, title: &'static str, icon: Icon, hint: &'static str) -> Item {
    Item { action, title, icon, hint }
}

pub struct Popup {
    point: Point,
    items: Vec<Item>,
    index: usize,
}

impl App {
    pub fn popup_at(&mut self, frame: &Frame, point: Point, now: u64) {
        self.popup = None;
        self.touch(now);
        self.show_hint = false;
        self.keyboard_focus = false;
        self.hover = None;
        let mut items = Vec::new();
        match frame.at(point) {
            Some(Action::Focus(field)) => {
                self.focus_field(field);
                if self.editor(field).selection().is_empty()
                    && let Some(track) = frame.inputs.iter().find(|t| t.field == field)
                {
                    self.editor_mut(field).place(track.position(point), false);
                }
                if !self.editor(field).selection().is_empty()
                    && (!field.sensitive() || (field == Field::Value && self.shown == Some(field)))
                {
                    items.push(item(Action::CopySelection, "复制", Icon::Copy, "Ctrl C"));
                }
                items.push(item(Action::Paste, "粘贴", Icon::Paste, "Ctrl V"));
                if !self.text(field).is_empty() {
                    items.push(item(Action::SelectAll, "全选", Icon::Select, "Ctrl A"));
                }
                if field == Field::Value {
                    items.push(item(Action::Generate, "生成密码", Icon::Shuffle, ""));
                }
            }
            hit if self.page == Page::Entries && self.dialog == Dialog::None => {
                if let Some(id) = frame.card_at(point) {
                    self.act(Action::Select(id), now);
                } else if self.filter == Filter::Sites {
                    return;
                } else if let Some(Action::Select(id)) = hit {
                    self.act(Action::Select(id), now);
                } else if !frame.detail.contains(point) {
                    return;
                }
                let Some(entry) = self.selected.and_then(|id| self.vault().get(id)) else {
                    return;
                };
                let star = if entry.favorite { "取消收藏" } else { "加入收藏" };
                items.push(item(
                    Action::CopyValue,
                    if entry.login.is_some() { "复制密码" } else { "复制值" },
                    Icon::Copy,
                    "Ctrl C",
                ));
                if entry.login.is_some() {
                    items.push(item(Action::CopyUsername, "复制账号", Icon::Copy, ""));
                    if self.filter != Filter::Sites {
                        items.push(item(Action::OpenSite, "同站账号", Icon::Globe, ""));
                    }
                    items.push(item(Action::AddAccount, "添加账号", Icon::Plus, ""));
                }
                items.extend([
                    item(Action::CopyKey, "复制键名", Icon::Key, ""),
                    item(Action::Favorite, star, Icon::Star, ""),
                    item(Action::Edit, "编辑", Icon::Pencil, "Ctrl E"),
                    item(Action::Delete, "删除条目", Icon::Trash, "Del"),
                ]);
                self.hide();
            }
            _ => return,
        }
        self.popup = Some(Popup { point, items, index: 0 });
    }

    pub fn menu_key(&mut self, delta: isize, activate: bool, now: u64) -> Effect {
        let Some(popup) = self.popup.as_mut() else {
            return Effect::None;
        };
        if activate {
            let action = popup.items[popup.index].action;
            return self.act(action, now);
        }
        if delta == 0 {
            self.popup = None;
        } else {
            self.keyboard_focus = true;
            self.hover = None;
            let count = popup.items.len() as isize;
            popup.index = (popup.index as isize + delta).rem_euclid(count) as usize;
        }
        Effect::None
    }
}

impl View<'_> {
    pub fn popup(&self, popup: &Popup) {
        let c = self.c;
        let b = c.bounds();
        let h = STEP * popup.items.len() as f32 + PAD * BOTH;
        let x = popup.point.0.min(b.w - WIDTH - OUTSET).max(OUTSET);
        let y = popup.point.1.min(b.h - h - OUTSET).max(OUTSET);
        let r = rect(x, y, WIDTH, h);
        c.round(r.inset(-TINY, -TINY).offset(0., TINY), PANEL_CORNER, INK.alpha(SHADOW_ALPHA));
        c.round(r, MENU_RADIUS, WHITE);
        c.border(r, MENU_RADIUS, OUTLINE, HAIR);
        for (i, entry) in popup.items.iter().enumerate() {
            let row = rect(x + PAD, y + PAD + i as f32 * STEP, WIDTH - PAD * BOTH, STEP);
            let active = self.hovered(entry.action) || (self.app.keyboard_focus && popup.index == i);
            if active {
                c.round(row, SMALL_CORNER, WASH);
            }
            let color = if entry.action == Action::Delete {
                ALERT
            } else if active {
                BLUE
            } else {
                TEXT
            };
            entry.icon.draw(c, row.x + MARK_X, row.cy(), INLINE, color);
            let text_area = rect(row.x + LABEL_OFFSET, row.y, row.w - LABEL_OFFSET - HOTKEY_W, row.h);
            c.text(entry.title, text_area, REGULAR, color, Align::Left);
            c.text(entry.hint, row.inset(GAP, 0.), KEYCAP, MUTED, Align::Right);
            self.hit(entry.action, row, "");
        }
    }
}
