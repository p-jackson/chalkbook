use domain::name::{NAME_MAX_CHARS, NameError};

pub(crate) fn text(error: NameError) -> String {
    match error {
        NameError::Blank => "Enter a name".to_owned(),
        NameError::TooLong => format!("Name must be at most {NAME_MAX_CHARS} characters"),
    }
}
