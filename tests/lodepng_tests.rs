use lodepng_safe_rust::{
    adler32, crc32, decode24, decode32, encode24, encode32, unfilter_scanlines, zlib_compress,
    zlib_decompress, ColorType, Error,
};

#[test]
fn test_crc32() {
    assert_eq!(crc32(b""), 0x00000000);
    assert_eq!(crc32(b"123456789"), 0xCBF43926);
    assert_eq!(crc32(b"IHDR"), 0xA8A1AE0A);
}

#[test]
fn test_adler32() {
    assert_eq!(adler32(b""), 0x00000001);
    assert_eq!(adler32(b"123456789"), 0x091E01DE);
    assert_eq!(adler32(b"Wikipedia"), 0x11E60398);
}

#[test]
fn test_zlib_compress_decompress_roundtrip() {
    let inputs: Vec<Vec<u8>> = vec![
        vec![],
        b"Hello, LodePNG Safe Rust!".to_vec(),
        (0..1000).map(|i| (i % 256) as u8).collect(),
        vec![42; 70000], // Spans multiple deflate blocks (> 65535 bytes)
    ];

    for data in inputs {
        let compressed = zlib_compress(&data);
        let decompressed = zlib_decompress(&compressed).expect("decompression failed");
        assert_eq!(decompressed, data);
    }
}

#[test]
fn test_encode_decode_rgba_roundtrip() {
    let width = 4;
    let height = 4;
    let mut pixels = Vec::new();
    for y in 0..height {
        for x in 0..width {
            pixels.push((x * 60) as u8);       // R
            pixels.push((y * 60) as u8);       // G
            pixels.push(((x + y) * 30) as u8); // B
            pixels.push(255);                  // A
        }
    }

    let png_bytes = encode32(&pixels, width, height).expect("encode32");
    assert!(png_bytes.starts_with(&[137, 80, 78, 71, 13, 10, 26, 10]));

    let decoded = decode32(&png_bytes).expect("decode32");
    assert_eq!(decoded.width, width);
    assert_eq!(decoded.height, height);
    assert_eq!(decoded.color_type, ColorType::Rgba);
    assert_eq!(decoded.bit_depth, 8);
    assert_eq!(decoded.pixels, pixels);
}

#[test]
fn test_encode_decode_rgb_roundtrip() {
    let width = 8;
    let height = 8;
    let mut pixels = Vec::new();
    for y in 0..height {
        for x in 0..width {
            pixels.push((x * 30) as u8); // R
            pixels.push((y * 30) as u8); // G
            pixels.push(128);            // B
        }
    }

    let png_bytes = encode24(&pixels, width, height).expect("encode24");
    let decoded = decode24(&png_bytes).expect("decode24");
    assert_eq!(decoded.width, width);
    assert_eq!(decoded.height, height);
    assert_eq!(decoded.color_type, ColorType::Rgb);
    assert_eq!(decoded.pixels, pixels);
}

#[test]
fn test_scanline_filters_unfiltering() {
    // 2x2 image, 1 byte per pixel (Grayscale)
    // Row 0: filter 0 (None): [10, 20]
    // Row 1: filter 1 (Sub):  [5, 5] -> recon [5, 10]
    let raw = vec![
        0, 10, 20, // Row 0: filter=0, data=[10, 20]
        1, 5, 5,   // Row 1: filter=1, data=[5, 5] -> left(0)+5=5, left(5)+5=10
    ];
    let recon = unfilter_scanlines(&raw, 2, 2, 1).expect("unfilter");
    assert_eq!(recon, vec![10, 20, 5, 10]);

    // Row 1: filter 2 (Up)
    let raw_up = vec![
        0, 10, 20,
        2, 1, 2, // up(10)+1 = 11, up(20)+2 = 22
    ];
    let recon_up = unfilter_scanlines(&raw_up, 2, 2, 1).expect("unfilter up");
    assert_eq!(recon_up, vec![10, 20, 11, 22]);

    // Row 1: filter 4 (Paeth)
    let raw_paeth = vec![
        0, 10, 20,
        4, 0, 0,
    ];
    let recon_paeth = unfilter_scanlines(&raw_paeth, 2, 2, 1).expect("unfilter paeth");
    assert_eq!(recon_paeth, vec![10, 20, 10, 20]);
}

#[test]
fn test_error_handling() {
    // Not PNG
    assert_eq!(decode32(b"NOT A PNG FILE").err(), Some(Error::NotPng));

    // Truncated signature
    assert_eq!(decode32(b"\x89PNG").err(), Some(Error::NotPng));

    // Valid signature but truncated header
    assert_eq!(
        decode32(&[137, 80, 78, 71, 13, 10, 26, 10]).err(),
        Some(Error::IhdrNotFound)
    );
}

#[test]
fn test_gradient_image_benchmark() {
    let width = 64;
    let height = 64;
    let mut pixels = vec![0u8; (width * height * 4) as usize];
    for y in 0..height {
        for x in 0..width {
            let idx = ((y * width + x) * 4) as usize;
            pixels[idx] = (x * 4) as u8;
            pixels[idx + 1] = (y * 4) as u8;
            pixels[idx + 2] = 200;
            pixels[idx + 3] = 255;
        }
    }

    let start = std::time::Instant::now();
    let png = encode32(&pixels, width, height).expect("encode 64x64");
    let encode_time = start.elapsed();

    let start_dec = std::time::Instant::now();
    let decoded = decode32(&png).expect("decode 64x64");
    let decode_time = start_dec.elapsed();

    println!("Encode 64x64 RGBA in {:?}", encode_time);
    println!("Decode 64x64 RGBA in {:?}", decode_time);

    assert_eq!(decoded.width, width);
    assert_eq!(decoded.height, height);
    assert_eq!(decoded.pixels, pixels);
}
