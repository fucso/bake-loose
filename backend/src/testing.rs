use axum::extract::Request;
use axum::middleware::{self, Next};
use axum::Router;

use crate::global::{self, Resources};
use crate::repository::S3ImageStorage;

pub fn create_app(resources: Resources, storage: S3ImageStorage) -> Router {
    crate::create_app(storage).layer(middleware::from_fn(move |req: Request, next: Next| {
        global::scope(resources.clone(), next.run(req))
    }))
}
