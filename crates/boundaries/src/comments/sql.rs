use super::cursor::{Cursor, Found};

pub(super) fn comments(text: &str) -> Vec<Found> {
    let mut cursor = Cursor::new(text);
    while let Some(byte) = cursor.peek() {
        match byte {
            b'-' if cursor.peek_at(1) == Some(b'-') => cursor.line_comment(false),
            b'/' if cursor.peek_at(1) == Some(b'*') => cursor.block_comment(false),
            b'\'' | b'"' | b'`' => cursor.skip_quoted(byte, false),
            b'[' => cursor.skip_quoted(b']', false),
            _ => cursor.bump(1),
        }
    }
    cursor.found
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::comments::cursor::texts;

    fn found(text: &str) -> Vec<String> {
        texts(text, &comments(text))
    }

    #[test]
    fn line_and_block_comments_are_found() {
        let text = "-- a\nCREATE TABLE t (id INTEGER) STRICT; /* b\nc */\n";
        assert_eq!(found(text), ["-- a", "/* b\nc */"]);
    }

    #[test]
    fn markers_inside_strings_and_identifiers_are_not_comments() {
        let text =
            "SELECT '--', 'it''s -- fine', \"a--b\", `/*`, [x--y] FROM t WHERE a - -1 = 0;\n";
        assert_eq!(found(text), Vec::<String>::new());
    }
}
