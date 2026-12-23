//! Keyboard routing is shared by the live window and the input tests.
use super::{
    editor::{Field, Move},
    state::*,
    view::Frame,
};
use unicode_segmentation::UnicodeSegmentation;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;

#[derive(Default, Clone, Copy)]
pub struct Modifiers {
    pub control: bool,
    pub shift: bool,
}

pub fn key(app: &mut App, frame: &Frame, vk: u16, mods: Modifiers, now: u64) -> Effect {
    app.touch(now);
    let Modifiers { control, shift } = mods;
    let desk = app.page == Page::Entries && app.dialog == Dialog::None;
    let selected = desk && app.selected.is_some();
    let unlocked = app.vault().is_open();
    let field = app.field();
    let copying_text = field.is_some_and(|f| !app.editor(f).selection().is_empty());
    if control && vk == VK_Q {
        return app.act(Action::Quit, now);
    }
    if control && vk == VK_L && unlocked {
        return app.lock(now);
    }
    if app.popup.is_some() {
        return match vk {
            VK_UP => app.menu_key(-1, false, now),
            VK_DOWN => app.menu_key(1, false, now),
            VK_RETURN => app.menu_key(0, true, now),
            _ => app.menu_key(0, false, now),
        };
    }
    if vk == VK_ESCAPE {
        if app.revealed.is_some() || app.shown.is_some() {
            app.hide();
            return Effect::None;
        }
        return app.act(Action::Cancel, now);
    }
    if vk == VK_F1 && app.dialog == Dialog::None && unlocked {
        return app.act(Action::Shortcuts, now);
    }
    if vk == VK_TAB {
        app.keyboard_focus = true;
        app.hide();
        let next = frame.tab(app.focus, shift);
        if desk
            && app.filter == Filter::Sites
            && let Some(Action::Select(id) | Action::Account(id, _)) = next
            && app.selected != Some(id)
        {
            app.act(Action::Select(id), now);
        }
        app.focus = next;
        return Effect::None;
    }
    if control {
        match vk {
            VK_K | VK_F if desk => {
                app.focus_field(Field::Search);
                app.editor_mut(Field::Search).select_all();
                return Effect::None;
            }
            VK_N if desk => return app.act(Action::New, now),
            VK_E if selected => return app.act(Action::Edit, now),
            VK_C | VK_X if copying_text => return app.copy_selection(vk == VK_X, now),
            VK_C if selected => return app.act(if shift { Action::CopyKey } else { Action::CopyValue }, now),
            VK_A => {
                if let Some(f) = field {
                    app.editor_mut(f).select_all();
                }
                return Effect::None;
            }
            VK_RETURN | VK_S
                if matches!(app.dialog, Dialog::Edit | Dialog::Change | Dialog::Restore)
                    || (!unlocked && app.dialog == Dialog::None) =>
            {
                return app.act(Action::Submit, now);
            }
            _ => {}
        }
    }
    if (vk == VK_UP || vk == VK_DOWN) && desk {
        return app.act(if vk == VK_UP { Action::SelectPrevious } else { Action::SelectNext }, now);
    }
    if matches!(vk, VK_NEXT | VK_PRIOR) {
        let delta = if vk == VK_NEXT { 1 } else { -1 };
        if app.dialog == Dialog::Backups {
            app.scroll(delta * app.backup_capacity as i32, false);
        } else if desk
            && app.filter == Filter::Sites
            && matches!(app.focus, Some(Action::Select(_) | Action::Account(..)))
        {
            app.scroll(delta, true);
        } else if desk {
            app.scroll(delta * app.list_capacity as i32, false);
        }
        return Effect::None;
    }
    if vk == VK_RETURN || (vk == VK_SPACE && field.is_none()) {
        if desk
            && app.filter == Filter::Sites
            && let Some(Action::SelectSite(index)) = app.focus
        {
            if index != app.site_index {
                return app.act(Action::SelectSite(index), now);
            }
            if let Some(id) = app.selected {
                return app.act(Action::Select(id), now);
            }
        }
        if let Some(action) = app.focus
            && !matches!(action, Action::Focus(_) | Action::Select(_))
            && frame.area(action).is_some()
        {
            return app.act(action, now);
        }
        if vk == VK_RETURN {
            return enter(app, field, selected, now);
        }
    }
    if field.is_some() {
        let movement = match vk {
            VK_LEFT => Some(Move::Left),
            VK_RIGHT => Some(Move::Right),
            VK_HOME => Some(Move::Home),
            VK_END => Some(Move::End),
            VK_UP => Some(Move::Up),
            VK_DOWN => Some(Move::Down),
            _ => None,
        };
        if let Some(movement) = movement {
            if !control && vertical_move(app, frame, movement, shift) {
                return Effect::None;
            }
            app.move_cursor(movement, shift, control);
        } else if vk == VK_BACK || vk == VK_DELETE {
            app.erase(vk == VK_BACK, control, now);
        }
    } else if vk == VK_DELETE && selected {
        return app.act(Action::Delete, now);
    }
    Effect::None
}

fn vertical_move(app: &mut App, frame: &Frame, movement: Move, extend: bool) -> bool {
    if !matches!(movement, Move::Up | Move::Down) {
        return false;
    }
    let Some(track) = frame.inputs.iter().find(|t| Some(t.field) == app.field() && t.field.multiline())
    else {
        return false;
    };
    let editor = app.editor_mut(track.field);
    let cursor = editor.cursor();
    let text = editor.text();
    if track.lines.last().is_none_or(|line| line.end != text.len()) {
        return false;
    }
    let index = track.lines.partition_point(|row| row.start <= cursor).saturating_sub(1);
    let target =
        if movement == Move::Up { index.saturating_sub(1) } else { (index + 1).min(track.lines.len() - 1) };
    if index == target {
        return false;
    }
    let Some(before) = text.get(track.lines[index].start..cursor) else {
        return false;
    };
    let Some(next) = text.get(track.lines[target].clone()) else {
        return false;
    };
    let column = before.graphemes(true).count();
    let offset = next.grapheme_indices(true).nth(column).map_or(next.len(), |(i, _)| i);
    editor.place(track.lines[target].start + offset, extend);
    true
}

fn enter(app: &mut App, field: Option<Field>, selected: bool, now: u64) -> Effect {
    match field {
        Some(Field::Current) => app.focus_field(Field::Master),
        Some(Field::Master)
            if app.dialog == Dialog::Change || (app.page == Page::Create && app.dialog == Dialog::None) =>
        {
            app.focus_field(Field::Confirm)
        }
        Some(Field::Websites) if app.adding_account() => app.focus_field(Field::Username),
        Some(Field::Username) if app.adding_account() => app.focus_field(Field::Value),
        Some(Field::Name | Field::Websites) => app.focus_field(Field::Value),
        Some(Field::Username) => app.focus_field(Field::Websites),
        Some(Field::Value | Field::Note) => app.insert("\n", now),
        Some(Field::Confirm | Field::Master) => return app.act(Action::Submit, now),
        _ if selected => return app.act(Action::CopyValue, now),
        _ => {}
    }
    Effect::None
}
