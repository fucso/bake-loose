use crate::domain::errors::image_error::Error;

const EXIF_HEADER: &[u8] = b"Exif\0\0";
/// XMP の本体と、64KB を超えた分を入れる拡張 XMP
const XMP_HEADERS: [&[u8]; 2] = [
    b"http://ns.adobe.com/xap/1.0/\0",
    b"http://ns.adobe.com/xmp/extension/\0",
];
const GPS_IFD_POINTER: u16 = 0x8825;

pub(super) fn contains_location(app1: &[u8]) -> Result<bool, Error> {
    if let Some(tiff) = app1.strip_prefix(EXIF_HEADER) {
        return Tiff::parse(tiff)?.has_gps_entries();
    }
    if let Some(xmp) = XMP_HEADERS
        .iter()
        .find_map(|header| app1.strip_prefix(*header))
    {
        // 名前空間ごとに綴りが違う（exif:GPSLatitude・exif:GPSDestLatitude・drone-dji:GpsLatitude など）ので、大文字小文字を区別せずに探す
        return Ok([&b"latitude"[..], b"longitude"].iter().any(|name| {
            xmp.windows(name.len())
                .any(|window| window.eq_ignore_ascii_case(name))
        }));
    }
    Ok(false)
}

/// Exif の中身。オフセットはすべて TIFF ヘッダーの先頭からで、バイト順はヘッダーが指定する
struct Tiff<'a> {
    bytes: &'a [u8],
    little_endian: bool,
}

impl<'a> Tiff<'a> {
    fn parse(bytes: &'a [u8]) -> Result<Self, Error> {
        let little_endian = match bytes.get(..2) {
            Some(b"II") => true,
            Some(b"MM") => false,
            _ => return Err(Error::InvalidFormat),
        };
        let tiff = Self {
            bytes,
            little_endian,
        };
        if tiff.u16(2)? != 42 {
            return Err(Error::InvalidFormat);
        }
        Ok(tiff)
    }

    fn has_gps_entries(&self) -> Result<bool, Error> {
        let ifd0 = self.offset(4)?;
        for index in 0..usize::from(self.u16(ifd0)?) {
            // IFD はエントリ数（2 バイト）の後ろに 12 バイトのエントリが並ぶ。値はエントリの 8 バイト目から
            let entry = ifd0 + 2 + 12 * index;
            if self.u16(entry)? == GPS_IFD_POINTER && self.u16(self.offset(entry + 8)?)? > 0 {
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn array<const N: usize>(&self, at: usize) -> Result<[u8; N], Error> {
        self.bytes
            .get(at..)
            .and_then(|rest| rest.first_chunk::<N>())
            .copied()
            .ok_or(Error::InvalidFormat)
    }

    fn u16(&self, at: usize) -> Result<u16, Error> {
        let bytes = self.array(at)?;
        Ok(if self.little_endian {
            u16::from_le_bytes(bytes)
        } else {
            u16::from_be_bytes(bytes)
        })
    }

    fn offset(&self, at: usize) -> Result<usize, Error> {
        let bytes = self.array(at)?;
        let offset = if self.little_endian {
            u32::from_le_bytes(bytes)
        } else {
            u32::from_be_bytes(bytes)
        };
        usize::try_from(offset).map_err(|_| Error::InvalidFormat)
    }
}
