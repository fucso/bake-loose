use crate::domain::errors::image_error;
use crate::domain::validators::image::image_content_validator::{MAX_BYTES, MAX_LONG_EDGE};
use crate::domain::validators::image::image_count_validator::MAX_IMAGES_PER_TARGET;
use crate::presentation::graphql::error::common::{GraphQLError, UserFacingError};
use crate::presentation::graphql::error::factory::{internal_error, not_found};
use crate::use_case::image::{add_image, list_images, remove_image};

impl UserFacingError for image_error::Error {
    fn to_user_facing(&self) -> GraphQLError {
        match self {
            image_error::Error::InvalidFormat => {
                GraphQLError::new("JPEG形式の画像を選んでください", "IMAGE_INVALID_FORMAT")
            }
            image_error::Error::TooLarge => GraphQLError::new(
                format!("画像は{}MB以下にしてください", MAX_BYTES / (1024 * 1024)),
                "IMAGE_TOO_LARGE",
            ),
            image_error::Error::DimensionsTooLarge => GraphQLError::new(
                format!("画像の長辺は{MAX_LONG_EDGE}px以下にしてください"),
                "IMAGE_DIMENSIONS_TOO_LARGE",
            ),
            image_error::Error::ContainsLocation => GraphQLError::new(
                "位置情報を含む画像は追加できません",
                "IMAGE_CONTAINS_LOCATION",
            ),
            image_error::Error::LimitExceeded => GraphQLError::new(
                format!("画像は{MAX_IMAGES_PER_TARGET}枚まで追加できます"),
                "IMAGE_LIMIT_EXCEEDED",
            ),
        }
    }
}

impl UserFacingError for add_image::Error {
    fn to_user_facing(&self) -> GraphQLError {
        match self {
            add_image::Error::TrialNotFound => not_found("Trial"),
            add_image::Error::StepNotFound => not_found("Step"),
            add_image::Error::Domain(e) => e.to_user_facing(),
            add_image::Error::Infrastructure(e) => internal_error(e),
        }
    }
}

impl UserFacingError for remove_image::Error {
    fn to_user_facing(&self) -> GraphQLError {
        match self {
            remove_image::Error::NotFound => not_found("画像"),
            remove_image::Error::Infrastructure(e) => internal_error(e),
        }
    }
}

impl UserFacingError for list_images::Error {
    fn to_user_facing(&self) -> GraphQLError {
        match self {
            list_images::Error::Infrastructure(e) => internal_error(e),
        }
    }
}
