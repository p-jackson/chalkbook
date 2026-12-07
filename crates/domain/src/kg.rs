use crate::model::Kg;

const MAX_DECIMALS: usize = 2;

/// Reads a weight typed in kg: digits with at most two decimals, more than zero
/// in total. Surrounding whitespace is ignored, and the decimal separator can be
/// a comma, since that's the key some phones' decimal keypads have.
pub fn parse(input: &str) -> Option<Kg> {
    let input = input.trim();
    let (whole, decimals) = input.split_once(['.', ',']).unwrap_or((input, ""));
    let all_digits = whole
        .chars()
        .chain(decimals.chars())
        .all(|ch| ch.is_ascii_digit());
    let no_digits = whole.is_empty() && decimals.is_empty();
    if !all_digits || no_digits || decimals.len() > MAX_DECIMALS {
        return None;
    }
    let grams = format!("{whole}{decimals:0<3}").parse().ok()?;
    Kg::from_grams(grams)
}

#[cfg(test)]
mod tests {
    use super::{Kg, parse};

    #[test]
    fn weights_are_read_as_grams() {
        for (input, grams) in [
            ("1", 1_000),
            ("1.25", 1_250),
            ("102.5", 102_500),
            ("102.50", 102_500),
            ("100.05", 100_050),
            ("0.01", 10),
            (".5", 500),
            ("2.", 2_000),
            ("007", 7_000),
            (" 2,5\n", 2_500),
        ] {
            assert_eq!(parse(input).map(Kg::grams), Some(grams), "{input:?}");
        }
    }

    #[test]
    fn anything_else_is_refused() {
        for input in [
            "",
            " ",
            ".",
            "0",
            "0.00",
            "-1",
            "+1",
            "1.255",
            "1.250",
            "1.2.5",
            "1,000.5",
            "1 000",
            "1e3",
            "2.5kg",
            "heavy",
            "٣",
            "99999999999999999999",
        ] {
            assert_eq!(parse(input), None, "{input:?}");
        }
    }

    #[test]
    fn what_is_shown_reads_back_the_same() {
        for input in ["0.01", "1.25", "20", "102.5"] {
            assert_eq!(
                parse(input).map(|kg| kg.to_string()).as_deref(),
                Some(input)
            );
        }
    }
}
