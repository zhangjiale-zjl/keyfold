use super::{
    editor::Field,
    icon::{self, Icon},
    paint::*,
    state::*,
    theme::*,
    view::{LIST, NARROW, RAIL, RAIL_COMPACT, SYS_WIDTH, Style, View},
};
use crate::vault::{Entry, Kind};
use std::ptr::null;
use windows_sys::Win32::Foundation::{FILETIME, SYSTEMTIME};
use windows_sys::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime};

pub const TOOLBAR: f32 = 76.;
const LOGO_LEFT: f32 = 25.;
const LOGO_Y: f32 = 22.;
const RAIL_PAD: f32 = 14.;
const COMPACT_PAD: f32 = 12.;
const NAV_H: f32 = 46.;
const NAV_STEP: f32 = 51.;
const NAV_TOP: f32 = 88.;
const NAV_ICON_X: f32 = 23.;
const NAV_LABEL_X: f32 = 44.;
const NAV_COUNT_W: f32 = 30.;
const NAV_COUNT_RIGHT: f32 = 12.;
const NAV_SECTION_Y: f32 = 250.;
const NAV_GROUP_Y: f32 = 282.;
const SHORT_GROUP_Y: f32 = 239.;
const NAV_SHORT: f32 = 626.;
const COMPACT_STEP: f32 = 44.;
const COMPACT_H: f32 = 40.;
const NAV_FOOT: f32 = 20.;
const NAV_GAP: f32 = 14.;
const NAME_WIDTH: f32 = 96.;
const COLOR_MIX: f32 = 0.55;
const ACTIVE_STROKE: f32 = 3.;
const ACTIVE_LENGTH: f32 = 18.;
const SEARCH_W: f32 = 432.;
const SEARCH_H: f32 = 40.;
const NEW_W: f32 = 116.;
const NEW_MARGIN: f32 = 32.;
const BAR_GAP: f32 = 32.;
const RAIL_RULE: Color = Color::rgb(0x2a3957);
const RAIL_BLUE: Color = Color::rgb(0x9facff);
const LIST_HEADING: f32 = 74.;
const LIST_BOTTOM: f32 = 12.;
const ROW_INSET: f32 = 12.;
const ROW_GAP: f32 = 5.;
const ROW_MIN: f32 = 71.;
const ROW_MAX: f32 = 82.;
const ROW_RADIUS: f32 = 12.;
const TILE_SIZE: f32 = 38.;
const ROW_TEXT_H: f32 = 24.;
const ROW_LABEL_H: f32 = 20.;
const ROW_STAR: f32 = 16.;
const SORT_W: f32 = 94.;
const PILL_W: f32 = 32.;
const PILL_H: f32 = 22.;
const THUMB: f32 = 3.;
const THUMB_MIN: f32 = 24.;
const ITEM_TINT: f32 = 0.105;

pub fn date_time(ms: u64, short: bool) -> String {
    const WINDOWS_EPOCH_MS: u64 = 11_644_473_600_000;
    const TICKS_PER_MS: u64 = 10_000;
    let ticks = ms.saturating_add(WINDOWS_EPOCH_MS).saturating_mul(TICKS_PER_MS);
    let ft = FILETIME { dwLowDateTime: ticks as u32, dwHighDateTime: (ticks >> u32::BITS) as u32 };
    let mut utc = SYSTEMTIME::default();
    let mut local = SYSTEMTIME::default();
    // SAFETY: valid pointers to distinct input and output time structures.
    if unsafe {
        FileTimeToSystemTime(&ft, &mut utc) == 0
            || SystemTimeToTzSpecificLocalTime(null(), &utc, &mut local) == 0
    } {
        return "—".into();
    }
    if short {
        format!("{:02}/{:02}", local.wMonth, local.wDay)
    } else {
        format!(
            "{:04}-{:02}-{:02}  {:02}:{:02}",
            local.wYear, local.wMonth, local.wDay, local.wHour, local.wMinute
        )
    }
}

impl View<'_> {
    pub fn workspace(&self) {
        let b = self.c.bounds();
        let compact = b.w < NARROW;
        let rail = if compact { RAIL_COMPACT } else { RAIL };
        let body = rect(rail, TOOLBAR, b.w - rail, b.h - TOOLBAR);
        self.sidebar(rail, compact);
        if self.app.page == Page::Settings {
            self.settings(body);
        } else {
            self.toolbar(rail);
            if self.app.vault().entries().is_empty()
                && self.app.filter == Filter::All
                && self.app.text(Field::Search).is_empty()
            {
                self.empty(body, true);
            } else {
                self.list(rect(rail, TOOLBAR, LIST, body.h));
                let detail = rect(rail + LIST, TOOLBAR, body.w - LIST, body.h);
                self.frame.borrow_mut().detail = detail;
                if self.app.filter == Filter::Sites && self.app.current_site().is_some() {
                    self.accounts(detail);
                } else if let Some(item) = self.app.selected.and_then(|id| self.app.vault().get(id)) {
                    self.detail(detail, item);
                } else {
                    self.empty(detail, false);
                }
            }
        }
        self.c.fill(rect(rail, TOOLBAR - HAIR, b.w - rail, HAIR), RULE);
    }

    fn toolbar(&self, rail: f32) {
        let right = self.c.bounds().right() - SYS_WIDTH;
        let add = rect(right - NEW_MARGIN - NEW_W, (TOOLBAR - SEARCH_H) * HALF, NEW_W, SEARCH_H);
        let x = rail + GUTTER;
        let input = rect(x, add.y, (add.x - BAR_GAP - x).min(SEARCH_W), SEARCH_H);
        self.input(Field::Search, input, "搜索键名、账号、网站或备注", Some(Icon::Search));
        let label = if self.app.filter == Filter::Sites { "添加网站" } else { "新建条目" };
        self.button(Action::New, add, label, Some(Icon::Plus), Style::Primary);
        self.c.fill(rect(right - PADDING, (TOOLBAR - GUTTER) * HALF, HAIR, GUTTER), RULE);
    }

    fn sidebar(&self, w: f32, compact: bool) {
        let c = self.c;
        let h = c.bounds().h;
        c.fade(rect(0., 0., w, h), NIGHT, Color::rgb(0x101a31));
        let logo_x = if compact { (w - HEADING) * HALF } else { LOGO_LEFT };
        icon::brand(c, logo_x, LOGO_Y, compact);
        let narrow = h < NAV_SHORT;
        let step = if narrow { COMPACT_STEP } else { NAV_STEP };
        let row_h = if narrow { COMPACT_H } else { NAV_H };
        let pad = if compact { COMPACT_PAD } else { RAIL_PAD };
        let area = |top| rect(pad, top, w - pad * BOTH, row_h);
        let group_y = if narrow { SHORT_GROUP_Y } else { NAV_GROUP_Y };
        let mut rows = vec![
            (Filter::All, Icon::Grid, WHITE, NAV_TOP),
            (Filter::Stars, Icon::Star, WHITE, NAV_TOP + step),
            (Filter::Sites, Icon::Globe, WHITE, NAV_TOP + BOTH * step),
        ];
        for (i, kind) in Kind::ALL.into_iter().enumerate() {
            let color = accent(kind).mix(WHITE, COLOR_MIX);
            rows.push((Filter::Group(kind), kind.into(), color, group_y + step * i as f32));
        }
        for (filter, icon, color, y) in rows {
            let count = self.app.vault().entries().iter().filter(|e| filter.accepts(e)).count();
            let action = Action::Filter(filter);
            let active = self.app.page == Page::Entries && self.app.filter == filter;
            let r = area(y);
            if active || self.hovered(action) {
                c.round(r, CORNER, if active { NAV_ACTIVE } else { NAV_HOVER });
            }
            if active {
                c.round(
                    rect(r.x, r.cy() - ACTIVE_LENGTH * HALF, ACTIVE_STROKE, ACTIVE_LENGTH),
                    ACTIVE_STROKE * HALF,
                    RAIL_BLUE,
                );
            }
            let fg = if active || self.hovered(action) { WHITE } else { NAV_TEXT };
            icon.draw(
                c,
                if compact { r.cx() } else { r.x + NAV_ICON_X },
                r.cy(),
                SYMBOL,
                if color == WHITE { fg } else { color },
            );
            if !compact {
                c.text(
                    filter.title(),
                    rect(r.x + NAV_LABEL_X, r.y, NAME_WIDTH, r.h),
                    if active { EMPHASIS } else { BODY },
                    fg,
                    Align::Left,
                );
                let count_box = rect(r.right() - NAV_COUNT_RIGHT - NAV_COUNT_W, r.y, NAV_COUNT_W, r.h);
                c.text(
                    &count.to_string(),
                    count_box,
                    COUNT,
                    if active { WHITE } else { NAV_SUB },
                    Align::Right,
                );
            }
            self.hit(action, r, if compact { filter.title() } else { "" });
        }

        if compact || narrow {
            c.fill(rect(GUTTER, group_y - NAV_GAP - TINY, w - GUTTER * BOTH, HAIR), RAIL_RULE);
        } else {
            c.text(
                "分类",
                rect(logo_x + TINY, NAV_SECTION_Y, NAME_WIDTH, GUTTER),
                SMALL,
                NAV_SUB,
                Align::Left,
            );
        }

        let last = h - NAV_FOOT - row_h;
        let settings_y = last - step;
        c.fill(rect(GUTTER, settings_y - NAV_GAP, w - GUTTER * BOTH, HAIR), RAIL_RULE);
        for (action, icon, text, y) in
            [(Action::Settings, Icon::Gear, "设置", settings_y), (Action::Lock, Icon::Lock, "锁定", last)]
        {
            let r = area(y);
            let active = action == Action::Settings && self.app.page == Page::Settings;
            if active || self.hovered(action) {
                c.round(r, CORNER, if active { NAV_ACTIVE } else { NAV_HOVER });
            }
            let fg = if active || self.hovered(action) { WHITE } else { NAV_TEXT };
            icon.draw(c, if compact { r.cx() } else { r.x + NAV_ICON_X }, r.cy(), SYMBOL, fg);
            if !compact {
                c.text(text, rect(r.x + NAV_LABEL_X, r.y, NAME_WIDTH, r.h), BODY, fg, Align::Left);
                if action == Action::Lock {
                    c.text("Ctrl L", r.inset(PADDING, 0.), KEYCAP, NAV_SUB, Align::Right);
                }
            }
            self.hit(action, r, if compact { text } else { "" });
        }
    }

    fn list(&self, b: Rect) {
        let c = self.c;
        c.fill(rect(b.right() - HAIR, b.y, HAIR, b.h), RULE);
        let header = rect(b.x + GUTTER, b.y, b.w - GUTTER * BOTH, LIST_HEADING);
        let sites = self.app.filter == Filter::Sites;
        let title = if sites { "登录网站" } else { self.app.filter.title() };
        let total = self.app.list_len();
        c.text(title, header, SUBHEAD, INK, Align::Left);
        let count_w = c.measure(&total.to_string(), COUNT).max(PILL_W - PADDING) + PADDING;
        let pill =
            rect(header.x + c.measure(title, SUBHEAD) + TIGHT, header.cy() - PILL_H * HALF, count_w, PILL_H);
        c.round(pill, PILL_H * HALF, FOG);
        c.text(&total.to_string(), pill, COUNT, MUTED, Align::Center);
        let sort =
            rect(header.right() - SORT_W + TIGHT, header.cy() - ICON_BUTTON * HALF, SORT_W, ICON_BUTTON);
        if self.hovered(Action::Sort) {
            c.round(sort, SMALL_CORNER, FOG);
        }
        let (icon, text) = match (self.app.alphabetical, sites) {
            (true, true) => (Icon::Alpha, "网站排序"),
            (true, _) => (Icon::Alpha, "键名排序"),
            (false, _) => (Icon::Sort, "最近更新"),
        };
        icon.draw(c, sort.x + PADDING, sort.cy(), INLINE, MUTED);
        c.text(text, sort.inset(TIGHT, 0.), SMALL, MUTED, Align::Right);
        self.hit(Action::Sort, sort, "切换排序方式");

        let body = rect(b.x, header.bottom(), b.w, b.h - header.h - LIST_BOTTOM);
        let capacity = (body.h / ROW_MIN).floor().max(1.) as usize;
        let step = (body.h / capacity as f32).min(ROW_MAX);
        let offset = self.app.list_offset.min(total.saturating_sub(capacity));
        self.frame.borrow_mut().list = body;
        self.frame.borrow_mut().list_capacity = capacity;
        for (n, index) in (offset..total).take(capacity).enumerate() {
            let r =
                rect(body.x + ROW_INSET, body.y + n as f32 * step, body.w - BOTH * ROW_INSET, step - ROW_GAP);
            if sites {
                let site = &self.app.sites[index];
                let action = Action::SelectSite(index);
                let active = self.app.site_index == index;
                let x = self.row_icon(r, action, active, Icon::Globe, BLUE);
                let text = rect(x, r.cy() - ROW_TEXT_H, r.right() - x - PADDING, ROW_TEXT_H);
                c.text(site.host(), text, LABEL, if active { DEEP_BLUE } else { INK }, Align::Left);
                let count = format!("{} 个账号", site.accounts.len());
                c.text(&count, text.offset(0., ROW_TEXT_H), SMALL, MUTED, Align::Left);
                self.hit(action, r, "");
            } else if let Some(e) = self.app.vault().get(self.app.results[index]) {
                self.row(r, e);
            }
        }
        if total > capacity {
            let size = (body.h * capacity as f32 / total as f32).max(THUMB_MIN);
            let y = body.y + (body.h - size) * offset as f32 / (total - capacity) as f32;
            c.round(rect(body.right() - THUMB - TINY, y, THUMB, size), THUMB * HALF, OUTLINE);
        }
        if total == 0 {
            c.text(
                if sites && self.app.text(Field::Search).is_empty() {
                    "暂无登录网站"
                } else if sites {
                    "没有匹配的网站"
                } else {
                    "没有符合条件的条目"
                },
                rect(body.x, body.y + GUTTER, body.w, HEADING),
                REGULAR,
                MUTED,
                Align::Center,
            );
        }
    }

    fn row_icon(&self, r: Rect, action: Action, active: bool, icon: Icon, accent: Color) -> f32 {
        let c = self.c;
        let bg = if active {
            WASH
        } else if self.hovered(action) {
            FOG
        } else {
            WHITE
        };
        c.round(r, ROW_RADIUS, bg);
        let tile = rect(r.x + PADDING, r.cy() - TILE_SIZE * HALF, TILE_SIZE, TILE_SIZE);
        c.round(tile, CORNER, if active { WHITE } else { WHITE.mix(accent, ITEM_TINT) });
        icon.at(c, tile, MEDIUM, accent);
        tile.right() + GAP
    }

    fn row(&self, r: Rect, e: &Entry) {
        let c = self.c;
        let active = self.app.selected == Some(e.id);
        let action = Action::Select(e.id);
        let x = self.row_icon(r, action, active, Icon::from(e.kind), accent(e.kind));
        let width = r.right() - x - PADDING;
        let name = rect(x, r.cy() - ROW_TEXT_H, width - if e.favorite { GUTTER } else { 0. }, ROW_TEXT_H);
        c.text(&e.key, name, LABEL, if active { DEEP_BLUE } else { INK }, Align::Left);
        if e.favorite {
            Icon::Star.draw(c, r.right() - GUTTER, name.cy(), ROW_STAR, AMBER);
        }
        let meta = rect(x, r.cy() + 1., width, ROW_LABEL_H);
        const DATE_AREA: f32 = 52.;
        let sub = rect(meta.x, meta.y, meta.w - DATE_AREA, meta.h);
        c.text(
            e.login.as_ref().map_or(e.kind.name(), |login| login.username()),
            sub,
            SMALL,
            MUTED,
            Align::Left,
        );
        c.text(&date_time(e.modified, true), meta, KEYCAP, MUTED, Align::Right);
        self.hit(action, r, "");
    }
}
