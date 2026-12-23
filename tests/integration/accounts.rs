//! Synthetic website accounts exercise the same commands and hit targets as the native window.
use super::*;
use keyfold::ui::state::AccountAction as Op;
use keyfold::vault::{Draft, EntryId, MAX_USERNAME_BYTES};

const SITE: &str = "https://login.example.test";
const ALIAS: &str = "https://work.example.test";
const PORT: &str = "https://login.example.test:9443";
const USER: &str = "river@example.test";
const TEAM: &str = "team@example.test";
const SAMPLE: &str = "test-only/river/one";
const PAIR: usize = 2;
const ORIGINS: usize = 3;

fn new_app(profile: &Profile) -> App {
    let mut vault = profile.vault();
    vault.create(PASSWORD).unwrap();
    App::new(vault, CLOCK).unwrap()
}

fn input(app: &mut App, field: Field, text: &str) {
    app.focus_field(field);
    app.editor_mut(field).select_all();
    app.insert(text, CLOCK);
}

fn save(app: &mut App, name: &str, user: &str, value: &str, note: &str) -> EntryId {
    assert_eq!(app.dialog, Dialog::Edit);
    for (field, text) in
        [(Field::Name, name), (Field::Username, user), (Field::Value, value), (Field::Note, note)]
    {
        input(app, field, text);
    }
    app.act(Action::Submit, CLOCK);
    assert_eq!(app.dialog, Dialog::None);
    app.toast = None;
    app.selected.unwrap()
}

fn add_site(app: &mut App, sites: &str, title: &str, user: &str, value: &str, note: &str) -> EntryId {
    app.act(Action::New, CLOCK);
    assert!(app.adding_account());
    input(app, Field::Websites, sites);
    save(app, title, user, value, note)
}

fn pair(app: &mut App) -> (EntryId, EntryId) {
    app.act(Action::Filter(Filter::Sites), CLOCK);
    let home = add_site(
        app,
        "https://LOGIN.example.test:443/profile?s=never-stored",
        "个人账号",
        USER,
        SAMPLE,
        "个人项目",
    );
    app.act(Action::AddAccount, CLOCK);
    assert_eq!(app.field(), Some(Field::Username));
    assert_eq!(app.text(Field::Websites), SITE);
    for f in [Field::Name, Field::Username, Field::Value, Field::Note] {
        assert!(app.text(f).is_empty());
    }
    let work = save(app, "工作账号", TEAM, OTHER, "团队协作");
    assert_ne!(home, work);
    assert_eq!(app.results, [work, home]);
    assert_eq!(app.current_site(), Some(SITE));
    assert_eq!(app.list_len(), 1);
    (home, work)
}

fn copied(effect: Effect, value: &str) {
    let Effect::Copy(text) = effect else { panic!("copy expected") };
    assert!(text.as_str() == value);
}

#[test]
fn same_origin_cards_target_only_the_chosen_id() {
    let profile = Profile::new();
    let mut app = new_app(&profile);
    let (home, work) = pair(&mut app);
    let card = |id, op| Action::Account(id, op);
    copied(app.act(card(home, Op::Username), CLOCK), USER);
    assert_eq!(app.selected, Some(home));
    copied(app.act(card(work, Op::Password), CLOCK), OTHER);
    app.act(card(home, Op::Reveal), CLOCK);
    assert!(app.revealed.as_deref().is_some_and(|s| s == SAMPLE));
    app.act(card(work, Op::Reveal), CLOCK);
    assert!(app.revealed.as_deref().is_some_and(|s| s == OTHER));
    app.tick(CLOCK + REVEAL_EXPIRY);
    assert!(app.revealed.is_none());
    app.act(card(work, Op::Favorite), CLOCK);
    assert!(app.vault().get(work).unwrap().favorite);
    assert!(!app.vault().get(home).unwrap().favorite);
    app.act(card(work, Op::Edit), CLOCK);
    assert_eq!(app.text(Field::Username), TEAM);
    input(&mut app, Field::Value, "test-only/revised");
    app.act(Action::Submit, CLOCK);
    assert!(app.vault().value(work).unwrap().as_str() == "test-only/revised");
    assert!(app.vault().value(home).unwrap().as_str() == SAMPLE);
    app.act(card(home, Op::Delete), CLOCK);
    assert_eq!(app.dialog, Dialog::Delete);
    assert_eq!(app.selected, Some(home));
    app.act(Action::Cancel, CLOCK);
    assert_eq!(app.vault().entries().len(), PAIR);
    app.act(card(work, Op::Delete), CLOCK);
    assert!(matches!(app.act(Action::Submit, CLOCK), Effect::Purge));
    assert_eq!(app.results, [home]);
    assert_eq!(app.selected, Some(home));
    assert!(app.vault().get(work).is_none());
    assert!(matches!(app.act(card(work, Op::Password), CLOCK), Effect::None));
    assert_eq!(app.selected, Some(home));
    app.act(card(home, Op::Reveal), CLOCK);
    app.lock(CLOCK);
    assert!(app.current_site().is_none() && app.revealed.is_none() && app.results.is_empty());
    assert!(matches!(app.act(card(home, Op::Password), CLOCK), Effect::None));
    drop(app);
    let mut vault = profile.vault();
    vault.unlock(PASSWORD).unwrap();
    assert_eq!(vault.entries().len(), 1);
    assert!(vault.value(home).unwrap().as_str() == SAMPLE);
}

#[test]
fn site_search_never_unions_bound_origins_or_ports() {
    let profile = Profile::new();
    let mut app = new_app(&profile);
    let (home, work) = pair(&mut app);
    let bridge =
        add_site(&mut app, &format!("{SITE} {ALIAS} {SITE}/x"), "多站账号", "dev", SAMPLE, "专用测试");
    let port = add_site(&mut app, PORT, "测试端口", USER, OTHER, "");
    assert_eq!(app.list_len(), ORIGINS);
    assert_eq!(app.current_site(), Some(PORT));
    assert_eq!(app.results, [port]);
    app.act(Action::SelectSite(1), CLOCK);
    assert_eq!(app.current_site(), Some(SITE));
    assert_eq!(app.results, [bridge, work, home]);
    app.act(Action::Account(bridge, Op::Reveal), CLOCK);
    app.act(Action::SelectSite(ORIGINS - 1), CLOCK);
    assert!(app.revealed.is_none());
    assert_eq!(app.current_site(), Some(ALIAS));
    assert_eq!(app.results, [bridge]);
    assert!(matches!(app.act(Action::Account(work, Op::Password), CLOCK), Effect::None));
    app.act(Action::AddAccount, CLOCK);
    assert_eq!(app.text(Field::Websites), ALIAS);
    let secondary = save(&mut app, "", "deploy", OTHER, "");
    assert_eq!(app.results, [secondary, bridge]);
    assert_eq!(app.vault().get(secondary).unwrap().login.as_ref().unwrap().origins(), &[ALIAS]);
    input(&mut app, Field::Search, "WORK.EXAMPLE");
    assert_eq!(app.list_len(), 1);
    assert_eq!(app.current_site(), Some(ALIAS));
    input(&mut app, Field::Search, "team@");
    assert_eq!(app.results, [work]);
    assert_eq!(app.list_len(), 1);
    input(&mut app, Field::Search, "专用测试");
    assert_eq!(app.list_len(), PAIR);
    input(&mut app, Field::Search, SAMPLE);
    assert!(app.results.is_empty() && app.current_site().is_none());
    app.act(Action::Filter(Filter::All), CLOCK);
    input(&mut app, Field::Search, "work.example");
    app.act(Action::Select(bridge), CLOCK);
    app.act(Action::OpenSite, CLOCK);
    assert_eq!(app.current_site(), Some(ALIAS));
    assert_eq!(app.selected, Some(bridge));
    app.act(Action::Account(bridge, Op::Inspect), CLOCK);
    assert_eq!(app.login_origin(), Some(ALIAS));
    app.act(Action::OpenSite, CLOCK);
    assert_eq!(app.current_site(), Some(ALIAS));
    app.act(Action::Sort, CLOCK);
    assert_eq!(app.current_site(), Some(ALIAS));
    assert_eq!(app.selected, Some(bridge));
    app.act(Action::Account(bridge, Op::Edit), CLOCK);
    input(&mut app, Field::Websites, SITE);
    app.act(Action::Submit, CLOCK);
    assert_eq!(app.current_site(), Some(SITE));
    assert!(app.results.contains(&bridge));
    assert!(!app.results.contains(&secondary));
}

#[test]
fn add_account_generates_unique_keys_and_preserves_kv_entries() {
    let profile = Profile::new();
    let mut vault = profile.vault();
    vault.create(PASSWORD).unwrap();
    let reserved = format!("login.example.test · {USER}");
    let api = vault.save(None, Draft { key: &reserved, ..draft() }).unwrap();
    let mut app = App::new(vault, CLOCK).unwrap();
    app.act(Action::Filter(Filter::Sites), CLOCK);
    assert!(app.results.is_empty());
    let home = add_site(&mut app, SITE, "", USER, SAMPLE, "");
    assert_eq!(app.vault().get(home).unwrap().key, format!("{reserved} (2)"));
    app.act(Action::AddAccount, CLOCK);
    input(&mut app, Field::Value, OTHER);
    app.act(Action::Submit, CLOCK);
    assert_eq!(app.dialog, Dialog::Edit);
    assert_eq!(app.field(), Some(Field::Username));
    input(&mut app, Field::Username, TEAM);
    input(&mut app, Field::Name, &reserved);
    app.act(Action::Submit, CLOCK);
    assert_eq!(app.dialog, Dialog::Edit);
    assert_eq!(app.vault().entries().len(), PAIR);
    assert!(app.vault().value(api).unwrap().as_str() == VALUE);
    let long_name = "雨".repeat(MAX_USERNAME_BYTES / "雨".len());
    let first = save(&mut app, "", &long_name, OTHER, "");
    app.act(Action::AddAccount, CLOCK);
    let second = save(&mut app, "", &long_name, SAMPLE, "");
    let key = |id| app.vault().get(id).unwrap().key.as_str();
    assert!(key(first).len() <= MAX_NAME_BYTES && key(second).len() <= MAX_NAME_BYTES);
    assert_ne!(key(first), key(second));
    app.act(Action::AddAccount, CLOCK);
    input(&mut app, Field::Username, USER);
    app.act(Action::Cancel, CLOCK);
    assert_eq!(app.dialog, Dialog::Discard);
    app.act(Action::Submit, CLOCK);
    assert_eq!(app.dialog, Dialog::None);
    assert_eq!(app.current_site(), Some(SITE));
    assert_eq!(app.results, [second, first, home]);
}

#[test]
fn site_cards_render_navigate_and_page_at_every_window_size() {
    let _runtime = Graphics::start().unwrap();
    let profile = Profile::new();
    let mut app = new_app(&profile);
    let mut renderer = Renderer::default();
    let canvas = Canvas::new(DEFAULT_WIDTH, DEFAULT_HEIGHT, 1.).unwrap();
    let small = Canvas::new(MIN_WIDTH, MIN_HEIGHT, 1.).unwrap();
    let scaled =
        Canvas::new((DEFAULT_WIDTH as f32 * SCALED) as i32, (DEFAULT_HEIGHT as f32 * SCALED) as i32, SCALED)
            .unwrap();
    app.act(Action::Filter(Filter::Sites), CLOCK);
    render(&mut renderer, &canvas, &mut app, "sites-empty");
    add_site(&mut app, "https://docs.example.test", "文档中心", "collab", SAMPLE, "");
    add_site(&mut app, "https://design.example.test", "设计空间", "designer", OTHER, "");
    let (home, work) = pair_for_screen(&mut app);
    let frame = render(&mut renderer, &canvas, &mut app, "site-accounts");
    app.focus = Some(Action::Account(work, Op::Inspect));
    key(&mut app, &frame, VK_TAB, PLAIN, CLOCK);
    assert_eq!(app.selected, Some(home));
    copied(key(&mut app, &frame, VK_C, CTRL, CLOCK), SAMPLE);
    app.act(Action::Select(work), CLOCK);
    render(&mut renderer, &small, &mut app, "site-accounts-small");
    render(&mut renderer, &scaled, &mut app, "site-accounts-scaled");
    let target = frame.area(Action::Account(home, Op::Password)).unwrap();
    let point = (target.cx(), target.cy());
    copied(app.act(frame.at(point).unwrap(), CLOCK), SAMPLE);
    assert_eq!(app.selected, Some(home));
    app.act(Action::Select(work), CLOCK);
    app.popup_at(&frame, point, CLOCK);
    assert_eq!(app.selected, Some(home));
    let menu = render(&mut renderer, &small, &mut app, "site-menu");
    copied(key(&mut app, &menu, VK_RETURN, PLAIN, CLOCK), SAMPLE);
    app.act(Action::AddAccount, CLOCK);
    render(&mut renderer, &canvas, &mut app, "site-add");
    render(&mut renderer, &small, &mut app, "site-add-small");
    let third = save(&mut app, "自动化账号", "bot@example.test", OTHER, "发布流水线");
    let paged = render(&mut renderer, &small, &mut app, "site-accounts-paged");
    assert!(paged.area(Action::DetailScroll(1)).is_some());
    app.act(Action::Account(third, Op::Reveal), CLOCK);
    app.scroll(1, true);
    assert!(app.revealed.is_none());
    assert_eq!(app.selected, Some(home));
    let last = render(&mut renderer, &small, &mut app, "site-accounts-last");
    assert!(last.area(Action::DetailScroll(-1)).is_some());
    assert!(last.area(Action::Account(home, Op::Edit)).is_some());
    key(&mut app, &last, VK_PRIOR, PLAIN, CLOCK);
    assert_eq!(app.selected, Some(third));
    key(&mut app, &paged, VK_DOWN, PLAIN, CLOCK);
    assert_eq!(app.selected, Some(work));
    key(&mut app, &paged, VK_DOWN, PLAIN, CLOCK);
    assert_eq!(app.selected, Some(home));
    app.act(Action::Account(home, Op::Inspect), CLOCK);
    assert_eq!(app.filter, Filter::All);
    let detail = render(&mut renderer, &small, &mut app, "site-inspect");
    assert!(detail.area(Action::OpenSite).is_some());
    app.act(Action::OpenSite, CLOCK);
    assert_eq!(app.selected, Some(home));
    app.act(Action::Account(work, Op::Delete), CLOCK);
    render(&mut renderer, &canvas, &mut app, "site-delete");
}

fn pair_for_screen(app: &mut App) -> (EntryId, EntryId) {
    let home = add_site(app, SITE, "个人账号", USER, SAMPLE, "个人项目与开源协作");
    app.act(Action::AddAccount, CLOCK);
    app.act(Action::Favorite, CLOCK);
    let work = save(app, "工作账号", TEAM, OTHER, "研发团队 · 工作邮箱");
    (home, work)
}
