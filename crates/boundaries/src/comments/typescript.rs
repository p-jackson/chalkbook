use super::cursor::{Cursor, Found, is_word_byte};

const KEYWORDS_BEFORE_AN_EXPRESSION: [&str; 14] = [
    "return",
    "typeof",
    "instanceof",
    "in",
    "of",
    "new",
    "delete",
    "void",
    "throw",
    "case",
    "do",
    "else",
    "yield",
    "await",
];

pub(super) fn comments(text: &str) -> Vec<Found> {
    let mut cursor = Cursor::new(text);
    code(&mut cursor, false);
    cursor.found
}

fn code(cursor: &mut Cursor<'_>, inside_template: bool) {
    let mut depth = 0_usize;
    let mut regex_allowed = true;
    while let Some(byte) = cursor.peek() {
        match byte {
            b'/' if cursor.peek_at(1) == Some(b'/') => cursor.line_comment(false),
            b'/' if cursor.peek_at(1) == Some(b'*') => cursor.block_comment(false),
            b'/' if regex_allowed => {
                regex(cursor);
                regex_allowed = false;
            }
            b'\'' | b'"' => {
                cursor.skip_quoted(byte, true);
                regex_allowed = false;
            }
            b'`' => {
                template(cursor);
                regex_allowed = false;
            }
            b'{' => {
                depth += 1;
                cursor.bump(1);
                regex_allowed = true;
            }
            b'}' => {
                if inside_template && depth == 0 {
                    cursor.bump(1);
                    return;
                }
                depth = depth.saturating_sub(1);
                cursor.bump(1);
                regex_allowed = false;
            }
            b')' | b']' => {
                cursor.bump(1);
                regex_allowed = false;
            }
            _ if is_word_byte(byte) => {
                let start = cursor.pos;
                while cursor.peek().is_some_and(is_word_byte) {
                    cursor.bump(1);
                }
                regex_allowed = KEYWORDS_BEFORE_AN_EXPRESSION.contains(&cursor.since(start));
            }
            _ if byte.is_ascii_whitespace() => cursor.bump(1),
            _ => {
                cursor.bump(1);
                regex_allowed = true;
            }
        }
    }
}

fn template(cursor: &mut Cursor<'_>) {
    cursor.bump(1);
    while let Some(byte) = cursor.peek() {
        match byte {
            b'\\' => {
                cursor.bump(1);
                cursor.bump_char();
            }
            b'`' => {
                cursor.bump(1);
                return;
            }
            b'$' if cursor.peek_at(1) == Some(b'{') => {
                cursor.bump(2);
                code(cursor, true);
            }
            _ => cursor.bump(1),
        }
    }
}

fn regex(cursor: &mut Cursor<'_>) {
    cursor.bump(1);
    let mut in_class = false;
    while let Some(byte) = cursor.peek() {
        match byte {
            b'\\' => {
                cursor.bump(1);
                cursor.bump_char();
            }
            b'[' => {
                in_class = true;
                cursor.bump(1);
            }
            b']' => {
                in_class = false;
                cursor.bump(1);
            }
            b'/' if !in_class => {
                cursor.bump(1);
                break;
            }
            b'\n' => return,
            _ => cursor.bump(1),
        }
    }
    while cursor.peek().is_some_and(is_word_byte) {
        cursor.bump(1);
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
    fn line_block_and_directive_comments_are_found() {
        let text =
            "// eslint-disable-next-line\nconst a = 1; /* b */\n/** doc */\n// @ts-expect-error\n";
        assert_eq!(
            found(text),
            [
                "// eslint-disable-next-line",
                "/* b */",
                "/** doc */",
                "// @ts-expect-error"
            ]
        );
    }

    #[test]
    fn markers_inside_strings_templates_and_regexes_are_not_comments() {
        let text = r#"
            const url = "https://example.test";
            const single = 'a // b';
            const template = `http://${host}/* ${"//"} */`;
            const regex = /\/\/|\/\*/g;
            const classy = /[/]/;
            if (x) return /a\/b/.test(y);
        "#;
        assert_eq!(found(text), Vec::<String>::new());
    }

    #[test]
    fn comments_inside_template_expressions_are_found() {
        assert_eq!(found("`a ${b /* c */} d`"), ["/* c */"]);
    }

    #[test]
    fn division_is_not_a_regex() {
        let text = "const half = total / 2; const ratio = (a) / b; // c\n";
        assert_eq!(found(text), ["// c"]);
    }
}
