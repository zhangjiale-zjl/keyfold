use super::{
    editor::Field,
    icon::Icon,
    paint::*,
    state::*,
    theme::*,
    view::{ACTION_H, Style, View},
    workspace::date_time,
};
use crate::vault::Kind;

const DIALOG_W: f32 = 504.;
const EDIT_W: f32 = 562.;
const EDIT_H: f32 = 586.;
const LOGIN_W: f32 = 632.;
const PAIR_H: f32 = 312.;
const CONFIRM_H: f32 = 228.;
const BACKUPS_H: f32 = 504.;
const BACKUPS_W: f32 = 580.;
const PASSWORD_H: f32 = 492.;
const RESTORE_H: f32 = 340.;
const HELP_H: f32 = 472.;
const MARGIN: f32 = 20.;
const PAD: f32 = 30.;
const RADIUS: f32 = 20.;
const TITLE_Y: f32 = 24.;
const CLOSE_PAD: f32 = 18.;
const BACKDROP: Color = Color::rgb(0x0b1431);
const BACKDROP_ALPHA: u8 = 92;
const SHADOWS: usize = 7;
const SHADOW_ALPHA: u8 = 4;
const SHADOW_OFFSET: f32 = 2.5;
const FOOTER: f32 = 26.;
const SAVE_W: f32 = 112.;
const CANCEL_W: f32 = 90.;
const HEADER_Y: f32 = 76.;
const LABEL_H: f32 = 24.;
const FIELD_GAP: f32 = 30.;
const CONTROL_H: f32 = 44.;

impl View<'_> {
    pub fn dialog(&self) {
        let c = self.c;
        let b = c.bounds();
        let app = self.app;
        let (width, height, title) = match app.dialog {
            Dialog::Edit => (
                if app.draft_kind() == Kind::Password && b.w >= super::view::NARROW {
                    LOGIN_W
                } else {
                    EDIT_W
                },
                EDIT_H,
                if app.adding_account() {
                    "添加网站账号"
                } else if app.editing() {
                    "编辑条目"
                } else {
                    "新建条目"
                },
            ),
            Dialog::Pair => (DIALOG_W, PAIR_H, "允许浏览器连接？"),
            Dialog::Protection => (DIALOG_W, CONFIRM_H, "保留防截屏设置？"),
            Dialog::BrowserHelp => (EDIT_W, HELP_H, "连接网页登录助手"),
            Dialog::Revoke => (DIALOG_W, CONFIRM_H, "撤销所有浏览器连接？"),
            Dialog::Delete => (
                DIALOG_W,
                CONFIRM_H,
                if app.filter == Filter::Sites {
                    "从密钥库删除这个账号？"
                } else {
                    "删除这条记录？"
                },
            ),
            Dialog::Replace => (DIALOG_W, CONFIRM_H, "生成新密码？"),
            Dialog::Discard => (DIALOG_W, CONFIRM_H, "放弃未保存的修改？"),
            Dialog::Change => (DIALOG_W, PASSWORD_H, "更改主密码"),
            Dialog::Backups => (BACKUPS_W, BACKUPS_H, "本地备份"),
            Dialog::Restore => (DIALOG_W, RESTORE_H, "恢复密钥库"),
            Dialog::Shortcuts => (DIALOG_W, HELP_H, "键盘快捷键"),
            Dialog::None => return,
        };
        let height = height.min(b.h - MARGIN * BOTH);
        let r = rect((b.cx() - width * HALF).round(), (b.cy() - height * HALF).round(), width, height);
        c.fill(b, BACKDROP.alpha(BACKDROP_ALPHA));
        for n in 1..=SHADOWS {
            let d = n as f32 * SHADOW_OFFSET;
            c.round(r.inset(-d, -d).offset(0., d), RADIUS + d, BACKDROP.alpha(SHADOW_ALPHA));
        }
        c.round(r, RADIUS, WHITE);
        let content = r.inset(PAD, 0.);
        c.text(
            title,
            rect(content.x, r.y + TITLE_Y, content.w - ICON_BUTTON, HEADING),
            TITLE,
            INK,
            Align::Left,
        );
        let close = rect(r.right() - CLOSE_PAD - ICON_BUTTON, r.y + CLOSE_PAD, ICON_BUTTON, ICON_BUTTON);
        self.icon_button(Action::Cancel, close, Icon::Cross, MUTED, "关闭");
        match app.dialog {
            Dialog::Edit => self.edit_form(content),
            Dialog::Change => self.change_form(content),
            Dialog::Backups => self.backups(content),
            Dialog::Restore => self.restore_form(content),
            Dialog::Shortcuts => self.shortcuts(content),
            Dialog::BrowserHelp => self.browser_help(content),
            Dialog::Pair => self.pairing(content),
            _ => self.confirm(content),
        }
    }

    fn browser_help(&self, r: Rect) {
        const STEPS: &[(&str, &str)] = &[
            (
                "加载本地扩展",
                "在 Chrome 或 Edge 的扩展管理页打开开发者模式，选择「加载已解压的扩展」，粘贴下方按钮复制的目录。",
            ),
            (
                "核对连接码",
                "在工具栏点击 Keyfold，选择「连接 Keyfold」。核对两端的连接码，确认一致后在这里允许连接。",
            ),
            (
                "添加网站账号",
                "在「网站账号」中添加登录页的 HTTPS 网址和账号。选中已有网站，点「添加账号」可继续添加。",
            ),
            (
                "在登录页启用",
                "打开网站，在扩展中点「为此网站启用」并授权。点击登录框，选中账号后填充，再自行提交。",
            ),
        ];
        const ROW_H: f32 = 80.;
        const NUMBER_W: f32 = 30.;
        const DESC_H: f32 = 46.;
        const COPY_W: f32 = 164.;
        for (index, (title, hint)) in STEPS.iter().enumerate() {
            let top = r.y + HEADER_Y + index as f32 * ROW_H;
            let number = rect(r.x, top, NUMBER_W, NUMBER_W);
            self.c.round(number, CORNER, WASH);
            self.c.text(&(index + 1).to_string(), number, EMPHASIS, DEEP_BLUE, Align::Center);
            let label = rect(number.right() + PADDING, top, r.w - NUMBER_W - PADDING, LABEL_H);
            self.c.text(title, label, EMPHASIS, INK, Align::Left);
            self.c.text(hint, rect(label.x, label.bottom(), label.w, DESC_H), REGULAR, MUTED, Align::Wrap);
        }
        let y = r.bottom() - FOOTER - BUTTON_HEIGHT;
        let copy = rect(r.x, y, COPY_W, BUTTON_HEIGHT);
        let done = rect(r.right() - CANCEL_W, y, CANCEL_W, BUTTON_HEIGHT);
        self.button(Action::CopyExtension, copy, "复制扩展目录", Some(Icon::Copy), Style::Secondary);
        self.button(Action::Submit, done, "知道了", None, Style::Primary);
    }

    fn pairing(&self, r: Rect) {
        const INFO_H: f32 = 50.;
        const SEAL_H: f32 = 66.;
        const SEAL_FONT: Font = Font::Mono(27);
        const SEAL_TOP: f32 = 128.;
        const NOTE_Y: f32 = 202.;
        let info = rect(r.x, r.y + HEADER_Y, r.w, INFO_H);
        self.c.text(
            "请核对浏览器扩展显示的连接码。只在你刚刚主动发起连接且两端号码相同时允许。",
            info,
            REGULAR,
            TEXT,
            Align::Wrap,
        );
        let code = self.app.pairing_code().unwrap_or_default();
        let seal = rect(r.x, r.y + SEAL_TOP, r.w, SEAL_H);
        self.c.round(seal, CORNER, WASH);
        self.c.text(&code, seal, SEAL_FONT, DEEP_BLUE, Align::Center);
        self.c.text(
            "请求 60 秒内有效。可在「设置 → 网页登录」撤销。",
            rect(r.x, r.y + NOTE_Y, r.w, GUTTER),
            SMALL,
            MUTED,
            Align::Center,
        );
        self.footer(r, "允许连接", Style::Primary);
    }

    fn footer(&self, r: Rect, label: &str, style: Style) {
        let y = r.bottom() - FOOTER - BUTTON_HEIGHT;
        let save = rect(r.right() - SAVE_W, y, SAVE_W, BUTTON_HEIGHT);
        let cancel = rect(save.x - CANCEL_W - GAP, y, CANCEL_W, BUTTON_HEIGHT);
        self.button(Action::Cancel, cancel, "取消", None, Style::Secondary);
        self.button(Action::Submit, save, label, None, style);
    }

    fn edit_form(&self, r: Rect) {
        const KIND_H: f32 = 40.;
        const NAME_GAP: f32 = 19.;
        const LABEL_GAP: f32 = 18.;
        const GENERATE_W: f32 = 112.;
        const GENERATE_H: f32 = 30.;
        const VALUE_H: f32 = 116.;
        const NOTE_H: f32 = 73.;
        const MIN_NOTE: f32 = 44.;
        const MIN_VALUE: f32 = 68.;
        const VALUE_SHRINK: f32 = 0.55;
        const NOTE_HINT_W: f32 = 148.;
        const FAVORITE_W: f32 = 114.;
        const WEB_GAP: f32 = 11.;
        const WEB_FIELD_GAP: f32 = 27.;
        const WEB_HEIGHT: f32 = 41.;
        const WEB_VALUE_H: f32 = 86.;
        const WEB_MIN_VALUE: f32 = 46.;
        const WEB_NOTE_H: f32 = 66.;
        const USER_WIDTH: f32 = 212.;
        const VALUE_RATIO: f32 = 0.62;
        let c = self.c;
        let app = self.app;
        let web = app.draft_kind() == Kind::Password;
        let shrink = (EDIT_H - r.h).max(0.);
        let label = |y| rect(r.x, y, r.w, LABEL_H);
        let field = |y, h| rect(r.x, y + if web { WEB_FIELD_GAP } else { FIELD_GAP }, r.w, h);
        let kind = rect(r.x, r.y + HEADER_Y, r.w, KIND_H);
        let account = app.adding_account();
        if account {
            c.round(kind, CORNER, WASH);
            Icon::Globe.draw(c, kind.x + MEDIUM, kind.cy(), SYMBOL, BLUE);
            c.text(
                "每个账号单独保存。登录时，选择要填入的账号。",
                kind.inset(CONTROL_H, 0.),
                REGULAR,
                DEEP_BLUE,
                Align::Left,
            );
        } else {
            self.segments(
                kind,
                &Kind::ALL.map(|k| (Action::ChooseKind(k), k.name())),
                Action::ChooseKind(app.draft_kind()),
            );
        }
        let first = label(kind.bottom() + if web { WEB_GAP } else { NAME_GAP });
        let top_input = field(first.y, if web { WEB_HEIGHT } else { CONTROL_H });
        if account {
            c.text("登录网站", first, LABEL, INK, Align::Left);
            c.text("多个网址用空格分隔", first, SMALL, MUTED, Align::Right);
            self.input(Field::Websites, top_input, "https://login.example.com", None);
        } else {
            c.text("键名", first, LABEL, INK, Align::Left);
            c.text("唯一，区分大小写", first, SMALL, MUTED, Align::Right);
            let placeholder = if web { "例如  工作邮箱" } else { "例如  workspace.api_key" };
            self.input(Field::Name, top_input, placeholder, None);
        }
        let value_y = if web {
            let top = top_input.bottom() + WEB_GAP;
            let width = if account { (r.w - PADDING) * HALF } else { USER_WIDTH };
            let user = rect(r.x, top, width, LABEL_H);
            let right = rect(user.right() + PADDING, top, r.w - width - PADDING, LABEL_H);
            c.text("登录账号", user, LABEL, INK, Align::Left);
            let row = |label: Rect| rect(label.x, top + WEB_FIELD_GAP, label.w, WEB_HEIGHT);
            self.input(Field::Username, row(user), "用户名或邮箱", None);
            if account {
                c.text("显示名称（键名）", right, LABEL, INK, Align::Left);
                c.text("选填", right, CAPTION, MUTED, Align::Right);
                self.input(Field::Name, row(right), "留空时根据网站和账号生成", None);
            } else {
                c.text("登录网站", right, LABEL, INK, Align::Left);
                c.text("选填 · 多个网址用空格分隔", right, CAPTION, MUTED, Align::Right);
                self.input(Field::Websites, row(right), "https://login.example.com", None);
            }
            row(user).bottom() + WEB_GAP
        } else {
            top_input.bottom() + LABEL_GAP
        };
        let value_label = label(value_y);
        c.text(if web { "密码" } else { "值" }, value_label, LABEL, INK, Align::Left);
        let generate = rect(
            r.right() - GENERATE_W + TIGHT,
            value_label.cy() - GENERATE_H * HALF,
            GENERATE_W,
            GENERATE_H,
        );
        self.button(Action::Generate, generate, "生成密码", Some(Icon::Shuffle), Style::Ghost);
        let value_h = if web {
            (WEB_VALUE_H - shrink * VALUE_RATIO).max(WEB_MIN_VALUE)
        } else {
            (VALUE_H - shrink * VALUE_SHRINK).max(MIN_VALUE)
        };
        let value = field(value_label.y, value_h);
        self.input(
            Field::Value,
            value,
            if web { "输入、粘贴或生成密码" } else { "输入或粘贴内容，支持多行" },
            None,
        );
        let note_label = label(value.bottom() + if web { WEB_GAP } else { LABEL_GAP });
        c.text("备注", note_label, LABEL, INK, Align::Left);
        let hint = rect(note_label.right() - NOTE_HINT_W, note_label.y, NOTE_HINT_W, LABEL_H);
        c.text("选填", hint, SMALL, MUTED, Align::Right);
        let note_h = if web {
            (WEB_NOTE_H - shrink * (1. - VALUE_RATIO)).max(MIN_NOTE)
        } else {
            (NOTE_H - shrink * (1. - VALUE_SHRINK)).max(MIN_NOTE)
        };
        let note = field(note_label.y, note_h);
        self.input(Field::Note, note, "用途、账号或环境。备注在解锁后可见，可搜索。", None);
        let star = rect(r.x, r.bottom() - FOOTER - BUTTON_HEIGHT, FAVORITE_W, BUTTON_HEIGHT);
        let (color, text) = if app.draft_starred() { (AMBER, "已收藏") } else { (MUTED, "加入收藏") };
        Icon::Star.draw(c, star.x + GAP, star.cy(), SYMBOL, color);
        c.text(
            text,
            star.offset(FIELD_GAP, 0.),
            REGULAR,
            if self.hovered(Action::Favorite) { BLUE } else { TEXT },
            Align::Left,
        );
        self.hit(Action::Favorite, star, "");
        let warning = rect(star.right(), star.y, r.w - FAVORITE_W - SAVE_W - CANCEL_W - GAP * BOTH, star.h);
        let warning_text =
            if !web && (!app.text(Field::Username).is_empty() || !app.text(Field::Websites).is_empty()) {
                "保存后移除网站绑定"
            } else {
                "锁定会清除草稿"
            };
        c.text(warning_text, warning, CAPTION, MUTED, Align::Center);
        self.footer(
            r,
            if account {
                "保存账号"
            } else if app.editing() {
                "保存修改"
            } else {
                "保存条目"
            },
            Style::Primary,
        );
    }

    fn confirm(&self, r: Rect) {
        const DESC_H: f32 = 36.;
        let c = self.c;
        let countdown;
        let account;
        let (info, description, submit, style) = match self.app.dialog {
            Dialog::Protection => {
                countdown =
                    format!("未确认将在 {} 秒后自动关闭。按 Esc 可立即取消。", self.app.preview_seconds);
                (
                    "请确认仍能看见窗口。远控和录屏软件可能看不到它。",
                    countdown.as_str(),
                    "保留开启",
                    Style::Primary,
                )
            }
            Dialog::Revoke => (
                "所有已连接的浏览器都将停止获取登录候选。",
                "密钥库中的条目保留。需要时可重新配对。",
                "确认撤销",
                Style::Danger,
            ),
            Dialog::Delete if self.app.filter == Filter::Sites => {
                let entry = self.app.selected.and_then(|id| self.app.vault().get(id));
                let login = entry.and_then(|e| e.login.as_ref());
                let warning = if login.is_some_and(|l| l.origins().len() > 1) {
                    "此账号的所有网站绑定将一起删除。其他账号保留。"
                } else {
                    "只删除此账号和它的密码，其他账号保留。"
                };
                account = zeroize::Zeroizing::new(format!(
                    "{}  ·  {}",
                    login.map_or("", |l| l.username()),
                    entry.map_or("", |e| e.key.as_str())
                ));
                (account.as_str(), warning, "确认删除", Style::Danger)
            }
            Dialog::Delete => (
                self.app.selected.and_then(|id| self.app.vault().get(id)).map_or("", |e| e.key.as_str()),
                "删除后只能从已有的加密备份恢复。",
                "确认删除",
                Style::Danger,
            ),
            Dialog::Replace => {
                ("当前输入的值将被替换。", "保存条目后，新密码才会写入密钥库。", "生成并替换", Style::Primary)
            }
            _ => ("草稿只在当前窗口保留。", "放弃后，已保存的条目保持不变。", "放弃修改", Style::Danger),
        };
        let area = rect(r.x, r.y + HEADER_Y, r.w, DESC_H);
        c.text(info, area, BODY, TEXT, Align::Left);
        c.text(description, area.offset(0., HEADING), REGULAR, MUTED, Align::Left);
        self.footer(r, submit, style);
    }

    fn change_form(&self, r: Rect) {
        const STEP: f32 = 92.;
        const NOTE_TOP: f32 = 359.;
        let c = self.c;
        for (i, (field, label, hint)) in [
            (Field::Current, "当前主密码", "输入当前主密码"),
            (Field::Master, "新主密码", "至少 12 个字符"),
            (Field::Confirm, "确认新主密码", "再次输入新主密码"),
        ]
        .into_iter()
        .enumerate()
        {
            let y = r.y + HEADER_Y + i as f32 * STEP;
            c.text(label, rect(r.x, y, r.w, LABEL_H), LABEL, INK, Align::Left);
            self.input(field, rect(r.x, y + FIELD_GAP, r.w, CONTROL_H), hint, Some(Icon::Lock));
        }
        c.text(
            "旧备份仍使用原密码。更改密码后，请及时创建新备份。",
            rect(r.x, r.y + NOTE_TOP, r.w, CONTROL_H),
            SMALL,
            MUTED,
            Align::Wrap,
        );
        self.footer(r, "更新密码", Style::Primary);
    }

    fn backups(&self, r: Rect) {
        const TOP: f32 = 142.;
        const PATH_H: f32 = 38.;
        const EMPTY_H: f32 = 104.;
        const ROW: f32 = 64.;
        const SIZE_W: f32 = 88.;
        const TEXT_GAP: f32 = 40.;
        const ACTION_TOP: f32 = 45.;
        const PATH_TOP: f32 = 90.;
        const KB: f32 = 1024.;
        const COUNTER_W: f32 = 128.;
        const RELOAD_W: f32 = 100.;
        const LABEL_W: f32 = 258.;
        let c = self.c;
        let folder = self.app.vault().directory().join(crate::vault::BACKUPS);
        let path = rect(r.x, r.y + PATH_TOP, r.w, PATH_H);
        c.text(
            "把 .kfb 文件放入下方目录，刷新后即可恢复。",
            rect(r.x, r.y + ACTION_TOP + PADDING, r.w, GUTTER),
            SMALL,
            MUTED,
            Align::Left,
        );
        c.round(path, SMALL_CORNER, FOG);
        Icon::Folder.draw(c, path.x + MEDIUM, path.cy(), SYMBOL, MUTED);
        c.text(&folder.to_string_lossy(), path.inset(TEXT_GAP, 0.), SMALL, TEXT, Align::Left);
        let copy =
            rect(path.right() - ICON_BUTTON - TINY, path.cy() - ICON_BUTTON * HALF, ICON_BUTTON, ICON_BUTTON);
        self.icon_button(Action::CopyDirectory, copy, Icon::Copy, MUTED, "复制备份目录");
        let bottom = r.bottom() - FOOTER - ACTION_H;
        let available = bottom - GAP - r.y - TOP;
        let capacity = (available / ROW).floor().max(1.) as usize;
        let total = self.app.backups.len();
        let offset = self.app.backup_offset.min(total.saturating_sub(capacity));
        self.frame.borrow_mut().backup_capacity = capacity;
        if total == 0 {
            let empty =
                rect(r.cx() - LABEL_W * HALF, r.y + TOP + (available - EMPTY_H) * HALF, LABEL_W, EMPTY_H);
            Icon::Backup.draw(c, empty.cx(), empty.y + GUTTER, HEADING, SUBTLE);
            c.text("此目录还没有加密备份", empty.offset(0., GUTTER), REGULAR, MUTED, Align::Center);
        }
        for (i, file) in self.app.backups.iter().enumerate().skip(offset).take(capacity) {
            let action = Action::BackupAt(i);
            let row = rect(r.x, r.y + TOP + (i - offset) as f32 * ROW, r.w, ROW);
            if self.hovered(action) {
                c.round(row, CORNER, WASH);
            }
            Icon::File.draw(c, row.x + MEDIUM, row.cy(), MEDIUM, BLUE);
            let label =
                rect(row.x + TEXT_GAP, row.cy() - LABEL_H, row.w - TEXT_GAP - SIZE_W - GUTTER, LABEL_H);
            c.text(file.name(), label, LABEL, TEXT, Align::Left);
            c.text(&date_time(file.modified, false), label.offset(0., LABEL_H), SMALL, MUTED, Align::Left);
            let size = format!("{:.1} KiB", file.bytes as f32 / KB);
            c.text(
                &size,
                rect(row.right() - SIZE_W - HEADING, row.y, SIZE_W, row.h),
                KEYCAP,
                MUTED,
                Align::Right,
            );
            Icon::Right.draw(c, row.right() - PADDING, row.cy(), INLINE, MUTED);
            c.fill(rect(row.x, row.bottom() - HAIR, row.w, HAIR), RULE);
            self.hit(action, row, "选择备份");
        }
        let refresh = rect(r.x, bottom, RELOAD_W, ACTION_H);
        self.button(Action::Refresh, refresh, "刷新", Some(Icon::Restore), Style::Secondary);
        if total > capacity {
            let next = rect(r.right() - ICON_BUTTON, bottom, ICON_BUTTON, ACTION_H);
            let prev = next.offset(-ICON_BUTTON - COUNTER_W, 0.);
            self.icon_button(Action::Scroll(-(capacity as i32)), prev, Icon::Back, MUTED, "上一页");
            self.icon_button(Action::Scroll(capacity as i32), next, Icon::Right, MUTED, "下一页");
            let num = format!("{} – {} / {total}", offset + 1, offset + capacity);
            c.text(&num, rect(prev.right(), bottom, COUNTER_W, ACTION_H), SMALL, TEXT, Align::Center);
        }
    }

    fn restore_form(&self, r: Rect) {
        const DESC_Y: f32 = 118.;
        const DESC_H: f32 = 52.;
        const PASSWORD_Y: f32 = 178.;
        let c = self.c;
        let Some(file) = self.app.backups.get(self.app.backup_index) else {
            return;
        };
        c.text(file.name(), rect(r.x, r.y + HEADER_Y, r.w, HEADING), EMPHASIS, TEXT, Align::Left);
        c.text(
            "恢复会替换当前密钥库。如已有库，应用会先保存一份加密副本。请使用创建此备份时的主密码。",
            rect(r.x, r.y + DESC_Y, r.w, DESC_H),
            REGULAR,
            MUTED,
            Align::Wrap,
        );
        let label = rect(r.x, r.y + PASSWORD_Y, r.w, LABEL_H);
        c.text("备份主密码", label, LABEL, INK, Align::Left);
        self.input(
            Field::Master,
            rect(r.x, label.y + FIELD_GAP, r.w, CONTROL_H),
            "输入备份主密码",
            Some(Icon::Lock),
        );
        self.footer(r, "确认恢复", Style::Primary);
    }

    fn shortcuts(&self, r: Rect) {
        const KEYS: &[(&str, &str)] = &[
            ("搜索键名、账号、网站或备注", "Ctrl K"),
            ("新建条目", "Ctrl N"),
            ("切换条目", "↑  ↓"),
            ("复制选中条目的值", "Ctrl C"),
            ("编辑所选条目", "Ctrl E"),
            ("保存表单", "Ctrl Enter"),
            ("锁定密钥库", "Ctrl L"),
            ("完全退出 Keyfold", "Ctrl Q"),
            ("取消或返回", "Esc"),
            ("查看快捷键", "F1"),
        ];
        const STEP: f32 = 37.;
        const KEY_W: f32 = 98.;
        const CAP_H: f32 = 25.;
        for (i, (name, key)) in KEYS.iter().enumerate() {
            let area = rect(r.x, r.y + HEADER_Y + i as f32 * STEP, r.w, STEP);
            self.c.text(name, area, BODY, TEXT, Align::Left);
            self.keycap(rect(area.right() - KEY_W, area.cy() - CAP_H * HALF, KEY_W, CAP_H), key);
        }
    }
}
