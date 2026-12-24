use sqlx::PgPool;

use super::helpers::{
    add_image, added_image, create_trial_with_step, error_code, image_row_count, jpeg, jpeg_of_len,
    jpeg_with_exif_gps, jpeg_with_xmp_gps,
};

const MAX_BYTES: usize = 5 * 1024 * 1024;

#[sqlx::test(migrations = "./migrations")]
async fn rejected_content_returns_its_own_code_and_saves_nothing(pool: PgPool) {
    let (trial_id, step_id) = create_trial_with_step(&pool).await;
    let cases = [
        (b"\x89PNG\r\n\x1a\n".to_vec(), "IMAGE_INVALID_FORMAT"),
        (jpeg_of_len(MAX_BYTES + 1), "IMAGE_TOO_LARGE"),
        (jpeg(2049, 8), "IMAGE_DIMENSIONS_TOO_LARGE"),
        (jpeg(8, 2049), "IMAGE_DIMENSIONS_TOO_LARGE"),
        (jpeg_with_exif_gps(), "IMAGE_CONTAINS_LOCATION"),
        (jpeg_with_xmp_gps(), "IMAGE_CONTAINS_LOCATION"),
    ];

    for (file, code) in &cases {
        for step_id in [None, Some(step_id.as_str())] {
            let response = add_image(&pool, &trial_id, step_id, file).await;
            assert_eq!(error_code(&response), *code);
        }
    }
    assert_eq!(image_row_count(&pool).await, 0);
}

#[sqlx::test(migrations = "./migrations")]
async fn eleventh_image_is_rejected_per_target(pool: PgPool) {
    let (trial_id, step_id) = create_trial_with_step(&pool).await;
    let file = jpeg(8, 8);

    // Trial 本体と Step は、それぞれ 10 枚まで
    for (step_id, saved) in [(None, 10), (Some(step_id.as_str()), 20)] {
        for _ in 0..10 {
            added_image(&pool, &trial_id, step_id, &file).await;
        }

        let response = add_image(&pool, &trial_id, step_id, &file).await;

        assert_eq!(error_code(&response), "IMAGE_LIMIT_EXCEEDED");
        assert_eq!(image_row_count(&pool).await, saved);
    }
}
