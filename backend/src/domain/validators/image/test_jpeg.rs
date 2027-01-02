//! 検査が読む構造だけを持つ JPEG をバイト列で組み立てる（復号はできない）

pub fn segment(marker: u8, payload: &[u8]) -> Vec<u8> {
    let length = u16::try_from(payload.len() + 2).unwrap();
    [&[0xFF, marker][..], &length.to_be_bytes(), payload].concat()
}

pub struct JpegParts {
    pub frame_marker: u8,
    pub width: u16,
    pub height: u16,
    pub before_frame: Vec<u8>,
    pub scan_data: Vec<u8>,
    pub after_scan: Vec<u8>,
}

impl Default for JpegParts {
    fn default() -> Self {
        Self {
            frame_marker: 0xC0,
            width: 10,
            height: 10,
            before_frame: Vec::new(),
            scan_data: vec![0x00],
            after_scan: Vec::new(),
        }
    }
}

impl JpegParts {
    pub fn build(&self) -> Vec<u8> {
        let mut frame = vec![8];
        frame.extend(self.height.to_be_bytes());
        frame.extend(self.width.to_be_bytes());
        frame.push(0);

        [
            &[0xFF, 0xD8][..],
            &self.before_frame,
            &segment(self.frame_marker, &frame),
            &segment(0xDA, &[0]),
            &self.scan_data,
            &self.after_scan,
            &[0xFF, 0xD9],
        ]
        .concat()
    }
}

pub fn jpeg(width: u16, height: u16) -> Vec<u8> {
    JpegParts {
        width,
        height,
        ..JpegParts::default()
    }
    .build()
}

pub fn jpeg_with_app1(payload: Vec<u8>) -> Vec<u8> {
    JpegParts {
        before_frame: segment(0xE1, &payload),
        ..JpegParts::default()
    }
    .build()
}

pub fn jpeg_of_len(len: usize) -> Vec<u8> {
    let base = JpegParts::default().build().len();
    JpegParts {
        scan_data: vec![0x00; len - base + 1],
        ..JpegParts::default()
    }
    .build()
}

pub fn exif(big_endian: bool, gps_entry_counts: &[u16]) -> Vec<u8> {
    let u16_bytes = |v: u16| {
        if big_endian {
            v.to_be_bytes()
        } else {
            v.to_le_bytes()
        }
    };
    let u32_bytes = |v: u32| {
        if big_endian {
            v.to_be_bytes()
        } else {
            v.to_le_bytes()
        }
    };
    let entries = gps_entry_counts.len() as u16;
    let gps_ifds_start = 8 + 2 + 12 * u32::from(entries) + 4;

    let mut tiff = if big_endian { b"MM" } else { b"II" }.to_vec();
    tiff.extend(u16_bytes(42));
    tiff.extend(u32_bytes(8));
    tiff.extend(u16_bytes(entries));
    let mut gps_ifds = Vec::new();
    for &count in gps_entry_counts {
        tiff.extend(u16_bytes(0x8825));
        tiff.extend(u16_bytes(4));
        tiff.extend(u32_bytes(1));
        tiff.extend(u32_bytes(gps_ifds_start + gps_ifds.len() as u32));
        gps_ifds.extend(u16_bytes(count));
        gps_ifds.extend(vec![0; 12 * usize::from(count) + 4]);
    }
    tiff.extend(u32_bytes(0));
    tiff.extend(gps_ifds);

    [&b"Exif\0\0"[..], &tiff].concat()
}

pub fn exif_with_gps(big_endian: bool) -> Vec<u8> {
    exif(big_endian, &[1])
}

pub fn xmp(body: &str) -> Vec<u8> {
    [&b"http://ns.adobe.com/xap/1.0/\0"[..], body.as_bytes()].concat()
}

/// 拡張 XMP の APP1。名前空間の後ろに、GUID（32 バイト）・全体の長さ・この断片の位置（各 4 バイト）が続く
pub fn extended_xmp(body: &str) -> Vec<u8> {
    [
        &b"http://ns.adobe.com/xmp/extension/\0"[..],
        &[b'0'; 32],
        &(body.len() as u32).to_be_bytes(),
        &0u32.to_be_bytes(),
        body.as_bytes(),
    ]
    .concat()
}
