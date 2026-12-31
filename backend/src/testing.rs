use axum::extract::Request;
use axum::middleware::{self, Next};
use axum::Router;

use crate::global::{self, Resources};

pub fn create_app(resources: Resources) -> Router {
    crate::create_app().layer(middleware::from_fn(move |req: Request, next: Next| {
        global::scope(resources.clone(), next.run(req))
    }))
}
