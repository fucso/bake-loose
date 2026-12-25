use super::{jpeg, location};
use crate::domain::errors::image_error::Error;

pub const MAX_BYTES: usize = 5 * 1024 * 1024;
pub const MAX_LONG_EDGE: u16 = 2048;

pub fn validate(bytes: &[u8]) -> Result<(), Error> {
    if bytes.len() > MAX_BYTES {
        return Err(Error::TooLarge);
    }
    let jpeg = jpeg::parse(bytes)?;
    if jpeg.width.max(jpeg.height) > MAX_LONG_EDGE {
        return Err(Error::DimensionsTooLarge);
    }
    for segment in jpeg.app1_segments {
        if location::contains_location(segment)? {
            return Err(Error::ContainsLocation);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::validators::image::test_jpeg::{
        exif, exif_with_gps, extended_xmp, jpeg, jpeg_of_len, jpeg_with_app1, segment, xmp,
        JpegParts,
    };

    #[test]
    fn test_accepts_minimal_jpeg() {
        assert_eq!(validate(&jpeg(10, 10)), Ok(()));
    }

    #[test]
    fn test_size_limit_is_inclusive() {
        assert_eq!(validate(&jpeg_of_len(MAX_BYTES)), Ok(()));
        assert_eq!(validate(&jpeg_of_len(MAX_BYTES + 1)), Err(Error::TooLarge));
    }

    #[test]
    fn test_size_is_checked_before_format() {
        assert_eq!(validate(&vec![0; MAX_BYTES + 1]), Err(Error::TooLarge));
    }

    #[test]
    fn test_long_edge_limit_is_inclusive() {
        assert_eq!(validate(&jpeg(2048, 2048)), Ok(()));
        assert_eq!(validate(&jpeg(2049, 1)), Err(Error::DimensionsTooLarge));
        assert_eq!(validate(&jpeg(1, 2049)), Err(Error::DimensionsTooLarge));
    }

    #[test]
    fn test_rejects_non_jpeg() {
        for bytes in [
            &b""[..],
            b"\x89PNG\r\n\x1a\n",
            b"GIF89a",
            b"\xFF\xD8",
            b"\xFF\xD9",
        ] {
            assert_eq!(validate(bytes), Err(Error::InvalidFormat), "{bytes:?}");
        }
    }

    #[test]
    fn test_rejects_every_truncation_of_a_valid_jpeg() {
        let whole = jpeg_with_app1(exif(false, &[]));
        for len in 0..whole.len() {
            assert_eq!(
                validate(&whole[..len]),
                Err(Error::InvalidFormat),
                "先頭の {len} バイト"
            );
        }
    }

    #[test]
    fn test_reads_size_from_every_frame_header_marker() {
        for marker in [0xC0, 0xC1, 0xC2, 0xC3, 0xC5, 0xC9, 0xCD, 0xCF] {
            let bytes = JpegParts {
                frame_marker: marker,
                width: 2049,
                ..JpegParts::default()
            }
            .build();
            assert_eq!(
                validate(&bytes),
                Err(Error::DimensionsTooLarge),
                "{marker:#X}"
            );
        }
    }

    #[test]
    fn test_rejects_jpeg_without_frame_header() {
        // C4・C8・CC はフレームヘッダーの番号帯にあるが、寸法を持たない
        for marker in [0xC4, 0xC8, 0xCC] {
            let bytes = JpegParts {
                frame_marker: marker,
                ..JpegParts::default()
            }
            .build();
            assert_eq!(validate(&bytes), Err(Error::InvalidFormat), "{marker:#X}");
        }
    }

    #[test]
    fn test_rejects_second_frame_header() {
        let bytes = JpegParts {
            before_frame: segment(0xC0, &[8, 0, 1, 0, 1, 0]),
            ..JpegParts::default()
        }
        .build();
        assert_eq!(validate(&bytes), Err(Error::InvalidFormat));
    }

    #[test]
    fn test_rejects_zero_dimensions() {
        assert_eq!(validate(&jpeg(0, 10)), Err(Error::InvalidFormat));
        assert_eq!(validate(&jpeg(10, 0)), Err(Error::InvalidFormat));
    }

    #[test]
    fn test_rejects_data_after_end_of_image() {
        let mut bytes = jpeg(10, 10);
        bytes.extend(jpeg_with_app1(exif_with_gps(false)));
        assert_eq!(validate(&bytes), Err(Error::InvalidFormat));
    }

    #[test]
    fn test_rejects_segment_shorter_than_its_length_field() {
        let bytes = JpegParts {
            before_frame: vec![0xFF, 0xFE, 0x00, 0x01],
            ..JpegParts::default()
        }
        .build();
        assert_eq!(validate(&bytes), Err(Error::InvalidFormat));
    }

    #[test]
    fn test_accepts_fill_bytes_stuffed_bytes_and_restart_markers() {
        let bytes = JpegParts {
            before_frame: vec![0xFF, 0xFF],
            scan_data: vec![0x12, 0xFF, 0x00, 0xFF, 0xD0, 0x34, 0xFF, 0xFF],
            ..JpegParts::default()
        }
        .build();
        assert_eq!(validate(&bytes), Ok(()));
    }

    #[test]
    fn test_rejects_exif_gps_in_both_byte_orders() {
        for big_endian in [false, true] {
            assert_eq!(
                validate(&jpeg_with_app1(exif_with_gps(big_endian))),
                Err(Error::ContainsLocation),
                "big_endian: {big_endian}"
            );
        }
    }

    #[test]
    fn test_accepts_exif_without_gps_entries() {
        for big_endian in [false, true] {
            assert_eq!(validate(&jpeg_with_app1(exif(big_endian, &[]))), Ok(()));
            assert_eq!(
                validate(&jpeg_with_app1(exif(big_endian, &[0]))),
                Ok(()),
                "空の GPS IFD"
            );
        }
    }

    #[test]
    fn test_rejects_broken_exif() {
        let mut ifd0_out_of_range = exif(false, &[1]);
        ifd0_out_of_range[10] = 0xFF;
        let mut gps_ifd_out_of_range = exif(false, &[1]);
        // "Exif\0\0"(6) + TIFF ヘッダー(8) + エントリ数(2) + タグ・型・個数(8)
        gps_ifd_out_of_range[24] = 0xFF;
        let mut unknown_byte_order = exif(false, &[1]);
        unknown_byte_order[6] = b'X';
        let header_only = b"Exif\0\0II".to_vec();

        for app1 in [
            ifd0_out_of_range,
            gps_ifd_out_of_range,
            unknown_byte_order,
            header_only,
        ] {
            assert_eq!(
                validate(&jpeg_with_app1(app1.clone())),
                Err(Error::InvalidFormat),
                "{app1:?}"
            );
        }
    }

    #[test]
    fn test_rejects_xmp_with_gps() {
        for body in [
            r#"<rdf:Description exif:GPSLatitude="35,39.5N"/>"#,
            "<exif:GPSLongitude>139,44.6E</exif:GPSLongitude>",
            r#"<rdf:Description exif:GPSDestLatitude="35,39.5N"/>"#,
            r#"<rdf:Description drone-dji:GpsLongitude="139.744"/>"#,
        ] {
            for app1 in [xmp(body), extended_xmp(body)] {
                assert_eq!(
                    validate(&jpeg_with_app1(app1)),
                    Err(Error::ContainsLocation),
                    "{body}"
                );
            }
        }
        assert_eq!(validate(&jpeg_with_app1(xmp("<x:xmpmeta/>"))), Ok(()));
    }

    #[test]
    fn test_rejects_location_placed_after_the_first_scan() {
        let bytes = JpegParts {
            after_scan: segment(0xE1, &exif_with_gps(false)),
            ..JpegParts::default()
        }
        .build();
        assert_eq!(validate(&bytes), Err(Error::ContainsLocation));
    }

    #[test]
    fn test_dimensions_are_checked_before_location() {
        let bytes = JpegParts {
            width: 2049,
            before_frame: segment(0xE1, &exif_with_gps(false)),
            ..JpegParts::default()
        }
        .build();
        assert_eq!(validate(&bytes), Err(Error::DimensionsTooLarge));
    }
}
