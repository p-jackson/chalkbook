/// The most characters a name may have.
pub const NAME_MAX_CHARS: usize = 100;

/// Why a name was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NameError {
    /// Nothing but whitespace.
    Blank,
    /// More than [`NAME_MAX_CHARS`] characters.
    TooLong,
}

pub(crate) fn collapse_whitespace(input: &str) -> String {
    input.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub(crate) fn normalize(input: &str) -> Result<String, NameError> {
    let name = collapse_whitespace(input);
    if name.is_empty() {
        Err(NameError::Blank)
    } else if name.chars().count() > NAME_MAX_CHARS {
        Err(NameError::TooLong)
    } else {
        Ok(name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_trimmed_and_their_whitespace_collapsed() {
        for (input, stored) in [
            ("Squat", "Squat"),
            ("  Paused   Squat\n", "Paused Squat"),
            ("Paused\t\u{a0}Squat", "Paused Squat"),
            ("développé couché", "développé couché"),
        ] {
            assert_eq!(normalize(input).as_deref(), Ok(stored), "{input:?}");
        }
    }

    #[test]
    fn blank_names_are_refused() {
        for input in ["", "   ", "\n\t"] {
            assert_eq!(normalize(input), Err(NameError::Blank), "{input:?}");
        }
    }

    #[test]
    fn names_are_at_most_100_characters_once_collapsed() {
        let longest = "é".repeat(NAME_MAX_CHARS);
        assert!(normalize(&format!("  {longest}  ")).is_ok());
        assert_eq!(normalize(&format!("{longest}x")), Err(NameError::TooLong));
    }
}
