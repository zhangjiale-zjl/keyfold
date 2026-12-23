use super::{
    editor::Field,
    fields::{ROW_H, lines},
    icon::Icon,
    paint::*,
    state::*,
    theme::*,
    view::{ACTION_H, Style, View},
    workspace::date_time,
};
use crate::vault::Entry;
use zeroize::Zeroizing;

const PAD_WIDE: f32 = 36.;
const PAD_NARROW: f32 = 24.;
const ROOMY: f32 = 523.;
const TALL: f32 = 566.;
const HEADER_H: f32 = 54.;
const TILE: f32 = 50.;
const KIND_W: f32 = 135.;
const EDIT_W: f32 = 84.;
const HEADING_GAP: f32 = 32.;
const HEADING_GAP_SHORT: f32 = 18.;
const KEY_H: f32 = 38.;
const KEY_LABEL_H: f32 = 24.;
const KEY_GAP: f32 = 18.;
const KEY_GAP_SHORT: f32 = 10.;
const VALUE_H: f32 = 132.;
const VALUE_H_SHORT: f32 = 116.;
const VALUE_PAD: f32 = 20.;
const LABEL_TOP: f32 = 13.;
const COPY_WIDTH: f32 = 104.;
const BULLET_COUNT: usize = 12;
const BULLET_R: f32 = 3.25;
const DOT_PITCH: f32 = 12.;
const NOTES_TOP: f32 = 26.;
const NOTES_TOP_SHORT: f32 = 16.;
const NOTE_SPACE: f32 = 10.;
const FOOT_H: f32 = 82.;
const FOOT_SHORT: f32 = 64.;
const FOOT_LABEL: f32 = 21.;
const SECRET_ROW_H: f32 = 24.;
const VALUE_BOX: Color = Color::rgb(0xf5f7fe);
const BOX_EDGE: Color = Color::rgb(0xe0e6f8);

impl View<'_> {
    pub fn detail(&self, b: Rect, e: &Entry) {
        let c = self.c;
        let pad = if b.w >= ROOMY { PAD_WIDE } else { PAD_NARROW };
        let short = b.h < TALL;
        let x = b.x + pad;
        let w = b.w - pad * BOTH;
        let y = b.y + if short { PAD_NARROW } else { PAD_WIDE };
        let head = rect(x, y, w, HEADER_H);
        let tile = rect(x, head.cy() - TILE * HALF, TILE, TILE);
        let color = accent(e.kind);
        c.round(tile, PANEL_CORNER, WHITE.mix(color, MUTED_TINT));
        Icon::from(e.kind).at(c, tile, LARGE, color);
        let label = rect(tile.right() + PADDING, head.y, KIND_W, head.h);
        if let Some(origin) = self.app.login_origin() {
            let count = self
                .app
                .vault()
                .entries()
                .iter()
                .filter(|entry| entry.login.as_ref().is_some_and(|l| l.matches(origin)))
                .count();
            let open = rect(tile.right() + GAP, label.cy() - ACTION_H * HALF, KIND_W, ACTION_H);
            let title = format!("同站账号 · {count}");
            self.button(Action::OpenSite, open, &title, Some(Icon::Globe), Style::Secondary);
            let add = rect(open.right() + TINY, head.cy() - ICON_BUTTON * HALF, ICON_BUTTON, ICON_BUTTON);
            self.icon_button(Action::AddAccount, add, Icon::Plus, BLUE, "为此网站添加账号");
        } else {
            c.text(e.kind.name(), label, EMPHASIS, TEXT, Align::Left);
        }
        let edit = rect(head.right() - EDIT_W, head.cy() - ACTION_H * HALF, EDIT_W, ACTION_H);
        self.icon_button(
            Action::Favorite,
            rect(edit.x - GAP - ACTION_H, edit.y, ACTION_H, ACTION_H),
            Icon::Star,
            if e.favorite { AMBER } else { MUTED },
            if e.favorite { "取消收藏" } else { "收藏" },
        );
        self.button(Action::Edit, edit, "编辑", Some(Icon::Pencil), Style::Secondary);
        let name_y = head.bottom() + if short { HEADING_GAP_SHORT } else { HEADING_GAP };
        c.text("键名", rect(x, name_y, w, KEY_LABEL_H), SMALL, MUTED, Align::Left);
        let name = rect(x, name_y + KEY_LABEL_H, w - ICON_BUTTON - GAP, KEY_H);
        c.text(&e.key, name, TITLE, INK, Align::Left);
        let copy_key =
            rect(head.right() - ICON_BUTTON, name.cy() - ICON_BUTTON * HALF, ICON_BUTTON, ICON_BUTTON);
        self.icon_button(Action::CopyKey, copy_key, Icon::Copy, MUTED, "复制键名");
        let value = rect(
            x,
            name.bottom() + if short { KEY_GAP_SHORT } else { KEY_GAP },
            w,
            if short { VALUE_H_SHORT } else { VALUE_H },
        );
        self.value_box(value);
        let footer_h = if short { FOOT_SHORT } else { FOOT_H };
        let footer = rect(x, b.bottom() - footer_h, w, footer_h);
        let mut note_y = value.bottom() + if short { NOTES_TOP_SHORT } else { NOTES_TOP };
        if let Some(login) = &e.login {
            const CAPTION_W: f32 = 56.;
            const LOGIN_ROW: f32 = 27.;
            const ADD_SITE: f32 = 62.;
            let row = |y| rect(x, y, w, LOGIN_ROW);
            let text = |y| rect(x + CAPTION_W, y, w - CAPTION_W, LOGIN_ROW);
            c.text("账号", row(note_y), SMALL, MUTED, Align::Left);
            let mut user = text(note_y);
            user.w -= ICON_BUTTON + TIGHT;
            c.text(login.username(), user, REGULAR, INK, Align::Left);
            let copy = rect(user.right() + TIGHT, user.y, ICON_BUTTON, LOGIN_ROW);
            self.icon_button(Action::CopyUsername, copy, Icon::Copy, MUTED, "复制账号");
            let y = note_y + LOGIN_ROW;
            c.text("网站", row(y), SMALL, MUTED, Align::Left);
            let count = login.origins().len();
            let mut site = text(y);
            if count > 1 {
                site.w -= ADD_SITE;
                c.text(&format!("共 {count} 站"), row(y), SMALL, MUTED, Align::Right);
            }
            c.text(self.app.login_origin().unwrap_or_default(), site, REGULAR, DEEP_BLUE, Align::Left);
            self.hit(Action::OpenSite, site, "查看同站账号");
            note_y = y + LOGIN_ROW + if short { TINY } else { GAP };
        }
        c.text("备注", rect(x, note_y, w, KEY_LABEL_H), SMALL, MUTED, Align::Left);
        let note_top = note_y + KEY_LABEL_H + NOTE_SPACE;
        let note = rect(x, note_top, w, footer.y - note_top - PADDING);
        if e.note.trim().is_empty() {
            c.text("暂无备注", rect(x, note.y, w, ROW_H), REGULAR, SUBTLE, Align::Left);
        } else {
            let rows = lines(c, &e.note, REGULAR, w);
            let count = (note.h / ROW_H).floor().max(1.) as usize;
            for (i, range) in rows.iter().take(count).enumerate() {
                let line = rect(x, note.y + i as f32 * ROW_H, w, ROW_H);
                if i + 1 == count && rows.len() > count {
                    let tail = Zeroizing::new(format!("{}…", &e.note[range.clone()]));
                    c.text(&tail, line, REGULAR, TEXT, Align::Left);
                } else {
                    c.text(&e.note[range.clone()], line, REGULAR, TEXT, Align::Left);
                }
            }
        }
        c.fill(rect(footer.x, footer.y, footer.w, HAIR), RULE);
        for (i, (label, date)) in [("创建于", e.created), ("更新于", e.modified)].into_iter().enumerate()
        {
            let y = footer.cy() - FOOT_LABEL + i as f32 * FOOT_LABEL;
            c.text(
                &format!("{label}   {}", date_time(date, false)),
                rect(x, y, w, FOOT_LABEL),
                CAPTION,
                MUTED,
                Align::Left,
            );
        }
        let trash =
            rect(footer.right() - ICON_BUTTON, footer.cy() - ICON_BUTTON * HALF, ICON_BUTTON, ICON_BUTTON);
        self.icon_button(
            Action::Delete,
            trash,
            Icon::Trash,
            if self.hovered(Action::Delete) { ALERT } else { MUTED },
            "删除条目",
        );
    }

    fn value_box(&self, r: Rect) {
        const UP_DOWN: f32 = 23.;
        const COUNTER_W: f32 = 112.;
        const REVEAL_HINT: f32 = 145.;
        const COPY_GAP: f32 = 16.;
        const OFFSET: f32 = 13.;
        let c = self.c;
        let open = self.app.revealed.is_some();
        c.round(r, PANEL_CORNER, VALUE_BOX);
        c.border(r, PANEL_CORNER, BOX_EDGE, HAIR);
        let label = rect(r.x + VALUE_PAD, r.y + LABEL_TOP, r.w - VALUE_PAD * BOTH, GUTTER);
        c.text("值", label, REGULAR, MUTED, Align::Left);
        let reveal = rect(r.right() - ICON_BUTTON - OFFSET, r.y + TIGHT, ICON_BUTTON, ICON_BUTTON);
        if open {
            let hint = format!("{} 秒后隐藏", self.app.reveal_seconds);
            c.text(
                &hint,
                rect(reveal.x - REVEAL_HINT, reveal.y, REVEAL_HINT - TIGHT, reveal.h),
                CAPTION,
                MUTED,
                Align::Right,
            );
        }
        self.icon_button(
            Action::Reveal,
            reveal,
            if open { Icon::EyeOff } else { Icon::Eye },
            if open { BLUE } else { MUTED },
            if open { "隐藏值" } else { "显示值 12 秒" },
        );
        let copy =
            rect(r.right() - VALUE_PAD - COPY_WIDTH, r.bottom() - VALUE_PAD - ACTION_H, COPY_WIDTH, ACTION_H);
        let display = rect(
            label.x,
            label.bottom() + TIGHT,
            copy.x - label.x - COPY_GAP,
            r.bottom() - GAP - label.bottom() - TIGHT,
        );
        if let Some(value) = self.app.revealed.as_ref() {
            let rows = lines(c, value, CODE, display.w);
            let capacity = (display.h / SECRET_ROW_H).floor().max(1.) as usize;
            let max_scroll = rows.len().saturating_sub(capacity);
            self.frame.borrow_mut().detail_max = max_scroll;
            let offset = self.app.detail_offset.min(max_scroll);
            let y = if rows.len() == 1 { copy.cy() - SECRET_ROW_H * HALF } else { display.y };
            for (i, row) in rows.iter().skip(offset).take(capacity).enumerate() {
                let line = rect(display.x, y + i as f32 * SECRET_ROW_H, display.w, SECRET_ROW_H);
                let text = Zeroizing::new(value[row.clone()].replace('\t', "    "));
                c.text(&text, line, CODE, INK, Align::Raw);
            }
            if max_scroll > 0 {
                let top = rect(label.x + GUTTER, label.y, UP_DOWN, UP_DOWN);
                let bottom = top.offset(UP_DOWN + COUNTER_W, 0.);
                let indicator = rect(top.right(), label.y, COUNTER_W, UP_DOWN);
                self.icon_button(Action::DetailScroll(-1), top, Icon::Back, MUTED, "上一行");
                c.text(&format!("{} / {}", offset + 1, rows.len()), indicator, KEYCAP, MUTED, Align::Center);
                self.icon_button(Action::DetailScroll(1), bottom, Icon::Right, MUTED, "下一行");
            }
        } else {
            for index in 0..BULLET_COUNT {
                c.disc(circle(display.x + BULLET_R + index as f32 * DOT_PITCH, copy.cy(), BULLET_R), INK);
            }
        }
        self.button(Action::CopyValue, copy, "复制值", Some(Icon::Copy), Style::Primary);
    }

    pub fn empty(&self, b: Rect, first: bool) {
        const ART_OFFSET: f32 = 79.;
        const TOP: f32 = 4.;
        const CAPTION_GAP: f32 = 45.;
        const ADD_Y: f32 = 105.;
        const ADD_W: f32 = 146.;
        let c = self.c;
        let search = !self.app.text(Field::Search).is_empty();
        let (title, description) = if first {
            ("保存第一条记录", "给密码或密钥起个名字，以后按键名就能找到它。")
        } else if search {
            ("没有搜索结果", "试试其他键名或备注。")
        } else if self.app.filter == Filter::Stars {
            ("还没有收藏", "点击条目上的星标，即可在这里快速找到它。")
        } else if self.app.filter == Filter::Sites {
            ("添加第一个网站账号", "填写登录网站、账号和密码，在这里按网站管理。")
        } else {
            ("这个分类还是空的", "新建条目时会自动选中当前分类。")
        };
        self.cards(b.cx(), b.cy() - ART_OFFSET, search);
        c.text(title, rect(b.x, b.cy() + TOP, b.w, HEADING), TITLE, INK, Align::Center);
        c.text(description, rect(b.x, b.cy() + CAPTION_GAP, b.w, GUTTER), REGULAR, MUTED, Align::Center);
        let r = rect(b.cx() - ADD_W * HALF, b.cy() + ADD_Y, ADD_W, BUTTON_HEIGHT);
        if search {
            self.button(Action::ClearSearch, r, "清空搜索", None, Style::Secondary);
        } else if self.app.filter == Filter::Stars {
            self.button(Action::Filter(Filter::All), r, "查看全部条目", None, Style::Secondary);
        } else if self.app.filter == Filter::Sites {
            self.button(Action::New, r, "添加网站", Some(Icon::Plus), Style::Primary);
        } else {
            self.button(Action::New, r, "新建条目", Some(Icon::Plus), Style::Primary);
        }
    }

    fn cards(&self, cx: f32, cy: f32, search: bool) {
        const RADIUS: f32 = 82.;
        const W: f32 = 126.;
        const H: f32 = 78.;
        const OFFSET: f32 = 16.;
        const SHADOW: u8 = 15;
        const TILE: f32 = 26.;
        const BAR: f32 = 52.;
        const BAR_HEIGHT: f32 = 6.;
        const COUNT: usize = 7;
        const DOT_R: f32 = 2.8;
        const SPACING: f32 = 11.;
        const BORDER: f32 = 12.;
        let c = self.c;
        c.disc(circle(cx, cy, RADIUS), FOG);
        let card = rect(cx - W * HALF + TIGHT, cy - H * HALF + TIGHT, W, H);
        c.round(card.offset(-OFFSET, -OFFSET), BORDER, BRIGHT_BLUE);
        c.round(card.offset(0., TINY), BORDER, BLUE.alpha(SHADOW));
        c.round(card, BORDER, WHITE);
        c.border(card, BORDER, OUTLINE, HAIR);
        let tile = rect(card.x + GAP, card.y + GAP, TILE, TILE);
        c.round(tile, SMALL_CORNER, WASH);
        if search { Icon::Search } else { Icon::Key }.at(c, tile, SYMBOL, BLUE);
        c.round(
            rect(tile.right() + GAP, tile.cy() - BAR_HEIGHT * HALF, BAR, BAR_HEIGHT),
            BAR_HEIGHT * HALF,
            OUTLINE,
        );
        for i in 0..COUNT {
            c.disc(circle(tile.x + TINY + i as f32 * SPACING, card.bottom() - GUTTER, DOT_R), BLUE);
        }
    }
}
