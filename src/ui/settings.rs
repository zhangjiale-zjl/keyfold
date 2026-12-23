use super::{
    icon::Icon,
    paint::*,
    state::*,
    theme::*,
    view::{ACTION_H, Style, View},
    workspace::TOOLBAR,
};
use crate::vault::{CLIPBOARD_SECONDS, IDLE_MINUTES};

const BAR_PAD: f32 = 28.;
const HEADING_W: f32 = 150.;
const BACK_WIDTH: f32 = 120.;
const CONTENT_W: f32 = 704.;
const SIDE_SAFE: f32 = 40.;
const HEADER_RATIO: f32 = 0.145;
const TOP: f32 = 94.;
const BOTTOM: f32 = 18.;
const ROW_MAX: f32 = 100.;
const ICON_BOX: f32 = 38.;
const LABEL_H: f32 = 23.;
const DESC_H: f32 = 21.;
const OPTIONS_W: f32 = 244.;
const SINGLE_W: f32 = 112.;
const SECTION_WIDTH: f32 = 340.;
const BACKUP_W: f32 = 108.;
const SYMBOL_PAD: f32 = 16.;
const QUIT_W: f32 = 142.;
const ACTION_W: f32 = 222.;

impl View<'_> {
    pub fn settings(&self, b: Rect) {
        let c = self.c;
        let app = self.app;
        c.text("设置", rect(b.x + BAR_PAD, 0., HEADING_W, TOOLBAR), TITLE, INK, Align::Left);
        self.button(
            Action::Cancel,
            rect(b.x + BACK_WIDTH + GAP, (TOOLBAR - ACTION_H) * HALF, BACK_WIDTH, ACTION_H),
            "返回条目",
            Some(Icon::Back),
            Style::Ghost,
        );
        let w = (b.w - SIDE_SAFE * BOTH).min(CONTENT_W);
        let left = b.cx() - w * HALF;
        let header_h = TOP.min((b.h - BOTTOM) * HEADER_RATIO);
        let top = b.y + header_h;
        let title = rect(left, b.y + (header_h - HEADING) * HALF, SECTION_WIDTH, HEADING);
        Icon::Shield.draw(c, title.x + GAP, title.cy(), LARGE, TEAL);
        c.text("本地密钥库", title.offset(HEADING, 0.), SUBHEAD, INK, Align::Left);
        let quit = rect(left + w - QUIT_W, title.cy() - ACTION_H * HALF, QUIT_W, ACTION_H);
        self.button(Action::Quit, quit, "退出 Keyfold", Some(Icon::Exit), Style::Secondary);
        let count = app.vault().clients().len();
        let link = if count == 0 {
            "在 Chrome 或 Edge 扩展中发起配对。".to_owned()
        } else {
            format!("已授权 {count} 个浏览器配置，仅限绑定网站。")
        };
        let rows = [
            (Icon::Clock, "自动锁定", "无操作时锁定，最小化时立即锁定。"),
            (Icon::Copy, "清理剪贴板", "仅清除由 Keyfold 复制且未被替换的内容。"),
            (Icon::EyeOff, "防窥屏与防截屏", "开启后，远程画面和录屏可能看不到窗口。"),
            (Icon::Tray, "关闭后在后台运行", "关闭窗口后驻留托盘，仍按空闲时间锁库。"),
            (Icon::Shield, "网页登录", link.as_str()),
            (Icon::Lock, "主密码", "更改后浏览器需重新配对，旧备份仍用原密码。"),
            (Icon::Backup, "加密备份", "将密钥库快照保存在本机。"),
            (Icon::Grid, "键盘快捷键", "快速搜索、复制、编辑和锁定。"),
        ];
        let step = ((b.h - header_h - BOTTOM) / rows.len() as f32).min(ROW_MAX);
        for (i, (icon, label, desc)) in rows.into_iter().enumerate() {
            let row = rect(left, top + i as f32 * step, w, step);
            c.fill(rect(left, row.y, w, HAIR), RULE);
            let tile = rect(row.x, row.cy() - ICON_BOX * HALF, ICON_BOX, ICON_BOX);
            c.round(tile, CORNER, FOG);
            icon.at(c, tile, MEDIUM, TEXT);
            let tx = tile.right() + SYMBOL_PAD;
            let tw = row.right() - OPTIONS_W - PADDING - tx;
            c.text(label, rect(tx, row.cy() - LABEL_H, tw, LABEL_H), EMPHASIS, INK, Align::Left);
            c.text(desc, rect(tx, row.cy(), tw, DESC_H), SMALL, MUTED, Align::Left);
            let options = rect(row.right() - OPTIONS_W, row.cy() - ACTION_H * HALF, OPTIONS_W, ACTION_H);
            let single = rect(row.right() - SINGLE_W, options.y, SINGLE_W, ACTION_H);
            match icon {
                Icon::Clock => {
                    let items = IDLE_MINUTES.map(|m| (Action::Idle(m), format!("{m} 分")));
                    self.segments(
                        options,
                        &items.each_ref().map(|(a, t)| (*a, t.as_str())),
                        Action::Idle(app.vault().settings().idle_minutes),
                    );
                }
                Icon::Copy => {
                    let items = CLIPBOARD_SECONDS.map(|s| (Action::Clipboard(s), format!("{s} 秒")));
                    self.segments(
                        options,
                        &items.each_ref().map(|(a, t)| (*a, t.as_str())),
                        Action::Clipboard(app.vault().settings().clipboard_seconds),
                    );
                }
                Icon::Lock => self.button(Action::Password, single, "更改密码", None, Style::Secondary),
                Icon::EyeOff => self.setting_switch(single, Action::ToggleProtection, app.screen_protected()),
                Icon::Tray => self.setting_switch(single, Action::ToggleBackground, app.runs_in_background()),
                Icon::Shield if count == 0 => {
                    self.button(Action::BrowserHelp, single, "如何连接", None, Style::Secondary);
                }
                Icon::Shield => {
                    let help = rect(row.right() - ACTION_W, options.y, BACKUP_W, ACTION_H);
                    self.button(Action::BrowserHelp, help, "如何连接", None, Style::Ghost);
                    self.button(Action::RevokeBrowsers, single, "撤销连接", None, Style::Secondary);
                }
                Icon::Backup => {
                    let list = rect(row.right() - ACTION_W, options.y, BACKUP_W, ACTION_H);
                    self.button(Action::Backups, list, "备份列表", None, Style::Ghost);
                    self.button(Action::CreateBackup, single, "立即备份", None, Style::Secondary);
                }
                _ => self.button(Action::Shortcuts, single, "查看快捷键", None, Style::Secondary),
            }
        }
    }

    fn setting_switch(&self, area: Rect, action: Action, active: bool) {
        const TRACK_W: f32 = 44.;
        const TRACK_H: f32 = 24.;
        const KNOB_R: f32 = 9.;
        const OFF: Color = Color::rgb(0xa3aec4);
        let track = rect(area.right() - TRACK_W, area.cy() - TRACK_H * HALF, TRACK_W, TRACK_H);
        let text = rect(area.x, area.y, area.w - TRACK_W - GAP, area.h);
        let color = match (active, self.hovered(action)) {
            (true, true) => DEEP_BLUE,
            (true, false) => BLUE,
            (false, true) => MUTED,
            (false, false) => OFF,
        };
        let inset = TRACK_H * HALF;
        let center = if active { track.right() - inset } else { track.x + inset };
        self.c.text(
            if active { "已开启" } else { "已关闭" },
            text,
            LABEL,
            if active { DEEP_BLUE } else { MUTED },
            Align::Right,
        );
        self.c.round(track, inset, color);
        self.c.disc(circle(center, track.cy(), KNOB_R), WHITE);
        self.hit(action, area, "");
    }
}
