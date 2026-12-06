use super::cursor::{Cursor, Found};

enum BlockScalar {
    None,
    Opened { parent_indent: usize },
    Content { indent: usize },
}

pub(super) fn comments(text: &str) -> Vec<Found> {
    let mut cursor = Cursor::new(text);
    let mut block = BlockScalar::None;
    while !cursor.done() {
        let line = cursor.rest().split('\n').next().unwrap_or_default();
        let indent = line.bytes().take_while(|byte| *byte == b' ').count();
        let blank = line.trim().is_empty();
        let in_block = match block {
            BlockScalar::None => false,
            BlockScalar::Opened { parent_indent } => {
                if blank {
                    true
                } else if indent > parent_indent {
                    block = BlockScalar::Content { indent };
                    true
                } else {
                    false
                }
            }
            BlockScalar::Content { indent: content } => blank || indent >= content,
        };
        if in_block {
            cursor.skip_to_line_end();
        } else {
            block = BlockScalar::None;
            cursor.bump(indent);
            if line_tokens(&mut cursor) {
                block = BlockScalar::Opened {
                    parent_indent: indent,
                };
            }
        }
        cursor.bump(1);
    }
    cursor.found
}

fn line_tokens(cursor: &mut Cursor<'_>) -> bool {
    let mut scalar_start = true;
    let mut after_space = true;
    let mut opens_block = false;
    while let Some(byte) = cursor.peek() {
        let next_is_space = cursor
            .peek_at(1)
            .is_none_or(|next| next.is_ascii_whitespace());
        match byte {
            b'\n' => break,
            b'#' if after_space => {
                cursor.line_comment(false);
                break;
            }
            b' ' | b'\t' => {
                after_space = true;
                cursor.bump(1);
                continue;
            }
            b'\'' if scalar_start => single_quoted(cursor),
            b'"' if scalar_start => cursor.skip_quoted(b'"', true),
            b'|' | b'>' if scalar_start => {
                cursor.bump(1);
                while cursor
                    .peek()
                    .is_some_and(|byte| byte == b'+' || byte == b'-' || byte.is_ascii_digit())
                {
                    cursor.bump(1);
                }
                opens_block = true;
            }
            b'-' | b'?' | b':' if next_is_space => {
                cursor.bump(1);
                scalar_start = true;
                after_space = false;
                continue;
            }
            b'[' | b'{' | b',' => {
                cursor.bump(1);
                scalar_start = true;
                after_space = false;
                continue;
            }
            _ => cursor.bump(1),
        }
        scalar_start = false;
        after_space = false;
    }
    opens_block
}

fn single_quoted(cursor: &mut Cursor<'_>) {
    cursor.bump(1);
    while let Some(byte) = cursor.peek() {
        cursor.bump(1);
        if byte == b'\'' {
            if cursor.peek() == Some(b'\'') {
                cursor.bump(1);
            } else {
                return;
            }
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
        let text = "# a\non:\n  push: # b\n    branches: [main] # c\n";
        assert_eq!(found(text), ["# a", "# b", "# c"]);
    }

    #[test]
    fn markers_inside_scalars_are_not_comments() {
        let text = "a: 'it''s # not'\nb: \"# not \\\" #\"\nc: issue#42\nd: [\"#\", '#']\n";
        assert_eq!(found(text), Vec::<String>::new());
    }

    #[test]
    fn block_scalars_are_content_until_the_indent_drops() {
        let text = "steps:\n  - run: | # a\n      echo # not a comment\n\n      echo\n    shell: bash # b\n  # c\n";
        assert_eq!(found(text), ["# a", "# b", "# c"]);
    }
}
