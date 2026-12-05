//! What a user signs up and logs in with: an email address and a password
//! (Auth and sign-up, #14).

use std::fmt;

/// The fewest characters a password may have.
pub const PASSWORD_MIN_CHARS: usize = 8;
/// The most characters a password may have.
pub const PASSWORD_MAX_CHARS: usize = 128;

/// The longest email address we store, in bytes (RFC 5321's limit for a path).
const EMAIL_MAX_BYTES: usize = 254;

/// An email address as stored: trimmed and lowercased, with any `+` tag kept as
/// typed, so `Me+Gym@X.com` and `me+gym@x.com` are one address and
/// `me@x.com` is another. It is never verified and never sent to.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Email(String);

/// Why an email address was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EmailError {
    /// Nothing that looks like `someone@example.com`.
    Malformed,
    /// Longer than any real address.
    TooLong,
}

impl Email {
    /// Normalizes `input` and checks it lightly: exactly one `@`, something
    /// before it, and a domain with a dot that neither starts nor ends it. No
    /// whitespace inside.
    pub fn parse(input: &str) -> Result<Self, EmailError> {
        let email = input.trim().to_lowercase();
        if email.len() > EMAIL_MAX_BYTES {
            return Err(EmailError::TooLong);
        }
        let Some((local, domain)) = email.split_once('@') else {
            return Err(EmailError::Malformed);
        };
        let well_formed = !local.is_empty()
            && !domain.contains('@')
            && domain.contains('.')
            && !domain.starts_with('.')
            && !domain.ends_with('.')
            && !email.chars().any(char::is_whitespace);
        if well_formed {
            Ok(Self(email))
        } else {
            Err(EmailError::Malformed)
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Email {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Why a new password was refused. Any characters are allowed: there are no
/// rules about character types and no breached-password check.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PasswordError {
    /// Fewer than [`PASSWORD_MIN_CHARS`] characters.
    TooShort,
    /// More than [`PASSWORD_MAX_CHARS`] characters.
    TooLong,
}

/// Checks a new password's length in characters, not bytes, so a password of
/// eight accented letters is long enough.
pub fn check_new_password(password: &str) -> Result<(), PasswordError> {
    let chars = password.chars().count();
    if chars < PASSWORD_MIN_CHARS {
        Err(PasswordError::TooShort)
    } else if chars > PASSWORD_MAX_CHARS {
        Err(PasswordError::TooLong)
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn emails_are_trimmed_and_lowercased_with_plus_tags_kept() {
        for (input, stored) in [
            ("me@example.com", "me@example.com"),
            ("  Me@Example.COM\n", "me@example.com"),
            ("Me+Gym@x.co", "me+gym@x.co"),
            ("first.last@sub.example.org", "first.last@sub.example.org"),
            ("ÉMILE@example.fr", "émile@example.fr"),
        ] {
            assert_eq!(
                Email::parse(input).map(|e| e.0),
                Ok(stored.to_owned()),
                "{input}"
            );
        }
    }

    #[test]
    fn malformed_emails_are_refused() {
        for input in [
            "",
            "   ",
            "me",
            "me@",
            "@example.com",
            "me@example",
            "me@.com",
            "me@example.",
            "me@@example.com",
            "me@ex@ample.com",
            "m e@example.com",
            "me@exa mple.com",
        ] {
            assert_eq!(Email::parse(input), Err(EmailError::Malformed), "{input:?}");
        }
    }

    #[test]
    fn overlong_emails_are_refused() {
        let local = "a".repeat(EMAIL_MAX_BYTES);
        assert_eq!(
            Email::parse(&format!("{local}@example.com")),
            Err(EmailError::TooLong)
        );
        let fits = format!("{}@example.com", "a".repeat(EMAIL_MAX_BYTES - 12));
        assert!(Email::parse(&fits).is_ok());
    }

    #[test]
    fn passwords_are_8_to_128_characters() {
        for (password, expected) in [
            ("", Err(PasswordError::TooShort)),
            ("1234567", Err(PasswordError::TooShort)),
            ("12345678", Ok(())),
            ("éééééééé", Ok(())),
            (&"x".repeat(128), Ok(())),
            (&"x".repeat(129), Err(PasswordError::TooLong)),
        ] {
            assert_eq!(check_new_password(password), expected, "{password:?}");
        }
    }

    #[test]
    fn password_whitespace_counts() {
        assert_eq!(check_new_password("        "), Ok(()));
    }
}
