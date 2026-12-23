//! Protocol tests use simulated documents and generated, non-production vaults.
#[path = "../fixtures/mod.rs"]
mod fixtures;

use fixtures::*;
use keyfold::browser::{MAX_REQUEST, PAIR_LIFETIME_MS, TICKET_LIFETIME_MS};
use keyfold::ui::editor::Field;
use keyfold::ui::state::{AccountAction, Action, App, Dialog, Filter, Page};
use keyfold::vault::*;
use serde_json::{Value as Json, json};

const CLIENT: &str = "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f";
const OTHER_CLIENT: &str = "100102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f";
const ACCOUNT: &str = "test+synthetic@example.test";
const SITE: &str = "https://login.keyfold.test";
const OTHER_SITE: &str = "https://other.keyfold.test";
const EPOCH: u64 = 500;
const IDLE: u64 = 300_000;
const CODE: &str = "6C86C6AA";

fn app(profile: &Profile) -> App {
    let mut vault = profile.vault();
    vault.create(PASSWORD).unwrap();
    vault.save(None, draft()).unwrap();
    vault.save(None, Draft { key: "unbound", kind: Kind::Password, ..draft() }).unwrap();
    vault
        .save(
            None,
            Draft {
                key: "foreign-origin",
                kind: Kind::Password,
                username: ACCOUNT,
                websites: OTHER_SITE,
                value: OTHER,
                ..draft()
            },
        )
        .unwrap();
    vault
        .save(
            None,
            Draft {
                key: "user.login",
                kind: Kind::Password,
                username: ACCOUNT,
                websites: SITE,
                value: OTHER,
                ..draft()
            },
        )
        .unwrap();
    App::new(vault, EPOCH).unwrap()
}

fn send(app: &mut App, msg: Json, now: u64) -> Json {
    let (reply, _) = app.browser_request(&serde_json::to_vec(&msg).unwrap(), now);
    serde_json::from_slice(&reply).unwrap()
}

fn query(app: &mut App, mode: &str, now: u64) -> Json {
    send(app, json!({"action":"list","client":CLIENT,"origin":SITE,"mode":mode}), now)
}

fn permit(app: &mut App) {
    let result = send(app, json!({"action":"pair","client":CLIENT}), EPOCH);
    assert_eq!(result["status"], "pending");
    assert_eq!(app.dialog, Dialog::Pair);
    assert_eq!(app.pairing_code().as_deref(), Some(CODE));
    app.act(Action::Submit, EPOCH);
    assert_eq!(app.dialog, Dialog::None);
    assert_eq!(app.vault().clients().len(), 1);
}

fn fill(ticket: &Json, origin: &str, client: &str) -> Json {
    json!({"action":"fill","client":client,"origin":origin,"ticket":ticket})
}

#[test]
fn pairing_requires_desktop_consent_and_expires() {
    let profile = Profile::new();
    let mut app = app(&profile);
    assert_eq!(query(&mut app, "login", EPOCH), json!({"status":"unpaired"}));
    let request = json!({"action":"pair","client":CLIENT});
    send(&mut app, request.clone(), EPOCH);
    assert_eq!(app.dialog, Dialog::Pair);
    assert_eq!(query(&mut app, "login", EPOCH), json!({"status":"pending"}));
    assert_eq!(send(&mut app, json!({"action":"approve","client":CLIENT}), EPOCH)["status"], "invalid");
    app.act(Action::Cancel, EPOCH);
    assert!(app.vault().clients().is_empty());
    send(&mut app, request, EPOCH);
    app.tick(EPOCH + PAIR_LIFETIME_MS);
    assert_eq!(app.dialog, Dialog::None);
    assert!(app.vault().clients().is_empty());
}

#[test]
fn scoped_choices_and_single_use() {
    let profile = Profile::new();
    let mut app = app(&profile);
    permit(&mut app);
    let result = query(&mut app, "login", EPOCH);
    let choices = result["choices"].as_array().unwrap();
    assert_eq!(choices.len(), 1);
    assert_eq!(choices[0]["title"], "user.login");
    assert_eq!(choices[0]["username"], ACCOUNT);
    let serialized = result.to_string();
    for hidden in [PASSWORD, OTHER, KEY, NOTE, "password", "unbound", "foreign-origin"] {
        assert!(!serialized.contains(hidden));
    }
    let ticket = &choices[0]["ticket"];
    let req = fill(ticket, SITE, CLIENT);
    assert_eq!(send(&mut app, fill(ticket, SITE, OTHER_CLIENT), EPOCH)["status"], "unpaired");
    let response = send(&mut app, req.clone(), EPOCH);
    assert_eq!(response["status"], "filled");
    assert_eq!(response["username"], ACCOUNT);
    assert!(response["password"] == OTHER);
    assert_eq!(send(&mut app, req, EPOCH)["status"], "expired");
    let username = query(&mut app, "username", EPOCH);
    let response = send(&mut app, fill(&username["choices"][0]["ticket"], SITE, CLIENT), EPOCH);
    assert_eq!(response, json!({"status":"filled","username":ACCOUNT}));
}

#[test]
fn account_added_in_site_view_is_independently_selectable_and_revocable() {
    const SECOND: &str = "second@example.test";
    const NEW_VALUE: &str = "fixture-only.separate.credential";
    const CHOICE_COUNT: usize = 2;
    let profile = Profile::new();
    let mut app = app(&profile);
    permit(&mut app);
    app.act(Action::Filter(Filter::Sites), EPOCH);
    assert_eq!(app.current_site(), Some(SITE));
    app.act(Action::AddAccount, EPOCH);
    app.insert(SECOND, EPOCH);
    app.focus_field(Field::Value);
    app.insert(NEW_VALUE, EPOCH);
    app.act(Action::Submit, EPOCH);
    let added = app.selected.unwrap();
    for (username, password) in [(ACCOUNT, OTHER), (SECOND, NEW_VALUE)] {
        let result = query(&mut app, "login", EPOCH);
        let choices = result["choices"].as_array().unwrap();
        assert_eq!(choices.len(), CHOICE_COUNT);
        assert!(choices.iter().all(|c| c.get("password").is_none()));
        let target = choices.iter().find(|choice| choice["username"] == username).unwrap();
        let reply = send(&mut app, fill(&target["ticket"], SITE, CLIENT), EPOCH);
        assert_eq!(reply["username"], username);
        assert!(reply["password"] == password);
    }
    let result = query(&mut app, "login", EPOCH);
    let choice = result["choices"].as_array().unwrap().iter().find(|c| c["username"] == SECOND).unwrap();
    app.act(Action::Account(added, AccountAction::Delete), EPOCH);
    app.act(Action::Submit, EPOCH);
    assert_eq!(send(&mut app, fill(&choice["ticket"], SITE, CLIENT), EPOCH)["status"], "expired");
    let remaining = query(&mut app, "login", EPOCH);
    assert_eq!(remaining["choices"].as_array().unwrap().len(), 1);
    assert_eq!(remaining["choices"][0]["username"], ACCOUNT);
}

#[test]
fn tickets_cannot_cross_origins_revisions_or_sessions() {
    let profile = Profile::new();
    let mut app = app(&profile);
    permit(&mut app);
    let result = query(&mut app, "login", EPOCH);
    let ticket = &result["choices"][0]["ticket"];
    assert_eq!(send(&mut app, fill(ticket, OTHER_SITE, CLIENT), EPOCH)["status"], "expired");
    assert_eq!(send(&mut app, fill(ticket, SITE, CLIENT), EPOCH)["status"], "expired");
    let result = query(&mut app, "login", EPOCH);
    let req = fill(&result["choices"][0]["ticket"], SITE, CLIENT);
    app.act(Action::Favorite, EPOCH);
    assert_eq!(send(&mut app, req, EPOCH)["status"], "expired");
    let result = query(&mut app, "login", EPOCH);
    let req = fill(&result["choices"][0]["ticket"], SITE, CLIENT);
    app.lock(EPOCH);
    assert_eq!(send(&mut app, req.clone(), EPOCH)["status"], "locked");
    app.insert(PASSWORD, EPOCH);
    app.act(Action::Submit, EPOCH);
    assert_eq!(app.page, Page::Entries);
    assert_eq!(send(&mut app, req, EPOCH)["status"], "expired");
    let result = query(&mut app, "login", EPOCH);
    let req = fill(&result["choices"][0]["ticket"], SITE, CLIENT);
    assert_eq!(send(&mut app, req, EPOCH + TICKET_LIFETIME_MS)["status"], "expired");
}

#[test]
fn no_broad_reads_or_untrusted_origins_and_no_idle_extension() {
    let profile = Profile::new();
    let mut app = app(&profile);
    permit(&mut app);
    for bad in [
        json!({"action":"list","origin":"https://login.keyfold.test/login","client":CLIENT,"mode":"login"}),
        json!({"action":"list","origin":"http://login.keyfold.test","client":CLIENT,"mode":"login"}),
        json!({"action":"list","origin":"https://*.test","client":CLIENT,"mode":"login"}),
        json!({"action":"list","origin":SITE,"client":CLIENT,"mode":"login","all":true}),
        json!({"action":"list","origin":SITE,"mode":"login"}),
        json!({"action":"list","origin":SITE,"client":"x","mode":"login"}),
        json!({"action":"fill","id":1,"client":CLIENT}),
        json!({"action":"dump","client":CLIENT}),
    ] {
        assert_eq!(send(&mut app, bad, EPOCH), json!({"status":"invalid"}));
    }
    assert_eq!(&*app.browser_request(&vec![0; MAX_REQUEST + 1], EPOCH).0, br#"{"status":"invalid"}"#);
    let result = send(
        &mut app,
        json!({"action":"list","origin":"https://login.keyfold.test.evil.test","client":CLIENT,"mode":"login"}),
        EPOCH,
    );
    assert!(result["choices"].as_array().unwrap().is_empty());
    query(&mut app, "login", EPOCH + IDLE - 1);
    assert_eq!(app.tick(EPOCH + IDLE), (true, true));
    assert_eq!(query(&mut app, "login", EPOCH + IDLE), json!({"status":"locked"}));
}

#[test]
fn authorization_changes_discard_pending_choices() {
    let profile = Profile::new();
    let mut app = app(&profile);
    permit(&mut app);
    let result = query(&mut app, "login", EPOCH);
    let req = fill(&result["choices"][0]["ticket"], SITE, CLIENT);
    app.act(Action::RevokeBrowsers, EPOCH);
    app.act(Action::Submit, EPOCH);
    assert_eq!(send(&mut app, req.clone(), EPOCH)["status"], "unpaired");
    permit(&mut app);
    assert_eq!(send(&mut app, req, EPOCH)["status"], "expired");
    app.act(Action::New, EPOCH);
    let request = json!({"action":"pair","client":OTHER_CLIENT});
    assert_eq!(send(&mut app, request, EPOCH)["status"], "busy");
    assert_eq!(app.dialog, Dialog::Edit);
}
