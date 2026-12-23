use super::{
    editor::Field,
    icon::{self, Icon},
    paint::*,
    state::*,
    theme::*,
    view::View,
};

const SPLIT: f32 = 0.414;
const MAX_PANEL: f32 = 680.;
const LOGO_X: f32 = 36.;
const LOGO_Y: f32 = 33.;
const FOOTER_W: f32 = 182.;
const FOOTER_H: f32 = 26.;
const FOOTER_GAP: f32 = 43.;
const FORM_W: f32 = 382.;
const SAFE_MARGIN: f32 = 48.;
const SETUP_H: f32 = 422.;
const LOGIN_H: f32 = 306.;
const HEAD_H: f32 = 46.;
const DESCRIPTION_Y: f32 = 55.;
const LABEL_Y: f32 = 117.;
const LABEL_H: f32 = 23.;
const INPUT_Y: f32 = 150.;
const REPEAT_GAP: f32 = 100.;
const SUBMIT_Y: f32 = 230.;
const SUBMIT_H: f32 = 49.;
const FORM_FIELD: f32 = 49.;
const NOTICE_Y: f32 = 296.;
const RESTORE_WIDTH: f32 = 170.;
const RESTORE_GAP: f32 = 60.;
const RESTORE_H: f32 = 34.;
const ARROW_X: f32 = 26.;
const DIVIDER: f32 = 12.;
const SMALL_STATUS: f32 = 3.;
const HINT_WIDTH: f32 = 194.;
const NOTICE_WIDTH: f32 = 228.;
const FOOTER_FONT: Font = Font::Body(13);
const BUTTON_FONT: Font = Font::Bold(16);

impl View<'_> {
    pub fn auth_width(&self) -> f32 {
        (self.c.bounds().w * SPLIT).min(MAX_PANEL).round()
    }

    pub fn auth(&self) {
        let c = self.c;
        let b = c.bounds();
        let split = self.auth_width();
        icon::brand(c, LOGO_X, LOGO_Y, false);
        let status = rect(split * HALF - FOOTER_W * HALF, b.h - FOOTER_GAP - FOOTER_H, FOOTER_W, FOOTER_H);
        let left = rect(status.x + PADDING, status.y, status.w * HALF - PADDING, status.h);
        let right = rect(status.cx(), status.y, status.w * HALF, status.h);
        c.disc(circle(left.x - TINY, left.cy(), SMALL_STATUS), MINT);
        c.text("仅存本机", left, FOOTER_FONT, NAV_TEXT, Align::Center);
        c.fill(rect(status.cx() + TIGHT, status.cy() - DIVIDER * HALF, HAIR, DIVIDER), NAV_ACTIVE);
        c.text("离线可用", right.offset(TINY, 0.), FOOTER_FONT, NAV_TEXT, Align::Center);

        let setup = self.app.page == Page::Create;
        let width = FORM_W.min(b.w - split - SAFE_MARGIN * BOTH);
        let cx = split + (b.w - split) * HALF;
        let x = (cx - width * HALF).round();
        let y = (b.cy() - if setup { SETUP_H } else { LOGIN_H } * HALF).round();
        let area = |dy, h| rect(x, y + dy, width, h);
        let (title, description) = if setup {
            ("创建密钥库", "设置一个主密码，保护你的密码、密钥和私密文本。")
        } else {
            ("解锁密钥库", "输入主密码，访问保存在本机的条目。")
        };
        c.text(title, area(0., HEAD_H), HERO, INK, Align::Left);
        c.text(description, area(DESCRIPTION_Y, FOOTER_H), REGULAR, MUTED, Align::Left);
        let label = area(LABEL_Y, LABEL_H);
        c.text("主密码", label, LABEL, INK, Align::Left);
        let caps = self.app.caps && self.app.field().is_some_and(Field::sensitive);
        let hint = rect(label.right() - HINT_WIDTH, label.y, HINT_WIDTH, label.h);
        if caps {
            c.text("大写锁定已开启", hint, SMALL, ALERT, Align::Right);
        } else if setup {
            c.text("至少 12 个字符", hint, SMALL, MUTED, Align::Right);
        }
        self.input(
            Field::Master,
            area(INPUT_Y, FORM_FIELD),
            if setup { "设置主密码" } else { "输入主密码" },
            Some(Icon::Lock),
        );
        if setup {
            c.text("确认主密码", label.offset(0., REPEAT_GAP), LABEL, INK, Align::Left);
            self.input(
                Field::Confirm,
                area(INPUT_Y + REPEAT_GAP, FORM_FIELD),
                "再次输入主密码",
                Some(Icon::Lock),
            );
        }
        let submit = area(SUBMIT_Y + if setup { REPEAT_GAP } else { 0. }, SUBMIT_H);
        let color = if self.pressed(Action::Submit) {
            DEEP_BLUE
        } else if self.hovered(Action::Submit) {
            BRIGHT_BLUE
        } else {
            BLUE
        };
        c.round(submit, CORNER, color);
        c.text(if setup { "创建密钥库" } else { "解锁" }, submit, BUTTON_FONT, WHITE, Align::Center);
        Icon::Arrow.draw(c, submit.right() - ARROW_X, submit.cy(), MEDIUM, WHITE);
        self.hit(Action::Submit, submit, "");
        if setup {
            let note = rect(cx - NOTICE_WIDTH * HALF, y + NOTICE_Y + REPEAT_GAP, NOTICE_WIDTH, FOOTER_H);
            Icon::Alert.draw(c, note.x + TIGHT, note.cy(), INLINE, MUTED);
            c.text("主密码无法找回，请妥善保管。", note.offset(GAP, 0.), SMALL, MUTED, Align::Center);
        }
        let restore = rect(cx - RESTORE_WIDTH * HALF, b.h - RESTORE_GAP, RESTORE_WIDTH, RESTORE_H);
        let color = if self.hovered(Action::Backups) { BLUE } else { MUTED };
        Icon::Restore.draw(c, restore.x + GUTTER, restore.cy(), INLINE, color);
        c.text("从本地备份恢复", restore.offset(TIGHT, 0.), SMALL, color, Align::Center);
        self.hit(Action::Backups, restore, "");
    }
}
