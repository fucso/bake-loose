use crate::domain::errors::image_error::Error;

pub const MAX_IMAGES_PER_TARGET: usize = 10;

/// `count` は追加する前の枚数
pub fn validate(count: usize) -> Result<(), Error> {
    if count >= MAX_IMAGES_PER_TARGET {
        return Err(Error::LimitExceeded);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_allows_up_to_the_tenth_image() {
        assert_eq!(validate(0), Ok(()));
        assert_eq!(validate(9), Ok(()));
        assert_eq!(validate(10), Err(Error::LimitExceeded));
        assert_eq!(validate(11), Err(Error::LimitExceeded));
    }
}
