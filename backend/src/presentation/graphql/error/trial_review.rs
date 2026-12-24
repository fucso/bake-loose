use async_graphql::ErrorExtensions;

use crate::domain::errors::trial_review_error;
use crate::presentation::graphql::error::common::{conflict_error, GraphQLError, UserFacingError};
use crate::presentation::graphql::error::factory::{not_found, validation_error};
use crate::presentation::graphql::error::trial::internal_error;
use crate::use_case::trial_review::{rate_trial, summarize_reviews};

impl UserFacingError for trial_review_error::Error {
    fn to_user_facing(&self) -> GraphQLError {
        match self {
            trial_review_error::Error::TrialNotCompleted => {
                validation_error("完成していないTrialにはレビューできません")
            }
            trial_review_error::Error::RatingOutOfRange => {
                validation_error("星は0から5の整数で指定してください")
            }
        }
    }
}

impl UserFacingError for rate_trial::Error {
    fn to_user_facing(&self) -> GraphQLError {
        match self {
            rate_trial::Error::NotFound => not_found("Trial"),
            rate_trial::Error::Domain(e) => e.to_user_facing(),
            rate_trial::Error::Conflict { entity, field } => conflict_error(entity, field),
            rate_trial::Error::Infrastructure(e) => internal_error(e),
        }
    }
}

impl From<rate_trial::Error> for async_graphql::Error {
    fn from(e: rate_trial::Error) -> Self {
        e.to_user_facing().extend()
    }
}

impl UserFacingError for summarize_reviews::Error {
    fn to_user_facing(&self) -> GraphQLError {
        match self {
            summarize_reviews::Error::Infrastructure(e) => internal_error(e),
        }
    }
}

impl From<summarize_reviews::Error> for async_graphql::Error {
    fn from(e: summarize_reviews::Error) -> Self {
        e.to_user_facing().extend()
    }
}
