use keyfold::ui::{art, icon, paint::*};
use std::fs::{self, File};
use std::io::BufWriter;
use std::path::Path;
const PIXEL_BYTES: usize = 4;
const PLATE_W: i32 = 436;
const PLATE_H: i32 = 680;
const LOGO_X: f32 = 38.;
const LOGO_Y: f32 = 36.;

fn screenshot(c: &Canvas, name: &str) {
    let output = Path::new(env!("CARGO_MANIFEST_DIR")).join("output").join("screens");
    fs::create_dir_all(&output).unwrap();
    let file = File::create(output.join(format!("{name}.png"))).unwrap();
    let mut enc = png::Encoder::new(BufWriter::new(file), c.width as u32, c.height as u32);
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    let data: Vec<u8> = c
        .snapshot_bgra()
        .chunks_exact(PIXEL_BYTES)
        .flat_map(|p| {
            let &[b, g, r, _] = p else { unreachable!() };
            [r, g, b]
        })
        .collect();
    enc.write_header().unwrap().write_image_data(&data).unwrap();
}

#[test]
fn engraving() {
    let _runtime = Graphics::start().unwrap();
    let canvas = Canvas::new(PLATE_W, PLATE_H, 1.).unwrap();
    art::plate(&canvas);
    icon::brand(&canvas, LOGO_X, LOGO_Y, false);
    screenshot(&canvas, "dial");
}

mod accounts;
#[path = "../fixtures/mod.rs"]
mod fixtures;
use fixtures::*;
use keyfold::ui::{
    editor::Field,
    state::{Action, App, Dialog, PROTECTION_PREVIEW_MS, Page},
    view::{DEFAULT_HEIGHT, DEFAULT_WIDTH, Frame, MIN_HEIGHT, MIN_WIDTH, Renderer},
};
use keyfold::vault::Kind;

const CLOCK: u64 = 500;
const SCALED: f32 = 1.5;
const EXAMPLES: &[(&str, Kind, &str, bool)] = &[
    ("家用路由器", Kind::Password, "家庭网络 · 管理账号", false),
    ("recovery_codes", Kind::Text, "离线备用恢复码", false),
    ("gitlab.access_token", Kind::Token, "代码仓库 · 只读", true),
    ("PostgreSQL / 本地", Kind::Password, "本地开发数据库", false),
    ("Cloudflare DNS", Kind::Token, "DNS 记录维护", false),
    ("Figma · 个人", Kind::Password, "个人账号", false),
    ("staging.api_key", Kind::ApiKey, "预发布环境", false),
    ("workspace.api_key", Kind::ApiKey, "开发环境 · 个人工作区\n仅供本地调试使用。", true),
];

fn sample(app: &mut App) {
    for &(key, kind, note, fav) in EXAMPLES {
        app.act(Action::New, CLOCK);
        app.act(Action::ChooseKind(kind), CLOCK);
        if fav {
            app.act(Action::Favorite, CLOCK);
        }
        for (field, text) in [(Field::Name, key), (Field::Note, note), (Field::Value, VALUE)] {
            app.focus_field(field);
            app.insert(text, CLOCK);
        }
        app.act(Action::Submit, CLOCK);
        assert_eq!(app.dialog, Dialog::None);
    }
    app.toast = None;
}

fn render(renderer: &mut Renderer, canvas: &Canvas, app: &mut App, name: &str) -> Frame {
    let frame = renderer.draw(canvas, app);
    let bounds = canvas.bounds();
    for hit in &frame.hits {
        assert!(
            hit.area.x >= 0.
                && hit.area.y >= 0.
                && hit.area.right() <= bounds.right() + 1.
                && hit.area.bottom() <= bounds.bottom() + 1.,
            "{name} {hit:?}"
        );
        let at = frame.at((hit.area.cx(), hit.area.cy()));
        assert_eq!(at, Some(hit.action), "{name} {hit:?} hidden");
    }
    screenshot(canvas, name);
    frame
}

#[test]
fn screens() {
    let _runtime = Graphics::start().unwrap();
    let profile = Profile::new();
    let mut app = App::new(profile.vault(), CLOCK).unwrap();
    let mut ui = Renderer::default();
    let canvas = Canvas::new(DEFAULT_WIDTH, DEFAULT_HEIGHT, 1.).unwrap();
    let small = Canvas::new(MIN_WIDTH, MIN_HEIGHT, 1.).unwrap();
    let scaled =
        Canvas::new((DEFAULT_WIDTH as f32 * SCALED) as i32, (DEFAULT_HEIGHT as f32 * SCALED) as i32, SCALED)
            .unwrap();
    render(&mut ui, &canvas, &mut app, "create");
    render(&mut ui, &small, &mut app, "create-small");
    for field in [Field::Master, Field::Confirm] {
        app.focus_field(field);
        app.insert(PASSWORD, CLOCK);
    }
    app.act(Action::Submit, CLOCK);
    assert_eq!(app.page, Page::Entries);
    render(&mut ui, &canvas, &mut app, "empty");
    app.act(Action::New, CLOCK);
    render(&mut ui, &canvas, &mut app, "new");
    render(&mut ui, &small, &mut app, "new-small");
    app.act(Action::Cancel, CLOCK);
    sample(&mut app);
    render(&mut ui, &canvas, &mut app, "vault");
    render(&mut ui, &small, &mut app, "vault-small");
    render(&mut ui, &scaled, &mut app, "vault-scaled");
    app.act(Action::Edit, CLOCK);
    render(&mut ui, &canvas, &mut app, "edit");
    app.act(Action::Cancel, CLOCK);
    app.act(Action::Delete, CLOCK);
    render(&mut ui, &canvas, &mut app, "delete");
    app.act(Action::Cancel, CLOCK);
    app.act(Action::Settings, CLOCK);
    render(&mut ui, &canvas, &mut app, "settings");
    render(&mut ui, &small, &mut app, "settings-small");
    app.act(Action::Password, CLOCK);
    render(&mut ui, &canvas, &mut app, "password");
    app.act(Action::Cancel, CLOCK);
    app.act(Action::CreateBackup, CLOCK);
    app.act(Action::Backups, CLOCK);
    render(&mut ui, &canvas, &mut app, "backups");
    app.act(Action::BackupAt(0), CLOCK);
    render(&mut ui, &canvas, &mut app, "restore");
    app.lock(CLOCK);
    render(&mut ui, &canvas, &mut app, "unlock");
    app.act(Action::Backups, CLOCK);
    render(&mut ui, &small, &mut app, "backups-small");
}

use keyfold::ui::{
    editor::{Editor, Move},
    keys::{Modifiers, key},
    state::{Effect, Filter},
};
use keyfold::vault::{GENERATED_LENGTH, MAX_NAME_BYTES};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;

const REVEAL_EXPIRY: u64 = 12_000;
const DEFAULT_TIMEOUT: u64 = 300_000;
const CTRL: Modifiers = Modifiers { control: true, shift: false };
const PLAIN: Modifiers = Modifiers { control: false, shift: false };

#[test]
fn background_by_default_wipes_inputs_preserves_idle_lock_and_has_explicit_exit() {
    let profile = Profile::new();
    let mut app = App::new(profile.vault(), CLOCK).unwrap();
    assert!(app.runs_in_background());
    app.insert(PASSWORD, CLOCK);
    assert!(matches!(app.act(Action::Close, CLOCK), Effect::Background));
    assert!(app.text(Field::Master).is_empty());
    assert_eq!(app.field(), Some(Field::Master));
    assert!(matches!(key(&mut app, &Frame::default(), VK_Q, CTRL, CLOCK), Effect::Close));
    for field in [Field::Master, Field::Confirm] {
        app.focus_field(field);
        app.insert(PASSWORD, CLOCK);
    }
    app.act(Action::Submit, CLOCK);
    app.act(Action::New, CLOCK);
    app.insert(KEY, CLOCK);
    app.focus_field(Field::Value);
    app.insert(VALUE, CLOCK);
    app.act(Action::Show(Field::Value), CLOCK);
    assert!(matches!(app.act(Action::Close, CLOCK), Effect::None));
    assert_eq!(app.dialog, Dialog::Discard);
    assert_eq!(app.focus, Some(Action::Cancel));
    app.act(Action::Cancel, CLOCK);
    assert_eq!(app.text(Field::Value), VALUE);
    app.act(Action::Close, CLOCK);
    assert!(matches!(app.act(Action::Submit, CLOCK), Effect::Background));
    assert!(app.text(Field::Value).is_empty());
    assert!(app.shown.is_none() && app.revealed.is_none() && !app.active);
    assert!(app.vault().is_open());
    app.tick(CLOCK + DEFAULT_TIMEOUT - 1);
    assert!(app.vault().is_open());
    assert!(app.tick(CLOCK + DEFAULT_TIMEOUT).1);
    assert!(!app.vault().is_open());
    assert!(matches!(app.act(Action::Quit, CLOCK), Effect::Close));
}

#[test]
fn background_preference_survives_restart_without_rewriting_vault() {
    let profile = Profile::new();
    let mut vault = profile.vault();
    vault.create(PASSWORD).unwrap();
    let file = vault.directory().join(keyfold::vault::VAULT_FILE);
    let snapshot = fs::read(&file).unwrap();
    let mut app = App::new(vault, CLOCK).unwrap();
    app.act(Action::Settings, CLOCK);
    app.act(Action::ToggleBackground, CLOCK);
    assert!(!app.runs_in_background());
    assert!(matches!(app.act(Action::Close, CLOCK), Effect::Close));
    drop(app);
    let mut app = App::new(profile.vault(), CLOCK).unwrap();
    assert!(!app.runs_in_background());
    assert!(matches!(app.act(Action::Close, CLOCK), Effect::Close));
    app.insert(PASSWORD, CLOCK);
    app.act(Action::Submit, CLOCK);
    app.act(Action::Settings, CLOCK);
    app.act(Action::ToggleBackground, CLOCK);
    assert!(app.runs_in_background());
    drop(app);
    assert!(App::new(profile.vault(), CLOCK).unwrap().runs_in_background());
    assert!(fs::read(file).unwrap() == snapshot);
}

#[test]
fn protection_requires_explicit_confirmation_and_is_local_to_the_device() {
    let _graphics = Graphics::start().unwrap();
    let profile = Profile::new();
    let mut vault = profile.vault();
    vault.create(PASSWORD).unwrap();
    vault.backup().unwrap();
    let snapshot = vault.backups().unwrap().remove(0);
    let mut ui = Renderer::default();
    let canvas = Canvas::new(DEFAULT_WIDTH, DEFAULT_HEIGHT, 1.).unwrap();
    let small = Canvas::new(MIN_WIDTH, MIN_HEIGHT, 1.).unwrap();
    let mut app = App::new(vault, CLOCK).unwrap();
    assert!(!app.screen_protected());
    app.act(Action::Settings, CLOCK);
    app.act(Action::ToggleProtection, CLOCK);
    assert_eq!(app.dialog, Dialog::Protection);
    assert_eq!(app.focus, Some(Action::Cancel));
    let frame = render(&mut ui, &canvas, &mut app, "screen-confirm");
    key(&mut app, &frame, VK_RETURN, PLAIN, CLOCK);
    assert!(!app.screen_protected());
    app.act(Action::ToggleProtection, CLOCK);
    app.deactivate();
    assert!(!app.screen_protected());
    app.act(Action::ToggleProtection, CLOCK);
    app.tick(CLOCK + PROTECTION_PREVIEW_MS);
    assert_eq!(app.dialog, Dialog::None);
    assert!(!app.screen_protected());
    app.act(Action::ToggleProtection, CLOCK);
    app.act(Action::Submit, CLOCK + PROTECTION_PREVIEW_MS);
    assert!(!app.screen_protected());
    app.act(Action::ToggleProtection, CLOCK);
    app.lock(CLOCK);
    assert!(!app.screen_protected());
    app.insert(PASSWORD, CLOCK);
    app.act(Action::Submit, CLOCK);
    app.act(Action::Settings, CLOCK);
    app.act(Action::ToggleProtection, CLOCK);
    app.act(Action::Submit, CLOCK);
    assert!(app.screen_protected());
    app.toast = None;
    render(&mut ui, &small, &mut app, "screen-on-small");
    drop(app);
    let mut vault = profile.vault();
    vault.restore(&snapshot, PASSWORD).unwrap();
    let mut app = App::new(vault, CLOCK).unwrap();
    assert!(app.screen_protected());
    app.act(Action::Settings, CLOCK);
    app.act(Action::ToggleProtection, CLOCK);
    assert!(!app.screen_protected());
    drop(app);
    assert!(!App::new(profile.vault(), CLOCK).unwrap().screen_protected());
}
const KINDS: usize = 4;
const COMBINED: &str = "e\u{0301}";
const EMOJI: &str = "👩‍💻";

#[test]
fn login_wrong_password_and_timed_lock_wipe_all_fields() {
    let profile = Profile::new();
    let mut app = App::new(profile.vault(), CLOCK).unwrap();
    let frame = Frame::default();
    app.insert(PASSWORD, CLOCK);
    key(&mut app, &frame, VK_RETURN, PLAIN, CLOCK);
    assert_eq!(app.field(), Some(Field::Confirm));
    app.insert(OTHER, CLOCK);
    key(&mut app, &frame, VK_RETURN, PLAIN, CLOCK);
    assert_eq!(app.page, Page::Create);
    assert!(!app.vault().exists().unwrap());
    app.insert(PASSWORD, CLOCK);
    key(&mut app, &frame, VK_RETURN, PLAIN, CLOCK);
    assert_eq!(app.page, Page::Entries);
    assert_eq!(app.text(Field::Master), "");
    key(&mut app, &frame, VK_N, CTRL, CLOCK);
    app.insert(KEY, CLOCK);
    key(&mut app, &frame, VK_RETURN, PLAIN, CLOCK);
    app.insert(VALUE, CLOCK);
    app.act(Action::Show(Field::Value), CLOCK);
    assert_eq!(app.shown, Some(Field::Value));
    assert_eq!(app.tick(CLOCK + REVEAL_EXPIRY), (true, false));
    assert_eq!(app.shown, None);
    assert_eq!(app.tick(CLOCK + DEFAULT_TIMEOUT - 1), (true, false));
    assert!(app.lock_warning);
    assert_eq!(app.tick(CLOCK + DEFAULT_TIMEOUT), (true, true));
    assert_eq!(app.page, Page::Unlock);
    assert_eq!(app.dialog, Dialog::None);
    for f in
        [Field::Name, Field::Note, Field::Search, Field::Value, Field::Master, Field::Confirm, Field::Current]
    {
        assert!(app.text(f).is_empty());
    }
    app.insert(OTHER, CLOCK + DEFAULT_TIMEOUT);
    app.act(Action::Submit, CLOCK + DEFAULT_TIMEOUT);
    assert_eq!(app.page, Page::Unlock);
    assert!(app.text(Field::Master).is_empty());
    assert!(app.toast.as_ref().unwrap().error);
}

#[test]
fn search_scopes_shortcuts_and_visibility() {
    let profile = Profile::new();
    let mut vault = profile.vault();
    vault.create(PASSWORD).unwrap();
    let id = vault.save(None, draft()).unwrap();
    let mut app = App::new(vault, CLOCK).unwrap();
    let frame = Frame::default();
    key(&mut app, &frame, VK_K, CTRL, CLOCK);
    app.insert("fixture-only", CLOCK);
    assert!(app.results.is_empty(), "secret bodies must not be searchable");
    key(&mut app, &frame, VK_K, CTRL, CLOCK);
    app.insert(NOTE, CLOCK);
    assert_eq!(app.results, [id]);
    key(&mut app, &frame, VK_K, CTRL, CLOCK);
    app.insert("PROD", CLOCK);
    assert_eq!(app.results, [id]);
    let Effect::Copy(copy) = key(&mut app, &frame, VK_C, CTRL, CLOCK) else {
        panic!("copy required");
    };
    assert_eq!(*copy, VALUE);
    key(&mut app, &frame, VK_ESCAPE, PLAIN, CLOCK);
    app.act(Action::Reveal, CLOCK);
    assert_eq!(app.revealed.as_ref().unwrap().as_str(), VALUE);
    app.deactivate();
    assert!(app.revealed.is_none());
    app.active = true;
    app.act(Action::Reveal, CLOCK);
    assert_eq!(app.tick(CLOCK + REVEAL_EXPIRY), (true, false));
    assert!(app.revealed.is_none());
    app.act(Action::Favorite, CLOCK);
    app.act(Action::Filter(Filter::Stars), CLOCK);
    assert_eq!(app.results, [id]);
    app.act(Action::Favorite, CLOCK);
    assert!(app.results.is_empty());
    app.act(Action::Filter(Filter::Group(Kind::ApiKey)), CLOCK);
    key(&mut app, &frame, VK_E, CTRL, CLOCK);
    assert_eq!(app.dialog, Dialog::Edit);
    app.focus_field(Field::Value);
    key(&mut app, &frame, VK_A, CTRL, CLOCK);
    assert!(matches!(key(&mut app, &frame, VK_C, CTRL, CLOCK), Effect::None));
    app.act(Action::Show(Field::Value), CLOCK);
    assert!(matches!(key(&mut app, &frame, VK_C, CTRL, CLOCK), Effect::Copy(_)));
    app.insert(OTHER, CLOCK);
    assert!(matches!(key(&mut app, &frame, VK_L, CTRL, CLOCK), Effect::Purge));
    assert!(!app.vault().is_open());
    assert!(app.text(Field::Value).is_empty());
    app.insert(PASSWORD, CLOCK);
    key(&mut app, &frame, VK_RETURN, PLAIN, CLOCK);
    assert_eq!(*app.vault().value(id).unwrap(), VALUE);
}

#[test]
fn edit_generate_discard_and_delete_need_explicit_actions() {
    let profile = Profile::new();
    let mut vault = profile.vault();
    vault.create(PASSWORD).unwrap();
    let mut app = App::new(vault, CLOCK).unwrap();
    app.act(Action::New, CLOCK);
    app.insert(KEY, CLOCK);
    app.act(Action::Generate, CLOCK);
    assert_eq!(app.text(Field::Value).len(), GENERATED_LENGTH);
    app.act(Action::Submit, CLOCK);
    let id = app.selected.unwrap();
    let original = app.vault().value(id).unwrap();
    app.act(Action::Edit, CLOCK);
    app.act(Action::Generate, CLOCK);
    assert_eq!(app.dialog, Dialog::Replace);
    assert_eq!(app.text(Field::Value), original.as_str());
    app.act(Action::Submit, CLOCK);
    assert_ne!(app.text(Field::Value), original.as_str());
    app.act(Action::Cancel, CLOCK);
    assert_eq!(app.dialog, Dialog::Discard);
    app.act(Action::Submit, CLOCK);
    assert_eq!(app.dialog, Dialog::None);
    assert_eq!(*app.vault().value(id).unwrap(), *original);
    app.act(Action::Delete, CLOCK);
    app.act(Action::Cancel, CLOCK);
    assert_eq!(app.vault().entries().len(), 1);
    app.act(Action::Delete, CLOCK);
    app.act(Action::Submit, CLOCK);
    assert!(app.vault().entries().is_empty());
}

#[test]
fn unicode_clusters_line_endings_and_overflow() {
    let mut editor = Editor::default();
    editor.set(&format!("{COMBINED}{EMOJI}"), Field::Value).unwrap();
    editor.erase(true, false);
    assert_eq!(editor.text(), COMBINED);
    editor.erase(true, false);
    assert_eq!(editor.text(), "");
    editor.set("A\r\nB", Field::Note).unwrap();
    editor.navigate(Move::Left, false, false);
    editor.erase(true, false);
    assert_eq!(editor.text(), "AB");
    editor.set(KEY, Field::Name).unwrap();
    assert!(editor.insert(&"A".repeat(MAX_NAME_BYTES), Field::Name).is_err());
    assert_eq!(editor.text(), KEY);
    assert!(editor.insert("multi\nline", Field::Name).is_err());
}

#[test]
fn layout_and_keyboard_reach_all_actions() {
    let _graphics = Graphics::start().unwrap();
    let profile = Profile::new();
    let mut vault = profile.vault();
    vault.create(PASSWORD).unwrap();
    let mut app = App::new(vault, CLOCK).unwrap();
    let mut renderer = Renderer::default();
    let c = Canvas::new(MIN_WIDTH, MIN_HEIGHT, 1.).unwrap();
    let frame = renderer.draw(&c, &mut app);
    let mut visited = Vec::new();
    for _ in 0..frame.hits.len() {
        key(&mut app, &frame, VK_TAB, PLAIN, CLOCK);
        let action = app.focus.unwrap();
        if visited.contains(&action) {
            break;
        }
        visited.push(action);
    }
    assert_eq!(
        visited.iter().filter(|action| matches!(action, Action::Filter(Filter::Group(_)))).count(),
        KINDS
    );
    for a in [Action::Settings, Action::Lock, Action::New, Action::Focus(Field::Search)] {
        assert!(visited.contains(&a));
    }
}

#[test]
fn context_menu_preserves_focus_and_suppresses_secret_copy() {
    let _graphics = Graphics::start().unwrap();
    let profile = Profile::new();
    let mut vault = profile.vault();
    vault.create(PASSWORD).unwrap();
    let id = vault.save(None, draft()).unwrap();
    let mut app = App::new(vault, CLOCK).unwrap();
    let mut renderer = Renderer::default();
    let c = Canvas::new(DEFAULT_WIDTH, DEFAULT_HEIGHT, 1.).unwrap();
    let frame = renderer.draw(&c, &mut app);
    let row = frame.area(Action::Select(id)).unwrap();
    app.popup_at(&frame, (row.cx(), row.cy()), CLOCK);
    let menu = render(&mut renderer, &c, &mut app, "menu");
    assert!(menu.area(Action::CopyValue).is_some());
    assert!(menu.area(Action::New).is_none());
    let Effect::Copy(text) = key(&mut app, &menu, VK_RETURN, PLAIN, CLOCK) else { panic!("copy from menu") };
    assert_eq!(*text, VALUE);
    app.act(Action::Edit, CLOCK);
    app.focus_field(Field::Value);
    app.editor_mut(Field::Value).select_all();
    let frame = renderer.draw(&c, &mut app);
    let area = frame.area(Action::Focus(Field::Value)).unwrap();
    app.popup_at(&frame, (area.cx(), area.cy()), CLOCK);
    let menu = renderer.draw(&c, &mut app);
    assert!(menu.area(Action::Paste).is_some());
    assert!(menu.area(Action::CopySelection).is_none());
    assert!(matches!(app.act(Action::Paste, CLOCK), Effect::Paste));
    app.insert(OTHER, CLOCK);
    assert_eq!(app.text(Field::Value), OTHER);
    app.lock(CLOCK);
    app.insert(PASSWORD, CLOCK);
    app.act(Action::Show(Field::Master), CLOCK);
    app.editor_mut(Field::Master).select_all();
    assert!(matches!(app.copy_selection(false, CLOCK), Effect::None));
}

#[test]
fn large_wrapped_values_remain_selectable_and_copy_exactly() {
    const REPEATS: usize = 1024;
    let _graphics = Graphics::start().unwrap();
    let profile = Profile::new();
    let mut vault = profile.vault();
    vault.create(PASSWORD).unwrap();
    let value = "long_value.含中文".repeat(REPEATS);
    let id = vault.save(None, keyfold::vault::Draft { value: &value, ..draft() }).unwrap();
    let mut app = App::new(vault, CLOCK).unwrap();
    let mut renderer = Renderer::default();
    let c = Canvas::new(MIN_WIDTH, MIN_HEIGHT, 1.).unwrap();
    app.act(Action::Reveal, CLOCK);
    let frame = render(&mut renderer, &c, &mut app, "long-value");
    assert!(frame.detail_max > 1);
    app.scroll(i32::MAX, true);
    assert_eq!(app.detail_offset, frame.detail_max);
    let Effect::Copy(copy) = app.act(Action::CopyValue, CLOCK) else { panic!("copy required") };
    assert!(*copy == value);
    assert_eq!(app.selected, Some(id));
    app.act(Action::Edit, CLOCK);
    app.act(Action::Show(Field::Value), CLOCK);
    let frame = renderer.draw(&c, &mut app);
    let track = frame.inputs.iter().find(|t| t.field == Field::Value).unwrap();
    assert!(track.offset > 0);
    key(&mut app, &frame, VK_UP, PLAIN, CLOCK);
    let cursor = app.editor(Field::Value).cursor();
    assert!(cursor > 0 && cursor < value.len());
    assert!(value.is_char_boundary(cursor));
    let note = app.text(Field::Note).to_owned();
    key(&mut app, &frame, VK_RETURN, CTRL, CLOCK);
    assert_eq!(app.dialog, Dialog::None);
    assert_eq!(app.vault().get(id).unwrap().note, note);
    assert!(app.vault().value(id).unwrap().as_str() == value);
}

#[test]
fn login_binding_and_pairing_screens() {
    let _runtime = Graphics::start().unwrap();
    let profile = Profile::new();
    let mut vault = profile.vault();
    vault.create(PASSWORD).unwrap();
    let mut app = App::new(vault, CLOCK).unwrap();
    let mut renderer = Renderer::default();
    let canvas = Canvas::new(DEFAULT_WIDTH, DEFAULT_HEIGHT, 1.).unwrap();
    let small = Canvas::new(MIN_WIDTH, MIN_HEIGHT, 1.).unwrap();
    app.act(Action::New, CLOCK);
    for (field, value) in [
        (Field::Name, "开发工作区"),
        (Field::Value, "fixture-no-real-login"),
        (Field::Username, "river@example.test"),
        (Field::Websites, "https://login.example.test"),
        (Field::Note, "个人账号"),
    ] {
        app.focus_field(field);
        app.insert(value, CLOCK);
    }
    render(&mut renderer, &canvas, &mut app, "web-edit");
    render(&mut renderer, &small, &mut app, "web-edit-small");
    app.act(Action::Submit, CLOCK);
    assert_eq!(app.dialog, Dialog::None);
    app.toast = None;
    render(&mut renderer, &canvas, &mut app, "web-login");
    render(&mut renderer, &small, &mut app, "web-login-small");
    app.act(Action::Edit, CLOCK);
    assert_eq!(app.text(Field::Username), "river@example.test");
    assert_eq!(app.text(Field::Websites), "https://login.example.test");
    app.act(Action::Cancel, CLOCK);
    app.focus_field(Field::Search);
    app.insert("RIVER", CLOCK);
    assert_eq!(app.results.len(), 1);
    app.act(Action::ClearSearch, CLOCK);
    app.insert("login.example", CLOCK);
    assert_eq!(app.results.len(), 1);
    app.act(Action::Settings, CLOCK);
    app.act(Action::BrowserHelp, CLOCK);
    assert_eq!(app.dialog, Dialog::BrowserHelp);
    render(&mut renderer, &canvas, &mut app, "web-help");
    render(&mut renderer, &small, &mut app, "web-help-small");
    let pair =
        br#"{"action":"pair","client":"eeddeeddeeddeeddeeddeeddeeddeeddeeddeeddeeddeeddeeddeeddeeddeedd"}"#;
    assert!(app.browser_request(pair, CLOCK).1);
    assert_eq!(app.dialog, Dialog::Pair);
    render(&mut renderer, &canvas, &mut app, "web-pair");
    app.act(Action::Submit, CLOCK);
    assert_eq!(app.vault().clients().len(), 1);
    app.act(Action::Settings, CLOCK);
    render(&mut renderer, &canvas, &mut app, "web-settings");
    app.act(Action::RevokeBrowsers, CLOCK);
    app.act(Action::Submit, CLOCK);
    assert!(app.vault().clients().is_empty());
}
