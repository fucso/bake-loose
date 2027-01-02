use std::io::{Read, Seek};

use async_graphql::{Context, ErrorExtensions, Object, Result, Upload, ID};
use uuid::Uuid;

use crate::global;
use crate::presentation::graphql::common::parse_uuid;
use crate::presentation::graphql::context::ContextExt;
use crate::presentation::graphql::error::UserFacingError;
use crate::presentation::graphql::types::image::Image;
use crate::use_case::image::{add_image, remove_image};

/// 同じファイルを指す引数は読み取り位置を共有するので、先頭に戻してから読む
fn read_upload(ctx: &Context<'_>, upload: Upload) -> Result<Vec<u8>> {
    let mut file = upload.value(ctx)?.content;
    file.rewind()?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;
    Ok(bytes)
}

async fn add(
    ctx: &Context<'_>,
    trial_id: Uuid,
    step_id: Option<Uuid>,
    upload: Upload,
) -> Result<Image> {
    let mut uow = ctx.create_unit_of_work()?;
    let input = add_image::Input {
        user: ctx.current_user()?.clone(),
        trial_id,
        step_id,
        bytes: read_upload(ctx, upload)?,
    };

    let image = add_image::execute(&mut uow, &*global::object_storage(), input)
        .await
        .map_err(|e| e.to_user_facing().extend())?;

    Ok(image.into())
}

#[derive(Default)]
pub struct ImageMutation;

#[Object]
impl ImageMutation {
    async fn add_trial_image(
        &self,
        ctx: &Context<'_>,
        trial_id: ID,
        image: Upload,
    ) -> Result<Image> {
        add(ctx, parse_uuid(&trial_id)?, None, image).await
    }

    async fn add_step_image(
        &self,
        ctx: &Context<'_>,
        trial_id: ID,
        step_id: ID,
        image: Upload,
    ) -> Result<Image> {
        let step_id = parse_uuid(&step_id)?;
        add(ctx, parse_uuid(&trial_id)?, Some(step_id), image).await
    }

    async fn remove_image(&self, ctx: &Context<'_>, id: ID) -> Result<ID> {
        let mut uow = ctx.create_unit_of_work()?;
        let input = remove_image::Input {
            user: ctx.current_user()?.clone(),
            image_id: parse_uuid(&id)?,
        };

        let removed = remove_image::execute(&mut uow, &*global::object_storage(), input)
            .await
            .map_err(|e| e.to_user_facing().extend())?;

        Ok(ID(removed.0.to_string()))
    }
}
