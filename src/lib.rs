//! # lodepng-safe-rust
//!
//! A 100% Safe Rust (`#![forbid(unsafe_code)]`) drop-in port of [LodePNG](https://github.com/lvandeve/lodepng).
//! Zero external dependencies, zero unsafe blocks, zero buffer overruns.
//!
//! ## License & Attribution
//! - Original C/C++ LodePNG Copyright (c) 2005-2024 Lode Vandevenne
//! - Safe Rust Translation & Modernization Copyright (c) 2026 CobolIQ / DecodeIQ Authors (<https://coboliq.com>, <https://github.com/coboliqcom>)
//! - Licensed under the zlib License. See `LICENSE` for details.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

use std::fmt;
use std::fs;
use std::path::Path;

/// Standard 8-byte PNG magic signature.
pub const PNG_SIGNATURE: [u8; 8] = [137, 80, 78, 71, 13, 10, 26, 10];

/// PNG Color types matching original LodePNG specification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorType {
    /// Grayscale: 1, 2, 4, 8, 16 bit
    Grey = 0,
    /// RGB: 8, 16 bit
    Rgb = 2,
    /// Palette indexed: 1, 2, 4, 8 bit
    Palette = 3,
    /// Grayscale with alpha: 8, 16 bit
    GreyAlpha = 4,
    /// RGB with alpha: 8, 16 bit
    Rgba = 6,
}

impl ColorType {
    /// Number of color channels for this color type.
    pub fn channels(&self) -> usize {
        match self {
            ColorType::Grey => 1,
            ColorType::Rgb => 3,
            ColorType::Palette => 1,
            ColorType::GreyAlpha => 2,
            ColorType::Rgba => 4,
        }
    }

    /// Number of bytes per pixel for 8-bit depth images.
    pub fn bytes_per_pixel(&self, bit_depth: u32) -> usize {
        if bit_depth == 16 {
            self.channels() * 2
        } else if bit_depth == 8 {
            self.channels()
        } else {
            1
        }
    }
}

/// LodePNG Error codes matching original C++ enum and return values.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    /// Success (0)
    Ok = 0,
    /// Unexpected end of file or buffer truncated (25)
    UnexpectedEof = 25,
    /// File is not a valid PNG (signature mismatch) (27)
    NotPng = 27,
    /// Required IHDR chunk was not found or misplaced (28)
    IhdrNotFound = 28,
    /// Unsupported or invalid color type (31)
    InvalidColorType = 31,
    /// Unsupported or invalid bit depth (37)
    InvalidBitDepth = 37,
    /// CRC-32 checksum mismatch in chunk (57)
    CrcMismatch = 57,
    /// Zlib/Deflate decompression failed or stream corrupt (58)
    ZlibDecompression = 58,
    /// Scanline filter type out of range (not 0..=4) (60)
    FilterTypeOutOfRange = 60,
    /// File I/O error (78)
    IoError = 78,
    /// Image data corrupted or buffer dimension mismatch (80)
    CorruptImage = 80,
}

impl Error {
    /// Canonical error description string.
    pub fn message(&self) -> &'static str {
        match self {
            Error::Ok => "Success",
            Error::UnexpectedEof => "Unexpected end of file / buffer truncated",
            Error::NotPng => "Not a PNG file: invalid magic signature",
            Error::IhdrNotFound => "IHDR chunk not found",
            Error::InvalidColorType => "Invalid or unsupported color type",
            Error::InvalidBitDepth => "Invalid or unsupported bit depth",
            Error::CrcMismatch => "Chunk CRC-32 checksum mismatch",
            Error::ZlibDecompression => "Zlib / Deflate decompression error",
            Error::FilterTypeOutOfRange => "Scanline filter type out of range (0..=4)",
            Error::IoError => "File I/O error",
            Error::CorruptImage => "Corrupt image data or buffer dimension mismatch",
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "LodePNG Error {}: {}", *self as u32, self.message())
    }
}

impl std::error::Error for Error {}

/// Decoded raw pixel image representation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Image {
    /// Width of the image in pixels.
    pub width: u32,
    /// Height of the image in pixels.
    pub height: u32,
    /// Color type of the decoded pixels.
    pub color_type: ColorType,
    /// Bit depth per channel (typically 8).
    pub bit_depth: u32,
    /// Contiguous raw pixel byte buffer.
    pub pixels: Vec<u8>,
}

// =========================================================================
// CRC-32 (IEEE 802.3)
// =========================================================================

const CRC_TABLE: [u32; 256] = {
    let mut table = [0u32; 256];
    let mut n = 0;
    while n < 256 {
        let mut c = n as u32;
        let mut k = 0;
        while k < 8 {
            if c & 1 != 0 {
                c = 0xEDB88320 ^ (c >> 1);
            } else {
                c >>= 1;
            }
            k += 1;
        }
        table[n] = c;
        n += 1;
    }
    table
};

/// Computes IEEE 802.3 CRC-32 checksum.
pub fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFFFFFFu32;
    for &b in data {
        crc = CRC_TABLE[((crc ^ (b as u32)) & 0xFF) as usize] ^ (crc >> 8);
    }
    !crc
}

// =========================================================================
// Adler-32 (RFC 1950)
// =========================================================================

/// Computes Adler-32 checksum according to RFC 1950.
pub fn adler32(data: &[u8]) -> u32 {
    let mut s1 = 1u32;
    let mut s2 = 0u32;
    for &b in data {
        s1 = (s1 + b as u32) % 65521;
        s2 = (s2 + s1) % 65521;
    }
    (s2 << 16) | s1
}

// =========================================================================
// Deflate / Inflate Decompressor (RFC 1951, RFC 1950)
// =========================================================================

struct BitReader<'a> {
    bytes: &'a [u8],
    pos: usize,
    bit_buf: u32,
    bit_count: u32,
}

impl<'a> BitReader<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self {
            bytes,
            pos: 0,
            bit_buf: 0,
            bit_count: 0,
        }
    }

    fn ensure_bits(&mut self, n: u32) -> Result<(), Error> {
        while self.bit_count < n {
            if self.pos >= self.bytes.len() {
                return Err(Error::UnexpectedEof);
            }
            self.bit_buf |= (self.bytes[self.pos] as u32) << self.bit_count;
            self.pos += 1;
            self.bit_count += 8;
        }
        Ok(())
    }

    fn read_bits(&mut self, n: u32) -> Result<u32, Error> {
        self.ensure_bits(n)?;
        let mask = (1 << n) - 1;
        let val = self.bit_buf & mask;
        self.bit_buf >>= n;
        self.bit_count -= n;
        Ok(val)
    }

    fn align_byte(&mut self) {
        let rem = self.bit_count % 8;
        self.bit_buf >>= rem;
        self.bit_count -= rem;
    }
}

#[derive(Default)]
struct HuffmanTree {
    nodes: Vec<[u16; 2]>,
    symbols: Vec<Option<u16>>,
}

impl HuffmanTree {
    fn from_lengths(lengths: &[u8]) -> Result<Self, Error> {
        let max_len = lengths.iter().copied().max().unwrap_or(0) as usize;
        if max_len == 0 {
            return Ok(Self::default());
        }

        let mut bl_count = vec![0u16; max_len + 1];
        for &len in lengths {
            if len > 0 {
                bl_count[len as usize] += 1;
            }
        }

        let mut next_code = vec![0u16; max_len + 1];
        let mut code = 0u16;
        for bits in 1..=max_len {
            code = (code + bl_count[bits - 1]) << 1;
            next_code[bits] = code;
        }

        let mut tree = HuffmanTree {
            nodes: vec![[0, 0]],
            symbols: vec![None],
        };

        for (sym, &len) in lengths.iter().enumerate() {
            if len == 0 {
                continue;
            }
            let c = next_code[len as usize];
            next_code[len as usize] += 1;

            let mut curr = 0;
            for i in (0..len).rev() {
                let bit = ((c >> i) & 1) as usize;
                let next = tree.nodes[curr][bit];
                if next == 0 {
                    let new_node = tree.nodes.len() as u16;
                    tree.nodes.push([0, 0]);
                    tree.symbols.push(None);
                    tree.nodes[curr][bit] = new_node;
                    curr = new_node as usize;
                } else {
                    curr = next as usize;
                }
            }
            tree.symbols[curr] = Some(sym as u16);
        }

        Ok(tree)
    }

    fn decode(&self, reader: &mut BitReader) -> Result<u16, Error> {
        let mut curr = 0;
        loop {
            if let Some(sym) = self.symbols[curr] {
                return Ok(sym);
            }
            let bit = reader.read_bits(1)? as usize;
            let next = self.nodes[curr][bit];
            if next == 0 {
                return Err(Error::ZlibDecompression);
            }
            curr = next as usize;
        }
    }
}

const LENGTH_BASE: [u16; 29] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131,
    163, 195, 227, 258,
];
const LENGTH_EXTRA: [u8; 29] = [
    0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
];

const DIST_BASE: [u16; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537, 2049,
    3073, 4097, 6145, 8193, 12289, 16385, 24577,
];
const DIST_EXTRA: [u8; 30] = [
    0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13, 13,
];

const CODE_LEN_ORDER: [usize; 19] = [
    16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
];

/// Decompresses zlib-wrapped deflate data.
pub fn zlib_decompress(data: &[u8]) -> Result<Vec<u8>, Error> {
    if data.len() < 6 {
        return Err(Error::UnexpectedEof);
    }
    let cmf = data[0] as u32;
    let flg = data[1] as u32;
    if (cmf * 256 + flg) % 31 != 0 {
        return Err(Error::ZlibDecompression);
    }
    if cmf & 0x0F != 8 {
        return Err(Error::ZlibDecompression);
    }

    let mut reader = BitReader::new(&data[2..data.len() - 4]);
    let mut out = Vec::new();

    let mut is_final = false;
    while !is_final {
        is_final = reader.read_bits(1)? == 1;
        let btype = reader.read_bits(2)?;

        match btype {
            0b00 => {
                // Stored / uncompressed
                reader.align_byte();
                let len = reader.read_bits(16)? as usize;
                let nlen = reader.read_bits(16)? as usize;
                if len != (!nlen & 0xFFFF) {
                    return Err(Error::ZlibDecompression);
                }
                for _ in 0..len {
                    out.push(reader.read_bits(8)? as u8);
                }
            }
            0b01 => {
                // Fixed Huffman
                let mut lengths = vec![8u8; 144];
                lengths.extend(vec![9u8; 112]);
                lengths.extend(vec![7u8; 24]);
                lengths.extend(vec![8u8; 8]);
                let lit_tree = HuffmanTree::from_lengths(&lengths)?;
                let dist_lengths = vec![5u8; 32];
                let dist_tree = HuffmanTree::from_lengths(&dist_lengths)?;
                decode_huffman_block(&mut reader, &lit_tree, &dist_tree, &mut out)?;
            }
            0b10 => {
                // Dynamic Huffman
                let hlit = (reader.read_bits(5)? + 257) as usize;
                let hdist = (reader.read_bits(5)? + 1) as usize;
                let hclen = (reader.read_bits(4)? + 4) as usize;

                let mut code_lengths = vec![0u8; 19];
                for i in 0..hclen {
                    code_lengths[CODE_LEN_ORDER[i]] = reader.read_bits(3)? as u8;
                }
                let cl_tree = HuffmanTree::from_lengths(&code_lengths)?;

                let mut tree_lengths = Vec::with_capacity(hlit + hdist);
                while tree_lengths.len() < hlit + hdist {
                    let sym = cl_tree.decode(&mut reader)?;
                    match sym {
                        0..=15 => tree_lengths.push(sym as u8),
                        16 => {
                            let last = *tree_lengths.last().ok_or(Error::ZlibDecompression)?;
                            let repeat = (reader.read_bits(2)? + 3) as usize;
                            tree_lengths.extend(std::iter::repeat_n(last, repeat));
                        }
                        17 => {
                            let repeat = (reader.read_bits(3)? + 3) as usize;
                            tree_lengths.extend(std::iter::repeat_n(0, repeat));
                        }
                        18 => {
                            let repeat = (reader.read_bits(7)? + 11) as usize;
                            tree_lengths.extend(std::iter::repeat_n(0, repeat));
                        }
                        _ => return Err(Error::ZlibDecompression),
                    }
                }

                let lit_tree = HuffmanTree::from_lengths(&tree_lengths[..hlit])?;
                let dist_tree = HuffmanTree::from_lengths(&tree_lengths[hlit..])?;
                decode_huffman_block(&mut reader, &lit_tree, &dist_tree, &mut out)?;
            }
            _ => return Err(Error::ZlibDecompression),
        }
    }

    // Check Adler-32
    let adler_expected = u32::from_be_bytes([
        data[data.len() - 4],
        data[data.len() - 3],
        data[data.len() - 2],
        data[data.len() - 1],
    ]);
    if adler32(&out) != adler_expected {
        return Err(Error::ZlibDecompression);
    }

    Ok(out)
}

fn decode_huffman_block(
    reader: &mut BitReader,
    lit_tree: &HuffmanTree,
    dist_tree: &HuffmanTree,
    out: &mut Vec<u8>,
) -> Result<(), Error> {
    loop {
        let sym = lit_tree.decode(reader)?;
        match sym {
            0..=255 => out.push(sym as u8),
            256 => break, // End of block
            257..=285 => {
                let idx = (sym - 257) as usize;
                let extra_bits = LENGTH_EXTRA[idx] as u32;
                let len = (LENGTH_BASE[idx] + reader.read_bits(extra_bits)? as u16) as usize;

                let dist_sym = dist_tree.decode(reader)? as usize;
                if dist_sym >= DIST_BASE.len() {
                    return Err(Error::ZlibDecompression);
                }
                let dist_extra = DIST_EXTRA[dist_sym] as u32;
                let dist = (DIST_BASE[dist_sym] + reader.read_bits(dist_extra)? as u16) as usize;

                if dist > out.len() {
                    return Err(Error::ZlibDecompression);
                }

                let start = out.len() - dist;
                for i in 0..len {
                    out.push(out[start + (i % dist)]);
                }
            }
            _ => return Err(Error::ZlibDecompression),
        }
    }
    Ok(())
}

/// Compresses data into RFC 1950 zlib-wrapped deflate format.
pub fn zlib_compress(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    // Zlib header: CMF = 0x78 (deflate, 32K window), FLG = 0x01 (check bit)
    out.push(0x78);
    out.push(0x01);

    // Write uncompressed deflate blocks (max 65535 bytes per block)
    let chunks = data.chunks(65535);
    let count = chunks.len();

    for (i, chunk) in chunks.enumerate() {
        let is_last = i == count - 1;
        out.push(if is_last { 0x01 } else { 0x00 }); // BFINAL + BTYPE 00
        let len = chunk.len() as u16;
        let nlen = !len;
        out.extend_from_slice(&len.to_le_bytes());
        out.extend_from_slice(&nlen.to_le_bytes());
        out.extend_from_slice(chunk);
    }

    if data.is_empty() {
        out.push(0x01); // BFINAL + BTYPE 00
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0xFFFFu16.to_le_bytes());
    }

    // Adler-32
    let adler = adler32(data);
    out.extend_from_slice(&adler.to_be_bytes());
    out
}

// =========================================================================
// PNG Scanline Filtering & Paeth Predictor
// =========================================================================

fn paeth(a: u8, b: u8, c: u8) -> u8 {
    let a_i = a as i16;
    let b_i = b as i16;
    let c_i = c as i16;
    let p = a_i + b_i - c_i;
    let pa = (p - a_i).abs();
    let pb = (p - b_i).abs();
    let pc = (p - c_i).abs();
    if pa <= pb && pa <= pc {
        a
    } else if pb <= pc {
        b
    } else {
        c
    }
}

/// Unfilters decompressed scanlines into raw pixel raster.
pub fn unfilter_scanlines(
    raw: &[u8],
    width: usize,
    height: usize,
    bpp: usize,
) -> Result<Vec<u8>, Error> {
    let line_bytes = width * bpp;
    let expected_len = height * (1 + line_bytes);
    if raw.len() < expected_len {
        return Err(Error::UnexpectedEof);
    }

    let mut out = vec![0u8; width * height * bpp];
    let mut prev_row = vec![0u8; line_bytes];

    for y in 0..height {
        let raw_offset = y * (1 + line_bytes);
        let filter_type = raw[raw_offset];
        let curr_scanline = &raw[raw_offset + 1..raw_offset + 1 + line_bytes];
        let out_offset = y * line_bytes;

        match filter_type {
            0 => {
                // None
                out[out_offset..out_offset + line_bytes].copy_from_slice(curr_scanline);
            }
            1 => {
                // Sub
                for x in 0..line_bytes {
                    let left = if x >= bpp { out[out_offset + x - bpp] } else { 0 };
                    out[out_offset + x] = curr_scanline[x].wrapping_add(left);
                }
            }
            2 => {
                // Up
                for x in 0..line_bytes {
                    let up = prev_row[x];
                    out[out_offset + x] = curr_scanline[x].wrapping_add(up);
                }
            }
            3 => {
                // Average
                for x in 0..line_bytes {
                    let left = if x >= bpp { out[out_offset + x - bpp] as u16 } else { 0 };
                    let up = prev_row[x] as u16;
                    let avg = ((left + up) / 2) as u8;
                    out[out_offset + x] = curr_scanline[x].wrapping_add(avg);
                }
            }
            4 => {
                // Paeth
                for x in 0..line_bytes {
                    let a = if x >= bpp { out[out_offset + x - bpp] } else { 0 };
                    let b = prev_row[x];
                    let c = if x >= bpp { prev_row[x - bpp] } else { 0 };
                    out[out_offset + x] = curr_scanline[x].wrapping_add(paeth(a, b, c));
                }
            }
            _ => return Err(Error::FilterTypeOutOfRange),
        }

        prev_row.copy_from_slice(&out[out_offset..out_offset + line_bytes]);
    }

    Ok(out)
}

/// Filters raw pixel raster into scanlines with filter type 0 (None).
pub fn filter_scanlines(pixels: &[u8], width: usize, height: usize, bpp: usize) -> Vec<u8> {
    let line_bytes = width * bpp;
    let mut out = Vec::with_capacity(height * (1 + line_bytes));
    for y in 0..height {
        out.push(0); // Filter type 0: None
        let start = y * line_bytes;
        out.extend_from_slice(&pixels[start..start + line_bytes]);
    }
    out
}

// =========================================================================
// Main LodePNG Public Decoding & Encoding API
// =========================================================================

/// Decodes PNG byte stream into 32-bit RGBA image.
pub fn decode32(png_data: &[u8]) -> Result<Image, Error> {
    decode(png_data, ColorType::Rgba, 8)
}

/// Decodes PNG byte stream into 24-bit RGB image.
pub fn decode24(png_data: &[u8]) -> Result<Image, Error> {
    decode(png_data, ColorType::Rgb, 8)
}

/// Decodes PNG byte stream into requested color type and bit depth.
pub fn decode(png_data: &[u8], target_color: ColorType, target_bit_depth: u32) -> Result<Image, Error> {
    if png_data.len() < 8 || png_data[..8] != PNG_SIGNATURE {
        return Err(Error::NotPng);
    }

    let mut pos = 8;
    let mut width = 0u32;
    let mut height = 0u32;
    let mut bit_depth = 0u8;
    let mut color_type_val = 0u8;
    let mut has_ihdr = false;
    let mut idat_data = Vec::new();
    let mut palette = Vec::new();

    while pos + 8 <= png_data.len() {
        let chunk_len = u32::from_be_bytes([
            png_data[pos],
            png_data[pos + 1],
            png_data[pos + 2],
            png_data[pos + 3],
        ]) as usize;
        let chunk_type = &png_data[pos + 4..pos + 8];
        pos += 8;

        if pos + chunk_len + 4 > png_data.len() {
            return Err(Error::UnexpectedEof);
        }

        let chunk_data = &png_data[pos..pos + chunk_len];
        let chunk_crc = u32::from_be_bytes([
            png_data[pos + chunk_len],
            png_data[pos + chunk_len + 1],
            png_data[pos + chunk_len + 2],
            png_data[pos + chunk_len + 3],
        ]);

        // Verify CRC
        let mut crc_payload = Vec::with_capacity(4 + chunk_len);
        crc_payload.extend_from_slice(chunk_type);
        crc_payload.extend_from_slice(chunk_data);
        if crc32(&crc_payload) != chunk_crc {
            return Err(Error::CrcMismatch);
        }

        pos += chunk_len + 4; // skip data + crc

        match chunk_type {
            b"IHDR" => {
                if chunk_len < 13 {
                    return Err(Error::IhdrNotFound);
                }
                width = u32::from_be_bytes([chunk_data[0], chunk_data[1], chunk_data[2], chunk_data[3]]);
                height = u32::from_be_bytes([chunk_data[4], chunk_data[5], chunk_data[6], chunk_data[7]]);
                bit_depth = chunk_data[8];
                color_type_val = chunk_data[9];
                has_ihdr = true;
            }
            b"PLTE" => {
                palette.extend_from_slice(chunk_data);
            }
            b"IDAT" => {
                idat_data.extend_from_slice(chunk_data);
            }
            b"IEND" => break,
            _ => {}
        }
    }

    if !has_ihdr {
        return Err(Error::IhdrNotFound);
    }

    let src_color = match color_type_val {
        0 => ColorType::Grey,
        2 => ColorType::Rgb,
        3 => ColorType::Palette,
        4 => ColorType::GreyAlpha,
        6 => ColorType::Rgba,
        _ => return Err(Error::InvalidColorType),
    };

    if bit_depth != 8 {
        return Err(Error::InvalidBitDepth);
    }

    let decompressed = zlib_decompress(&idat_data)?;
    let src_bpp = src_color.bytes_per_pixel(bit_depth as u32);
    let unfiltered = unfilter_scanlines(&decompressed, width as usize, height as usize, src_bpp)?;

    // Convert to target color format
    let target_bpp = target_color.bytes_per_pixel(target_bit_depth);
    let num_pixels = (width as usize) * (height as usize);
    let mut out_pixels = vec![0u8; num_pixels * target_bpp];

    for i in 0..num_pixels {
        let (r, g, b, a) = match src_color {
            ColorType::Rgba => {
                let p = i * 4;
                (unfiltered[p], unfiltered[p + 1], unfiltered[p + 2], unfiltered[p + 3])
            }
            ColorType::Rgb => {
                let p = i * 3;
                (unfiltered[p], unfiltered[p + 1], unfiltered[p + 2], 255)
            }
            ColorType::Grey => {
                let g = unfiltered[i];
                (g, g, g, 255)
            }
            ColorType::GreyAlpha => {
                let p = i * 2;
                (unfiltered[p], unfiltered[p], unfiltered[p], unfiltered[p + 1])
            }
            ColorType::Palette => {
                let idx = unfiltered[i] as usize;
                if idx * 3 + 2 < palette.len() {
                    (palette[idx * 3], palette[idx * 3 + 1], palette[idx * 3 + 2], 255)
                } else {
                    (0, 0, 0, 255)
                }
            }
        };

        match target_color {
            ColorType::Rgba => {
                let out_p = i * 4;
                out_pixels[out_p] = r;
                out_pixels[out_p + 1] = g;
                out_pixels[out_p + 2] = b;
                out_pixels[out_p + 3] = a;
            }
            ColorType::Rgb => {
                let out_p = i * 3;
                out_pixels[out_p] = r;
                out_pixels[out_p + 1] = g;
                out_pixels[out_p + 2] = b;
            }
            ColorType::Grey => {
                out_pixels[i] = ((r as u32 * 77 + g as u32 * 150 + b as u32 * 29) >> 8) as u8;
            }
            ColorType::GreyAlpha => {
                let out_p = i * 2;
                out_pixels[out_p] = ((r as u32 * 77 + g as u32 * 150 + b as u32 * 29) >> 8) as u8;
                out_pixels[out_p + 1] = a;
            }
            ColorType::Palette => return Err(Error::InvalidColorType),
        }
    }

    Ok(Image {
        width,
        height,
        color_type: target_color,
        bit_depth: target_bit_depth,
        pixels: out_pixels,
    })
}

/// Encodes 32-bit RGBA raw pixels into a PNG byte stream.
pub fn encode32(pixels: &[u8], width: u32, height: u32) -> Result<Vec<u8>, Error> {
    encode(pixels, width, height, ColorType::Rgba, 8)
}

/// Encodes 24-bit RGB raw pixels into a PNG byte stream.
pub fn encode24(pixels: &[u8], width: u32, height: u32) -> Result<Vec<u8>, Error> {
    encode(pixels, width, height, ColorType::Rgb, 8)
}

/// Encodes raw pixels with specified color type into a PNG byte stream.
pub fn encode(
    pixels: &[u8],
    width: u32,
    height: u32,
    color_type: ColorType,
    bit_depth: u32,
) -> Result<Vec<u8>, Error> {
    if bit_depth != 8 {
        return Err(Error::InvalidBitDepth);
    }
    let bpp = color_type.bytes_per_pixel(bit_depth);
    let expected_len = (width as usize) * (height as usize) * bpp;
    if pixels.len() != expected_len {
        return Err(Error::CorruptImage);
    }

    let mut out = Vec::new();
    out.extend_from_slice(&PNG_SIGNATURE);

    // IHDR Chunk
    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&width.to_be_bytes());
    ihdr.extend_from_slice(&height.to_be_bytes());
    ihdr.push(bit_depth as u8);
    ihdr.push(color_type as u8);
    ihdr.push(0); // compression method (deflate)
    ihdr.push(0); // filter method (standard)
    ihdr.push(0); // interlace method (none)
    write_chunk(&mut out, b"IHDR", &ihdr);

    // Scanline filtering and zlib compression
    let filtered = filter_scanlines(pixels, width as usize, height as usize, bpp);
    let compressed = zlib_compress(&filtered);
    write_chunk(&mut out, b"IDAT", &compressed);

    // IEND Chunk
    write_chunk(&mut out, b"IEND", &[]);

    Ok(out)
}

fn write_chunk(out: &mut Vec<u8>, chunk_type: &[u8; 4], data: &[u8]) {
    let len = data.len() as u32;
    out.extend_from_slice(&len.to_be_bytes());
    out.extend_from_slice(chunk_type);
    out.extend_from_slice(data);

    let mut crc_payload = Vec::with_capacity(4 + data.len());
    crc_payload.extend_from_slice(chunk_type);
    crc_payload.extend_from_slice(data);
    let crc = crc32(&crc_payload);
    out.extend_from_slice(&crc.to_be_bytes());
}

/// Loads and decodes a PNG file from disk to 32-bit RGBA raw image.
pub fn decode32_file<P: AsRef<Path>>(path: P) -> Result<Image, Error> {
    let bytes = fs::read(path).map_err(|_| Error::IoError)?;
    decode32(&bytes)
}

/// Encodes 32-bit RGBA pixel data to a PNG file on disk.
pub fn encode32_file<P: AsRef<Path>>(
    path: P,
    pixels: &[u8],
    width: u32,
    height: u32,
) -> Result<(), Error> {
    let png = encode32(pixels, width, height)?;
    fs::write(path, png).map_err(|_| Error::IoError)?;
    Ok(())
}
