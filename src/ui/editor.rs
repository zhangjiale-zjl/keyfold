//! UTF-8 editing with grapheme-aware selection. No system edit control,
//! system undo buffer, or window text contains the user's secrets.
use crate::vault::{
    MAX_NAME_BYTES, MAX_NOTE_BYTES, MAX_PASSWORD_BYTES, MAX_USERNAME_BYTES, MAX_VALUE_BYTES,
    MAX_WEBSITES_BYTES, Secret,
};
use std::ops::Range;
use unicode_segmentation::UnicodeSegmentation;
use zeroize::Zeroize;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum Field {
    Master,
    Confirm,
    Current,
    Search,
    Name,
    Username,
    Websites,
    Value,
    Note,
}

pub const FIELD_COUNT: usize = Field::Note as usize + 1;

impl Field {
    pub fn limit(self) -> usize {
        match self {
            Self::Master | Self::Confirm | Self::Current => MAX_PASSWORD_BYTES,
            Self::Search | Self::Name => MAX_NAME_BYTES,
            Self::Username => MAX_USERNAME_BYTES,
            Self::Websites => MAX_WEBSITES_BYTES,
            Self::Value => MAX_VALUE_BYTES,
            Self::Note => MAX_NOTE_BYTES,
        }
    }

    pub fn sensitive(self) -> bool {
        matches!(self, Self::Master | Self::Confirm | Self::Current | Self::Value)
    }

    pub fn multiline(self) -> bool {
        matches!(self, Self::Note | Self::Value)
    }
}

#[derive(Default)]
pub struct Editor {
    text: Secret,
    cursor: usize,
    anchor: usize,
    pub scroll: Option<usize>,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Move {
    Left,
    Right,
    Home,
    End,
    Up,
    Down,
}

impl Editor {
    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn cursor(&self) -> usize {
        self.cursor
    }

    pub fn selection(&self) -> Range<usize> {
        self.cursor.min(self.anchor)..self.cursor.max(self.anchor)
    }

    pub fn selected(&self) -> &str {
        &self.text[self.selection()]
    }

    pub fn clear(&mut self) {
        self.text.zeroize();
        self.cursor = 0;
        self.anchor = 0;
        self.scroll = None;
    }

    pub fn place(&mut self, offset: usize, extend: bool) {
        self.scroll = None;
        self.cursor = self.text.floor_char_boundary(offset);
        if !extend {
            self.anchor = self.cursor;
        }
    }

    pub fn select_all(&mut self) {
        self.anchor = 0;
        self.scroll = None;
        self.cursor = self.text.len();
    }

    pub fn set(&mut self, text: &str, field: Field) -> Result<(), &'static str> {
        self.select_all();
        self.insert(text, field)
    }

    pub fn insert(&mut self, text: &str, field: Field) -> Result<(), &'static str> {
        if text.contains('\0') || (!field.multiline() && text.chars().any(char::is_control)) {
            return Err("此处只接受单行文本，请检查换行和控制字符。");
        }
        let selection = self.selection();
        if self.text.len() - selection.len() + text.len() > field.limit() {
            return Err(match field {
                Field::Name | Field::Search => "键名和搜索词最多 256 字节。",
                Field::Username => "登录账号最多 256 字节。",
                Field::Websites => "网址列表过长，请只保留网站来源。",
                Field::Value => "值最多 64 KiB，本次输入未写入。",
                Field::Note => "备注最多 2048 字节。",
                _ => "主密码最多 1024 字节。",
            });
        }
        // Reserve once per input. Reallocation would leave a copy of the old buffer.
        if self.text.capacity() < field.limit() {
            let extra = field.limit() - self.text.len();
            self.text.reserve_exact(extra);
        }
        let end = selection.start + text.len();
        self.text.replace_range(selection, text);
        self.place(end, false);
        Ok(())
    }

    pub fn erase(&mut self, backwards: bool, by_word: bool) {
        if self.selection().is_empty() {
            let direction = if backwards { Move::Left } else { Move::Right };
            self.navigate(direction, true, by_word);
        }
        let selection = self.selection();
        let start = selection.start;
        self.text.replace_range(selection, "");
        self.place(start, false);
    }

    pub fn navigate(&mut self, movement: Move, extend: bool, control: bool) {
        let range = self.selection();
        let dest = if !range.is_empty() && !extend && movement == Move::Left {
            range.start
        } else if !range.is_empty() && !extend && movement == Move::Right {
            range.end
        } else {
            let before = &self.text[..self.cursor];
            let after = &self.text[self.cursor..];
            match movement {
                Move::Left if control => before
                    .split_word_bound_indices()
                    .rev()
                    .find(|(_, s)| !s.trim().is_empty())
                    .map_or(0, |(i, _)| i),
                Move::Right if control => after
                    .split_word_bound_indices()
                    .find(|(_, s)| !s.trim().is_empty())
                    .map_or(self.text.len(), |(i, s)| self.cursor + i + s.len()),
                Move::Left => before.grapheme_indices(true).next_back().map_or(0, |(i, _)| i),
                Move::Right => self.cursor + after.graphemes(true).next().map_or(0, str::len),
                Move::Home if control => 0,
                Move::End if control => self.text.len(),
                Move::Home => before.rfind('\n').map_or(0, |i| i + 1),
                Move::End => self.cursor + after.find(['\r', '\n']).unwrap_or(after.len()),
                Move::Up | Move::Down => self.adjacent_line(movement),
            }
        };
        self.place(dest, extend);
    }

    fn adjacent_line(&self, movement: Move) -> usize {
        let before = &self.text[..self.cursor];
        let start = before.rfind('\n').map_or(0, |i| i + 1);
        let column = self.text[start..self.cursor].graphemes(true).count();
        let next = if movement == Move::Up {
            if start == 0 {
                return 0;
            }
            self.text[..start - 1].rfind('\n').map_or(0, |i| i + 1)
        } else {
            let Some(i) = self.text[self.cursor..].find('\n') else {
                return self.text.len();
            };
            self.cursor + i + 1
        };
        let line = self.text[next..].split(['\r', '\n']).next().unwrap_or_default();
        next + line.grapheme_indices(true).nth(column).map_or(line.len(), |(i, _)| i)
    }
}
