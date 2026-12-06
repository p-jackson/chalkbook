use super::cursor::{Cursor, Found};

pub(super) fn comments(text: &str) -> Vec<Found> {
    let mut cursor = Cursor::new(text);
    while let Some(byte) = cursor.peek() {
        match byte {
            b'/' if cursor.peek_at(1) == Some(b'*') => cursor.block_comment(false),
            b'\'' | b'"' => cursor.skip_quoted(byte, true),
            b'u' if cursor.starts_with("url(") && !follows_a_name(&cursor) => {
                unquoted_url(&mut cursor);
            }
            _ => cursor.bump(1),
        }
    }
    cursor.found
}

fn follows_a_name(cursor: &Cursor<'_>) -> bool {
    cursor
        .previous()
        .is_some_and(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
}

fn unquoted_url(cursor: &mut Cursor<'_>) {
    cursor.bump(4);
    while cursor.peek().is_some_and(|byte| byte.is_ascii_whitespace()) {
        cursor.bump(1);
    }
    if matches!(cursor.peek(), Some(b'\'' | b'"')) {
        return;
    }
    while let Some(byte) = cursor.peek() {
        cursor.bump(1);
        if byte == b'\\' {
            cursor.bump_char();
        } else if byte == b')' {
            return;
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
    fn block_comments_are_found() {
        assert_eq!(
            found("/* a\nb */\n.x { color: red; } /* c */\n"),
            ["/* a\nb */", "/* c */"]
        );
    }

    #[test]
    fn markers_inside_strings_and_urls_are_not_comments() {
        let text = ".a { content: \"/* x */\"; background: url(https://example.test/*/a.png); }\n\
                    .b { background: url('/*'); }\n";
        assert_eq!(found(text), Vec::<String>::new());
    }
}
