use crate::domain::errors::trial_error::Error;
use crate::domain::models::trial_review::{MAX_RATING, MIN_RATING};

pub fn validate_rating(rating: i32) -> Result<u8, Error> {
    if !(MIN_RATING..=MAX_RATING).contains(&rating) {
        return Err(Error::RatingOutOfRange);
    }
    Ok(rating as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_accepts_zero_to_five() {
        for rating in 0..=5 {
            assert_eq!(validate_rating(rating), Ok(rating as u8));
        }
    }

    #[test]
    fn test_rejects_out_of_range() {
        assert_eq!(validate_rating(-1), Err(Error::RatingOutOfRange));
        assert_eq!(validate_rating(6), Err(Error::RatingOutOfRange));
    }
}
