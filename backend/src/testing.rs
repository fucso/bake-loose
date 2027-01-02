use axum::extract::Request;
use axum::middleware::{self, Next};
use axum::Router;

use crate::global::{self, Resources};
use crate::AppConfig;

pub fn create_app(resources: Resources, config: AppConfig) -> Router {
    crate::create_app(config).layer(middleware::from_fn(move |req: Request, next: Next| {
        global::scope(resources.clone(), next.run(req))
    }))
}
