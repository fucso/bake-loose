use crate::domain::errors::trial_error::Error;

const MAX_NAME_LENGTH: usize = 100;

pub fn validate(name: Option<&str>) -> Result<(), Error> {
    let Some(name) = name else {
        return Ok(());
    };
    if name.trim().is_empty() {
        return Err(Error::EmptyTrialName);
    }
    if name.chars().count() > MAX_NAME_LENGTH {
        return Err(Error::TrialNameTooLong {
            max: MAX_NAME_LENGTH,
            actual: name.chars().count(),
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_validate_name() {
        let cases = vec![
            (None, Ok(())),
            (Some("焼成温度検証".to_string()), Ok(())),
            (Some("a".repeat(MAX_NAME_LENGTH)), Ok(())),
            (Some("".to_string()), Err(Error::EmptyTrialName)),
            (Some("   ".to_string()), Err(Error::EmptyTrialName)),
            (
                Some("a".repeat(MAX_NAME_LENGTH + 1)),
                Err(Error::TrialNameTooLong {
                    max: MAX_NAME_LENGTH,
                    actual: MAX_NAME_LENGTH + 1,
                }),
            ),
        ];

        for (name, expected) in cases {
            assert_eq!(validate(name.as_deref()), expected);
        }
    }
}
