use super::cursor::{Cursor, Found};

pub(super) fn comments(text: &str) -> Vec<Found> {
    let mut cursor = Cursor::new(text);
    while let Some(byte) = cursor.peek() {
        match byte {
            b'#' => cursor.line_comment(false),
            b'"' if cursor.starts_with("\"\"\"") => multi_line_basic(&mut cursor),
            b'\'' if cursor.starts_with("'''") => {
                cursor.bump(3);
                cursor.skip_past("'''");
            }
            b'"' => cursor.skip_quoted(b'"', true),
            b'\'' => cursor.skip_quoted(b'\'', false),
            _ => cursor.bump(1),
        }
    }
    cursor.found
}

fn multi_line_basic(cursor: &mut Cursor<'_>) {
    cursor.bump(3);
    while !cursor.done() {
        if cursor.peek() == Some(b'\\') {
            cursor.bump(1);
            cursor.bump_char();
        } else if cursor.starts_with("\"\"\"") {
            cursor.bump(3);
            while cursor.peek() == Some(b'"') {
                cursor.bump(1);
            }
            return;
        } else {
            cursor.bump(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::comments::cursor::texts;

    fn found(text: &str) -> Vec<String> {
        texts(text, &comments(text))
    }

    #[test]
    fn whole_line_and_trailing_comments_are_found() {
        let text = "# a\n[package]\nname = \"x\" # b\n";
        assert_eq!(found(text), ["# a", "# b"]);
    }

    #[test]
    fn markers_inside_strings_are_not_comments() {
        let text = "a = \"#1 \\\" #\"\nb = 'C:\\#'\nc = \"\"\"\n# not a comment\n\"\"\"\nd = '''\n# nor this\n'''\n";
        assert_eq!(found(text), Vec::<String>::new());
    }
}
