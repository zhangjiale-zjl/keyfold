//! Website groups are a view over existing entries. Every control addresses a single entry.
use super::{
    icon::Icon,
    paint::*,
    state::{AccountAction, Action},
    theme::*,
    view::{ACTION_H, Style, View},
};
use crate::vault::Entry;

const HEADER: f32 = 94.;
const SHORT_HEADER: f32 = 74.;
const SHORT_HEIGHT: f32 = 560.;
const SITE_TILE: f32 = 44.;
const ADD_WIDTH: f32 = 116.;
const HOST_HEIGHT: f32 = 28.;
const CARD_MIN: f32 = 172.;
const CARD_MAX: f32 = 244.;
const CARD_GAP: f32 = 14.;
const CARD_EDGE: Color = Color::rgb(0xb6c6ff);
const CARD_MARK: f32 = 3.;
const CARD_TITLE: Font = Font::Bold(16);
const CARD_TITLE_H: f32 = 34.;
const COMPACT_CARD: f32 = 208.;
const LABEL_WIDTH: f32 = 48.;
const FOOTER_H: f32 = 32.;
const INSPECT_WIDTH: f32 = 62.;
const EDIT_WIDTH: f32 = 74.;
const FIELD_MAX: f32 = 46.;
const PAGE_H: f32 = 40.;
const PAGE_TEXT: f32 = 108.;
const TIMER_W: f32 = 46.;
const MASK: &str = "••••••••••••";

impl View<'_> {
    pub(super) fn accounts(&self, b: Rect) {
        let site = &self.app.sites[self.app.site_index];
        let total = self.app.results.len();
        let short = b.h < SHORT_HEIGHT;
        let pad = if short { PADDING } else { GUTTER };
        let body = b.inset(pad, 0.);
        let head = rect(body.x, b.y, body.w, if short { SHORT_HEADER } else { HEADER });
        let mark = rect(head.x, head.cy() - SITE_TILE * HALF, SITE_TILE, SITE_TILE);
        self.c.round(mark, PANEL_CORNER, WASH);
        Icon::Globe.at(self.c, mark, LARGE, BLUE);
        let add = rect(head.right() - ADD_WIDTH, head.cy() - ACTION_H * HALF, ADD_WIDTH, ACTION_H);
        let x = mark.right() + GAP;
        let title = rect(x, mark.y - TINY, add.x - x - GAP, HOST_HEIGHT);
        self.c.text(site.host(), title, SUBHEAD, INK, Align::Left);
        let sub = rect(x, title.bottom(), title.w, GUTTER);
        self.c.text(&format!("{total} 个账号"), sub, SMALL, MUTED, Align::Left);
        self.button(Action::AddAccount, add, "添加账号", Some(Icon::Plus), Style::Primary);

        let height = b.bottom() - head.bottom() - if short { GAP } else { PADDING };
        let fits = |space: f32| ((space + CARD_GAP) / (CARD_MIN + CARD_GAP)).floor().max(1.) as usize;
        let paged = total > fits(height);
        let space = if paged { height - PAGE_H } else { height };
        let capacity = fits(space).min(total).max(1);
        let card_h = ((space + CARD_GAP) / capacity as f32 - CARD_GAP).min(CARD_MAX);
        let start = self.app.account_page_start(capacity);
        self.frame.borrow_mut().card_capacity = capacity;
        for (i, &id) in self.app.results.iter().skip(start).take(capacity).enumerate() {
            let Some(entry) = self.app.vault().get(id) else { continue };
            let r = rect(body.x, head.bottom() + i as f32 * (card_h + CARD_GAP), body.w, card_h);
            self.account_card(r, entry);
        }
        if paged {
            let y = body.bottom() - if short { GAP } else { PADDING } - PAGE_H;
            let number = rect(body.cx() - PAGE_TEXT * HALF, y, PAGE_TEXT, PAGE_H);
            let range = format!("第 {} / {} 页", start / capacity + 1, total.div_ceil(capacity));
            self.c.text(&range, number, SMALL, MUTED, Align::Center);
            if start > 0 {
                let prev = rect(number.x - ICON_BUTTON, y, ICON_BUTTON, PAGE_H);
                self.icon_button(Action::DetailScroll(-1), prev, Icon::Back, MUTED, "上一页账号");
            }
            if start + capacity < total {
                let next = rect(number.right(), y, ICON_BUTTON, PAGE_H);
                self.icon_button(Action::DetailScroll(1), next, Icon::Right, MUTED, "下一页账号");
            }
        }
    }

    fn account_card(&self, r: Rect, entry: &Entry) {
        let Some(login) = &entry.login else { return };
        let c = self.c;
        let select = Action::Select(entry.id);
        let action = |op| Action::Account(entry.id, op);
        let active = self.app.selected == Some(entry.id);
        let compact = r.h < COMPACT_CARD;
        let pad = if compact { PADDING } else { MEDIUM };
        let gap = if compact { TINY } else { TIGHT };
        let inner = r.inset(pad, gap + TINY);
        self.frame.borrow_mut().cards.push((entry.id, r));
        c.round(r, PANEL_CORNER, WHITE);
        let edge = if active || self.hovered(select) { CARD_EDGE } else { OUTLINE };
        c.border(r, PANEL_CORNER, edge, HAIR);
        let head = rect(inner.x, inner.y, inner.w, CARD_TITLE_H);
        if active {
            c.round(rect(r.x, head.cy() - GAP, CARD_MARK, GUTTER), CARD_MARK * HALF, BLUE);
        }
        let trash = rect(head.right() - ICON_BUTTON, head.y, ICON_BUTTON, head.h);
        let edit = rect(trash.x - EDIT_WIDTH - TINY, head.y, EDIT_WIDTH, head.h);
        let star = rect(edit.x - ICON_BUTTON - TINY, head.y, ICON_BUTTON, head.h);
        let title = rect(head.x, head.y, star.x - head.x - TIGHT, head.h);
        c.text(&entry.key, title, CARD_TITLE, if active { DEEP_BLUE } else { INK }, Align::Left);
        self.hit(select, title, "选中账号");
        self.icon_button(
            action(AccountAction::Favorite),
            star,
            Icon::Star,
            if entry.favorite { AMBER } else { MUTED },
            if entry.favorite { "取消收藏" } else { "收藏账号" },
        );
        self.button(action(AccountAction::Edit), edit, "编辑", Some(Icon::Pencil), Style::Ghost);
        let delete = action(AccountAction::Delete);
        self.icon_button(
            delete,
            trash,
            Icon::Trash,
            if self.hovered(delete) { ALERT } else { MUTED },
            "删除账号",
        );

        let footer = rect(inner.x, inner.bottom() - FOOTER_H, inner.w, FOOTER_H);
        let field_h = ((footer.y - head.bottom() - gap * (BOTH + 1.)) * HALF).min(FIELD_MAX);
        let pitch = (footer.y - head.bottom() - field_h * BOTH) / (BOTH + 1.);
        let user = rect(inner.x, head.bottom() + pitch, inner.w, field_h);
        let password = user.offset(0., field_h + pitch);
        let field = |r: Rect, label: &str, op, hint| {
            c.text(label, r, SMALL, MUTED, Align::Left);
            let box_area = rect(r.x + LABEL_WIDTH, r.y, r.w - LABEL_WIDTH, r.h);
            c.round(box_area, SMALL_CORNER, FOG);
            let copy = rect(
                box_area.right() - ICON_BUTTON - TINY,
                r.cy() - ICON_BUTTON * HALF,
                ICON_BUTTON,
                ICON_BUTTON,
            );
            self.icon_button(action(op), copy, Icon::Copy, MUTED, hint);
            rect(box_area.x + GAP, r.y, copy.x - box_area.x - GAP - TINY, r.h)
        };
        let user_text = field(user, "账号", AccountAction::Username, "复制账号");
        c.text(login.username(), user_text, REGULAR, INK, Align::Left);
        let mut value = field(password, "密码", AccountAction::Password, "复制密码");
        let eye =
            rect(value.right() - ICON_BUTTON, password.cy() - ICON_BUTTON * HALF, ICON_BUTTON, ICON_BUTTON);
        value.w -= ICON_BUTTON + TINY;
        let reveal = action(AccountAction::Reveal);
        if active && let Some(secret) = &self.app.revealed {
            let timer = rect(value.right() - TIMER_W, value.y, TIMER_W, value.h);
            value.w -= TIMER_W;
            c.text(secret, value, CODE, INK, Align::Left);
            c.text(&format!("{} 秒", self.app.reveal_seconds), timer, CAPTION, MUTED, Align::Center);
            self.icon_button(reveal, eye, Icon::EyeOff, BLUE, "隐藏密码");
        } else {
            c.text(MASK, value, CODE, INK, Align::Left);
            self.icon_button(reveal, eye, Icon::Eye, MUTED, "显示密码 12 秒");
        }

        let details = rect(footer.right() - INSPECT_WIDTH, footer.y, INSPECT_WIDTH, footer.h);
        let note =
            rect(footer.x + LABEL_WIDTH, footer.y, footer.w - LABEL_WIDTH - INSPECT_WIDTH - TIGHT, footer.h);
        c.text("备注", footer, SMALL, MUTED, Align::Left);
        let first_line = entry.note.trim().lines().next().unwrap_or("暂无备注");
        c.text(
            first_line,
            note,
            SMALL,
            if entry.note.trim().is_empty() { SUBTLE } else { TEXT },
            Align::Left,
        );
        let inspect = action(AccountAction::Inspect);
        if self.hovered(inspect) {
            c.round(details, SMALL_CORNER, WASH);
        }
        c.text("详情", details.inset(TIGHT, 0.), SMALL, DEEP_BLUE, Align::Left);
        Icon::Right.draw(c, details.right() - GAP, details.cy(), INLINE, DEEP_BLUE);
        self.hit(inspect, details, "查看完整条目");
    }
}
