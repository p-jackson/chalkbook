use std::ops::Range;

pub(super) struct Found {
    pub(super) bytes: Range<usize>,
    pub(super) outer_doc: bool,
}

pub(super) struct Cursor<'a> {
    text: &'a str,
    pub(super) pos: usize,
    pub(super) found: Vec<Found>,
}

impl<'a> Cursor<'a> {
    pub(super) fn new(text: &'a str) -> Self {
        Self {
            text,
            pos: 0,
            found: Vec::new(),
        }
    }

    pub(super) fn done(&self) -> bool {
        self.pos >= self.text.len()
    }

    pub(super) fn peek(&self) -> Option<u8> {
        self.peek_at(0)
    }

    pub(super) fn peek_at(&self, offset: usize) -> Option<u8> {
        self.text.as_bytes().get(self.pos + offset).copied()
    }

    pub(super) fn previous(&self) -> Option<u8> {
        self.pos
            .checked_sub(1)
            .and_then(|index| self.text.as_bytes().get(index).copied())
    }

    pub(super) fn rest(&self) -> &'a str {
        self.text.get(self.pos..).unwrap_or_default()
    }

    pub(super) fn since(&self, start: usize) -> &'a str {
        self.text.get(start..self.pos).unwrap_or_default()
    }

    pub(super) fn starts_with(&self, prefix: &str) -> bool {
        self.rest().starts_with(prefix)
    }

    pub(super) fn bump(&mut self, bytes: usize) {
        self.pos = (self.pos + bytes).min(self.text.len());
    }

    pub(super) fn bump_char(&mut self) {
        let width = self.rest().chars().next().map_or(1, char::len_utf8);
        self.bump(width);
    }

    pub(super) fn skip_past(&mut self, terminator: &str) {
        match self.rest().find(terminator) {
            Some(index) => self.bump(index + terminator.len()),
            None => self.pos = self.text.len(),
        }
    }

    pub(super) fn skip_to_line_end(&mut self) {
        match self.rest().find('\n') {
            Some(index) => self.bump(index),
            None => self.pos = self.text.len(),
        }
    }

    pub(super) fn skip_quoted(&mut self, quote: u8, backslash_escapes: bool) {
        self.bump(1);
        while let Some(byte) = self.peek() {
            if backslash_escapes && byte == b'\\' {
                self.bump(1);
                self.bump_char();
            } else if byte == quote {
                self.bump(1);
                return;
            } else {
                self.bump(1);
            }
        }
    }

    pub(super) fn line_comment(&mut self, outer_doc: bool) {
        let start = self.pos;
        self.skip_to_line_end();
        self.record(start, outer_doc);
    }

    pub(super) fn block_comment(&mut self, outer_doc: bool) {
        let start = self.pos;
        self.bump(2);
        self.skip_past("*/");
        self.record(start, outer_doc);
    }

    pub(super) fn record(&mut self, start: usize, outer_doc: bool) {
        self.found.push(Found {
            bytes: start..self.pos,
            outer_doc,
        });
    }
}

pub(super) fn is_word_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'$' || !byte.is_ascii()
}

#[cfg(test)]
pub(super) fn texts(text: &str, found: &[Found]) -> Vec<String> {
    found
        .iter()
        .map(|found| {
            let body = text.get(found.bytes.clone()).unwrap_or_default();
            if found.outer_doc {
                format!("doc {body}")
            } else {
                body.to_owned()
            }
        })
        .collect()
}
