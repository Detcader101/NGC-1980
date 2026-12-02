//! A PNG writer for evidence images: 8-bit RGBA, zlib from flate2. Nothing else in the port needs an image library.

use flate2::{Compression, Crc, write::ZlibEncoder};
use ngc_canvas::Pixels;
use std::io::Write;

fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], body: &[u8]) {
    out.extend_from_slice(&(body.len() as u32).to_be_bytes());
    let mut crc = Crc::new();
    crc.update(kind);
    crc.update(body);
    out.extend_from_slice(kind);
    out.extend_from_slice(body);
    out.extend_from_slice(&crc.sum().to_be_bytes());
}

/// The pixels as a PNG file (RGBA, not premultiplied, as they are).
pub fn png_bytes(p: &Pixels) -> Vec<u8> {
    let (w, h) = (p.width as usize, p.height as usize);
    let mut raw = Vec::with_capacity((w * 4 + 1) * h);
    for row in 0..h {
        raw.push(0); // filter: none
        raw.extend_from_slice(&p.data[row * w * 4..(row + 1) * w * 4]);
    }
    let mut z = ZlibEncoder::new(Vec::new(), Compression::default());
    z.write_all(&raw).expect("in-memory write");
    let idat = z.finish().expect("in-memory write");
    let mut out = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&p.width.to_be_bytes());
    ihdr.extend_from_slice(&p.height.to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]); // 8 bits, RGBA, deflate, adaptive filters, no interlace
    chunk(&mut out, b"IHDR", &ihdr);
    chunk(&mut out, b"IDAT", &idat);
    chunk(&mut out, b"IEND", &[]);
    out
}
