use image::codecs::jpeg::JpegEncoder;
use image::RgbImage;

pub fn jpeg(width: u32, height: u32) -> Vec<u8> {
    let mut bytes = Vec::new();
    RgbImage::new(width, height)
        .write_with_encoder(JpegEncoder::new(&mut bytes))
        .expect("Failed to encode a JPEG");
    bytes
}
