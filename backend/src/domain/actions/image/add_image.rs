use crate::domain::models::image::{Image, ImageTarget};
use crate::domain::validators::image::{image_content_validator, image_count_validator};

pub use crate::domain::errors::image_error::Error;

pub struct Command<'a> {
    pub bytes: &'a [u8],
    /// 追加する前の、対象の画像の枚数
    pub image_count: usize,
}

/// 対象に依らない検査。use_case が DB に問い合わせる前にも呼ぶ
pub fn validate_content(bytes: &[u8]) -> Result<(), Error> {
    image_content_validator::validate(bytes)
}

/// 画像は完了した Trial・Step にも追加できるので、完了の状態は見ない
pub fn validate(command: &Command) -> Result<(), Error> {
    validate_content(command.bytes)?;
    image_count_validator::validate(command.image_count)?;
    Ok(())
}

pub fn run(target: ImageTarget, command: Command) -> Result<Image, Error> {
    validate(&command)?;
    Ok(Image::new(target))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::models::trial::TrialId;
    use crate::domain::validators::image::test_jpeg::jpeg;

    fn run_with(bytes: &[u8], image_count: usize) -> Result<Image, Error> {
        run(
            ImageTarget::Trial(TrialId::new()),
            Command { bytes, image_count },
        )
    }

    #[test]
    fn test_run_returns_image_for_target() {
        let target = ImageTarget::Trial(TrialId::new());
        let bytes = jpeg(10, 10);

        let image = run(
            target.clone(),
            Command {
                bytes: &bytes,
                image_count: 9,
            },
        )
        .unwrap();

        assert_eq!(image.target(), &target);
    }

    #[test]
    fn test_run_applies_content_validator() {
        assert_eq!(run_with(b"text", 0), Err(Error::InvalidFormat));
    }

    #[test]
    fn test_run_applies_count_validator() {
        assert_eq!(run_with(&jpeg(10, 10), 10), Err(Error::LimitExceeded));
    }
}
