use super::cursor::{Cursor, Found, is_word_byte};

pub(super) fn comments(text: &str) -> Vec<Found> {
    let mut cursor = Cursor::new(text);
    while let Some(byte) = cursor.peek() {
        match byte {
            b'/' if cursor.peek_at(1) == Some(b'/') => {
                let outer_doc = cursor.starts_with("///") && !cursor.starts_with("////");
                cursor.line_comment(outer_doc);
            }
            b'/' if cursor.peek_at(1) == Some(b'*') => block_comment(&mut cursor),
            b'"' => cursor.skip_quoted(b'"', true),
            b'\'' => char_or_lifetime(&mut cursor),
            _ if is_word_byte(byte) => word(&mut cursor),
            _ => cursor.bump(1),
        }
    }
    cursor.found
}

fn block_comment(cursor: &mut Cursor<'_>) {
    let start = cursor.pos;
    let outer_doc =
        cursor.starts_with("/**") && !cursor.starts_with("/***") && !cursor.starts_with("/**/");
    cursor.bump(2);
    let mut depth = 1_usize;
    while depth > 0 && !cursor.done() {
        if cursor.starts_with("/*") {
            depth += 1;
            cursor.bump(2);
        } else if cursor.starts_with("*/") {
            depth -= 1;
            cursor.bump(2);
        } else {
            cursor.bump(1);
        }
    }
    cursor.record(start, outer_doc);
}

fn char_or_lifetime(cursor: &mut Cursor<'_>) {
    if cursor.peek_at(1) == Some(b'\\') {
        cursor.skip_quoted(b'\'', true);
        return;
    }
    let width = cursor
        .rest()
        .get(1..)
        .and_then(|rest| rest.chars().next())
        .map_or(1, char::len_utf8);
    if cursor.peek_at(1 + width) == Some(b'\'') {
        cursor.bump(2 + width);
    } else {
        cursor.bump(1);
    }
}

fn word(cursor: &mut Cursor<'_>) {
    let start = cursor.pos;
    while cursor.peek().is_some_and(is_word_byte) {
        cursor.bump(1);
    }
    match (cursor.since(start), cursor.peek()) {
        ("r" | "br" | "cr", Some(b'"' | b'#')) => raw_string(cursor),
        ("b" | "c", Some(b'"')) => cursor.skip_quoted(b'"', true),
        ("b", Some(b'\'')) => cursor.skip_quoted(b'\'', true),
        _ => {}
    }
}

fn raw_string(cursor: &mut Cursor<'_>) {
    let hashes = cursor
        .rest()
        .bytes()
        .take_while(|byte| *byte == b'#')
        .count();
    if cursor.peek_at(hashes) != Some(b'"') {
        return;
    }
    cursor.bump(hashes + 1);
    let terminator = format!("\"{}", "#".repeat(hashes));
    cursor.skip_past(&terminator);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::comments::cursor::texts;

    fn found(text: &str) -> Vec<String> {
        texts(text, &comments(text))
    }

    #[test]
    fn every_kind_of_comment_is_found() {
        let text = "// plain\n//! inner\n/// outer\n//// four slashes\nfn f() {} // trailing\n\
                    /* block */ /*! inner block */ /** outer block */ /***/ /**/\n";
        assert_eq!(
            found(text),
            [
                "// plain",
                "//! inner",
                "doc /// outer",
                "//// four slashes",
                "// trailing",
                "/* block */",
                "/*! inner block */",
                "doc /** outer block */",
                "/***/",
                "/**/",
            ]
        );
    }

    #[test]
    fn block_comments_nest() {
        assert_eq!(found("/* a /* b */ c */ fn f() {}"), ["/* a /* b */ c */"]);
    }

    #[test]
    fn markers_inside_strings_are_not_comments() {
        let text = r##"
            let url = "https://example.test/*";
            let escaped = "quote \" // still a string";
            let raw = r#"a "// b" /* c"#;
            let raw_bytes = br"// \"#;
            let bytes = b"//";
            let c_string = c"/*";
            let byte = b'/';
            let slash = '/';
            let quote = '"';
            let escaped_quote = '\'';
            let unicode = 'é';
        "##;
        assert_eq!(found(text), Vec::<String>::new());
    }

    #[test]
    fn lifetimes_and_raw_identifiers_are_not_strings() {
        let text =
            "fn f<'a>(x: &'a str) -> &'a str { 'outer: loop { break 'outer; } r#match } // c";
        assert_eq!(found(text), ["// c"]);
    }
}
