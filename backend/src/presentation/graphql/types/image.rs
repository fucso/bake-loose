use async_graphql::{Context, ErrorExtensions, Object, Result, ID};

use crate::domain::models::image::ImageTarget;
use crate::global;
use crate::presentation::graphql::context::ContextExt;
use crate::presentation::graphql::error::UserFacingError;
use crate::use_case::image::{list_images, ImageWithUrl};

pub struct Image(pub ImageWithUrl);

#[Object]
impl Image {
    async fn id(&self) -> ID {
        ID(self.0.image.id().0.to_string())
    }

    /// 画像を読める期限付きの URL
    async fn url(&self) -> &str {
        &self.0.url
    }
}

impl From<ImageWithUrl> for Image {
    fn from(image: ImageWithUrl) -> Self {
        Self(image)
    }
}

pub async fn images_of(ctx: &Context<'_>, target: ImageTarget) -> Result<Vec<Image>> {
    let mut uow = ctx.create_unit_of_work()?;
    let input = list_images::Input {
        user: ctx.current_user()?.clone(),
        target,
    };

    let images = list_images::execute(&mut uow, &*global::object_storage(), input)
        .await
        .map_err(|e| e.to_user_facing().extend())?;

    Ok(images.into_iter().map(Image::from).collect())
}
