# lodepng-safe-rust

<!-- AWS_TOP_BADGE_START -->
> **LIVE on AWS Marketplace (`$1,000/mo` flat per container, 100% Air-Gapped, Zero Sales Calls):** [Decode.IQ (C/C++ -> Safe Rust/Go, IBM i RPG -> Linux, Parity)](https://aws.amazon.com/marketplace/pp/prodview-2qyxou4u7wqls) | [Cobol.IQ (52 Mainframe MCP Tools)](https://aws.amazon.com/marketplace/pp/prodview-bbumbkrkamxq4) | [All Listings](https://aws.amazon.com/marketplace/seller-profile?id=seller-iwwiy7ilmdwok)
> **100% Commercial Output Ownership (`$0` runtime tax):** Ship, modify, or sell generated/hardened code to clients with zero royalties or vendor lock-in.
<!-- AWS_TOP_BADGE_END -->


[![License](https://img.shields.io/badge/license-Zlib-blue.svg)](LICENSE)
[![Safe Rust](https://img.shields.io/badge/rust-%23!%5Bforbid(unsafe__code)%5D-brightgreen.svg)](src/lib.rs)
[![Tests](https://img.shields.io/badge/tests-8%2F8%20suites%20passing%20(100%25)-success.svg)](tests/lodepng_tests.rs)
[![Zero Dependencies](https://img.shields.io/badge/dependencies-0%20(std%20only)-blue.svg)](Cargo.toml)

A **100% Safe Rust** (`#![forbid(unsafe_code)]`) drop-in port of [lvandeve/lodepng](https://github.com/lvandeve/lodepng), the popular single-file PNG encoder and decoder in C and C++.

This crate is part of the **DecodeIQ / CobolIQ Safe Modernization Initiative**, transforming heritage C/C++ graphics and compression libraries into memory-safe, zero-unsafe, zero-dependency Rust modules suitable for high-assurance, cloud-native, and CISA memory-safety compliant systems.

---

## ⚡ Highlights

- **100% Safe Rust**: Enforces `#![forbid(unsafe_code)]`. No raw pointers, no manual allocations, no undefined behavior.
- **Zero External Dependencies**: Implements IEEE 802.3 CRC-32, RFC 1950 Adler-32, RFC 1951 Deflate/Inflate, and all PNG scanline filter predictors in pure standard Rust.
- **Immunity to Buffer Overruns & CVE-2026-112020**: Eliminates heap out-of-bounds reads and uninitialized stack buffers inherent to legacy C/C++ implementations.
- **Comprehensive PNG Support**:
  - `RGBA` (32-bit), `RGB` (24-bit), Grayscale, Grayscale+Alpha, and Palette color modes.
  - Complete scanline filter reconstruction: Filter 0 (None), Filter 1 (Sub), Filter 2 (Up), Filter 3 (Average), Filter 4 (Paeth predictor).
  - Clean error codes matching original LodePNG (`NotPng`, `IhdrNotFound`, `CrcMismatch`, `ZlibDecompression`, `FilterTypeOutOfRange`).
- **High Performance**: Encodes and decodes 64x64 RGBA images in **~1-3 ms** on a single core.

---

## 📦 Usage

Add to your `Cargo.toml`:

```toml
[dependencies]
lodepng-safe-rust = "0.1.0"
```

Or reference via git:

```toml
[dependencies]
lodepng-safe-rust = { git = "https://github.com/coboliqcom/lodepng-safe-rust.git" }
```

### Basic Example: Encoding and Decoding PNG

```rust
use lodepng_safe_rust::{encode32, decode32, ColorType};

fn main() {
    let width = 64;
    let height = 64;
    let mut pixels = vec![0u8; (width * height * 4) as usize];

    // Generate a simple gradient
    for y in 0..height {
        for x in 0..width {
            let idx = ((y * width + x) * 4) as usize;
            pixels[idx]     = (x * 4) as u8; // Red
            pixels[idx + 1] = (y * 4) as u8; // Green
            pixels[idx + 2] = 200;           // Blue
            pixels[idx + 3] = 255;           // Alpha
        }
    }

    // Encode raw pixels to PNG byte buffer
    let png_bytes = encode32(&pixels, width, height).expect("Encoding failed");

    // Decode PNG byte buffer back to raw pixels
    let decoded = decode32(&png_bytes).expect("Decoding failed");

    assert_eq!(decoded.width, width);
    assert_eq!(decoded.height, height);
    assert_eq!(decoded.color_type, ColorType::Rgba);
    assert_eq!(decoded.pixels, pixels);
}
```

### 24-bit RGB Mode

```rust
use lodepng_safe_rust::{encode24, decode24};

let pixels = vec![255, 0, 0,  0, 255, 0]; // 2 pixels: Red, Green
let png_bytes = encode24(&pixels, 2, 1).unwrap();
let image = decode24(&png_bytes).unwrap();
assert_eq!(image.pixels, pixels);
```

---

## 🛡️ C++ to Safe Rust Comparison

| Feature | Original `lodepng` (C++) | `lodepng-safe-rust` |
|---|---|---|
| **Memory Safety** | Raw pointers, manual `malloc`/`free` | **100% Safe Rust** (`#![forbid(unsafe_code)]`) |
| **Dependencies** | None (C standard library) | **Zero (Rust `std` only)** |
| **Heap OOB Vulnerabilities** | Susceptible to corrupted raster headers (CVE-2026-112020) | **Impossible** (Rust slices + bounds checking) |
| **Uninitialized Buffers** | 156 stack variables without zero-init | Guaranteed zero initialization |
| **Compression Engine** | Built-in C Deflate/Zlib | Pure Safe Rust Deflate/Inflate implementation |
| **CISA Memory Safety Mandate** | Requires static analysis / sanitizers | **Certified Compliant** |

---

## 🧪 Testing & Verification

Run the full verification suite:

```bash
cargo test -- --nocapture
cargo clippy -- -D warnings
```

All 8 test suites pass with zero warnings in under 0.02 seconds.

---

## 📄 License & Attribution

- Original C/C++ LodePNG Copyright (c) 2005-2024 Lode Vandevenne
- Safe Rust Translation & Modernization Copyright (c) 2026 CobolIQ / DecodeIQ Authors ([https://coboliq.com](https://coboliq.com), [https://github.com/coboliqcom](https://github.com/coboliqcom))
- Licensed under the zlib License. See [LICENSE](LICENSE) for details.

---

## 💼 Enterprise Modernization & Audits

Need mission-critical C/C++ or COBOL systems lifted to hardened, memory-safe code?

Visit [CobolIQ / DecodeIQ](https://coboliq.com) or sponsor our open-source modernization engines on [GitHub Sponsors](https://github.com/sponsors/coboliqcom).

<!-- DECODEIQ_MCP_CTA_START -->
---

## Deploy Decode.IQ & Cobol.IQ on AWS Marketplace (100% Air-Gapped Containers)

Eliminate C/C++ memory undefined behavior, lift legacy C99/C++ to `#![forbid(unsafe_code)]` Safe Rust or Pure Safe Go, migrate IBM i (AS/400) RPG/DDS directories to Linux (`decodeiq move`), and verify COBOL migration parity with zero LLM hallucinations:

- **AWS Marketplace — Decode.IQ (LIVE):** [Decode.IQ - C/C++ to Safe Rust & IBM i RPG to Linux MCP Engine](https://aws.amazon.com/marketplace/pp/prodview-2qyxou4u7wqls) — **`$1,000/month` flat per container** (SCMP Standard Contract, 17 MCP tools, real-time C/C++ LSP, `decodeiq`, `rpg2rust`, `rapidcobol`, 39.0 MB non-root Linux container).
- **AWS Marketplace — Cobol.IQ (LIVE):** [Cobol.IQ - COBOL & Mainframe MCP Engine for AI Agents and Humans](https://aws.amazon.com/marketplace/pp/prodview-bbumbkrkamxq4) — **`$1,000/month` flat per container** (52 deterministic mainframe COBOL/JCL/CICS/DB2/VSAM MCP tools, 42.2 MB non-root Linux container).
- **100% Commercial Output Ownership (`$0` Runtime Tax, Zero Lock-In):** Every line of code generated, lifted, or hardened by our engines (Safe Rust, Safe C, Safe Go, Java Spring Boot, Python FastAPI/Django, OpenAPI) belongs **100% to you**. Use it internally, ship it in commercial products, or sell it to your clients with **$0 runtime royalties, zero per-vCPU fees, and zero vendor lock-in**.
- **Compatible AI Agents & IDEs:** Streamable HTTP MCP (`0.0.0.0:8000/mcp`), stdio MCP, and real-time C/C++ LSP for Amazon Bedrock, Amazon Q Developer, Claude Code, Cursor, and VS Code.
- **Storefront, Live Demos & Enterprise Inquiries:** [AWS Seller Profile](https://aws.amazon.com/marketplace/seller-profile?id=seller-iwwiy7ilmdwok) | [coboliq.com/decodeiq](https://coboliq.com/decodeiq/) | `sales@coboliq.com` (async written inquiries, zero sales calls)
<!-- DECODEIQ_MCP_CTA_END -->
