//! 検査に必要な情報だけを読む、最小の JPEG パーサー

use crate::domain::errors::image_error::Error;

const SOI: [u8; 2] = [0xFF, 0xD8];

pub(super) struct Jpeg<'a> {
    pub width: u16,
    pub height: u16,
    pub app1_segments: Vec<&'a [u8]>,
}

/// SOI から EOI まですべてのマーカーを辿る。位置情報の APP1 はスキャンの間にも置けるので、SOS で止めない。
/// EOI の後ろにデータ（別の画像や動画など）があるものは、中身を検査できないので受け付けない
pub(super) fn parse(bytes: &[u8]) -> Result<Jpeg<'_>, Error> {
    let mut rest = bytes.strip_prefix(&SOI).ok_or(Error::InvalidFormat)?;
    let mut size = None;
    let mut has_scan = false;
    let mut app1_segments = Vec::new();

    loop {
        let (marker, after_marker) = next_marker(rest)?;
        rest = after_marker;
        match marker {
            // EOI
            0xD9 => break,
            // 長さを持たないマーカー（TEM、リスタート）
            0x01 | 0xD0..=0xD7 => continue,
            0x00 | 0xD8 => return Err(Error::InvalidFormat),
            _ => {}
        }

        let (payload, after_segment) = segment(rest)?;
        rest = after_segment;
        match marker {
            // SOFn。C4（DHT）・C8（JPG）・CC（DAC）はフレームヘッダーではない
            0xC0..=0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF => {
                if size.is_some() || has_scan {
                    return Err(Error::InvalidFormat);
                }
                size = Some(frame_size(payload)?);
            }
            // APP1
            0xE1 => app1_segments.push(payload),
            // SOS
            0xDA => {
                if size.is_none() {
                    return Err(Error::InvalidFormat);
                }
                has_scan = true;
                rest = skip_entropy_data(rest)?;
            }
            _ => {}
        }
    }

    match size {
        Some((width, height)) if has_scan && rest.is_empty() => Ok(Jpeg {
            width,
            height,
            app1_segments,
        }),
        _ => Err(Error::InvalidFormat),
    }
}

/// マーカーの前には 0xFF を何個でも詰められる
fn next_marker(bytes: &[u8]) -> Result<(u8, &[u8]), Error> {
    if bytes.first() != Some(&0xFF) {
        return Err(Error::InvalidFormat);
    }
    let at = bytes
        .iter()
        .position(|&byte| byte != 0xFF)
        .ok_or(Error::InvalidFormat)?;
    Ok((bytes[at], &bytes[at + 1..]))
}

/// 長さ（2 バイト、長さ自身を含む）を読み、中身と残りに分ける
fn segment(bytes: &[u8]) -> Result<(&[u8], &[u8]), Error> {
    let &[high, low, ..] = bytes else {
        return Err(Error::InvalidFormat);
    };
    let length = usize::from(u16::from_be_bytes([high, low]));
    let payload = bytes.get(2..length).ok_or(Error::InvalidFormat)?;
    Ok((payload, &bytes[length..]))
}

/// 高さ 0（後から DNL で決める形式）は、寸法を確かめられないので受け付けない
fn frame_size(payload: &[u8]) -> Result<(u16, u16), Error> {
    let &[_precision, h1, h2, w1, w2, ..] = payload else {
        return Err(Error::InvalidFormat);
    };
    let width = u16::from_be_bytes([w1, w2]);
    let height = u16::from_be_bytes([h1, h2]);
    if width == 0 || height == 0 {
        return Err(Error::InvalidFormat);
    }
    Ok((width, height))
}

/// 圧縮データの中の 0xFF には 0x00 かリスタートマーカーが続く。それ以外が続く位置が次のマーカー
fn skip_entropy_data(bytes: &[u8]) -> Result<&[u8], Error> {
    let end = bytes
        .windows(2)
        .position(|pair| pair[0] == 0xFF && !matches!(pair[1], 0x00 | 0xD0..=0xD7 | 0xFF))
        .ok_or(Error::InvalidFormat)?;
    Ok(&bytes[end..])
}
