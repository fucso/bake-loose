// 画像の受け入れ条件（形式・寸法・位置情報）を確かめるための、JPEG のバイト列の加工と読み取り

const SOI = 0xffd8
const SOS = 0xffda
const APP1 = 0xffe1

const SHORT = 3
const LONG = 4
const ASCII = 2
const BYTE = 1
const RATIONAL = 5

const u16 = (value: number) => {
  const buf = Buffer.alloc(2)
  buf.writeUInt16BE(value)
  return buf
}
const u32 = (value: number) => {
  const buf = Buffer.alloc(4)
  buf.writeUInt32BE(value)
  return buf
}

// IFD の 1 項目。4 バイト以下の値は項目の中に左詰めで置き、超える値は別の場所のオフセットを置く
const entry = (tag: number, type: number, count: number, value: Buffer) =>
  Buffer.concat([u16(tag), u16(type), u32(count), Buffer.concat([value, Buffer.alloc(4)]).subarray(0, 4)])

const ifd = (entries: Buffer[]) => Buffer.concat([u16(entries.length), ...entries, u32(0)])
const ifdSize = (count: number) => 2 + count * 12 + 4
const degrees = (deg: number, min: number, sec: number) => Buffer.concat([deg, min, sec].flatMap((v) => [u32(v), u32(1)]))

// 撮影方向と GPS の位置（東京）を持つ EXIF の APP1 を、SOI の直後に差し込む
export const withGpsExif = (jpeg: Buffer, orientation: number) => {
  const gpsOffset = 8 + ifdSize(2)
  const latitudeOffset = gpsOffset + ifdSize(5)
  const longitudeOffset = latitudeOffset + 24
  const tiff = Buffer.concat([
    Buffer.from("MM"),
    u16(42),
    u32(8),
    ifd([entry(0x0112, SHORT, 1, u16(orientation)), entry(0x8825, LONG, 1, u32(gpsOffset))]),
    ifd([
      entry(0x0000, BYTE, 4, Buffer.from([2, 3, 0, 0])),
      entry(0x0001, ASCII, 2, Buffer.from("N\0")),
      entry(0x0002, RATIONAL, 3, u32(latitudeOffset)),
      entry(0x0003, ASCII, 2, Buffer.from("E\0")),
      entry(0x0004, RATIONAL, 3, u32(longitudeOffset)),
    ]),
    degrees(35, 40, 52),
    degrees(139, 46, 1),
  ])
  const body = Buffer.concat([Buffer.from("Exif\0\0"), tiff])
  return Buffer.concat([jpeg.subarray(0, 2), u16(APP1), u16(body.length + 2), body, jpeg.subarray(2)])
}

// SOF0〜SOF15 のうち、DHT（C4）・JPG（C8）・DAC（CC）を除いたものがフレームの寸法を持つ
const isStartOfFrame = (marker: number) => marker >= 0xffc0 && marker <= 0xffcf && ![0xffc4, 0xffc8, 0xffcc].includes(marker)

export const readJpeg = (jpeg: Buffer) => {
  if (jpeg.readUInt16BE(0) !== SOI) throw new Error("JPEG ではありません")
  const app1: string[] = []
  let size: { width: number; height: number } | undefined
  for (let at = 2; jpeg.readUInt16BE(at) !== SOS; at += 2 + jpeg.readUInt16BE(at + 2)) {
    const marker = jpeg.readUInt16BE(at)
    if (marker === APP1) app1.push(jpeg.toString("latin1", at + 4, at + 2 + jpeg.readUInt16BE(at + 2)))
    if (isStartOfFrame(marker)) size = { height: jpeg.readUInt16BE(at + 5), width: jpeg.readUInt16BE(at + 7) }
  }
  if (!size) throw new Error("JPEG の寸法を読み取れません")
  return { ...size, app1 }
}
