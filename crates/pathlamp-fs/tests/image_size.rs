//! The size of an image from its header. The files of `tests/images` were
//! written by Pillow 12.1, and the sizes here are what it decodes them to,
//! their EXIF turn applied.

use pathlamp_fs::image_size;

#[test]
fn the_size_of_each_kind_of_file_is_the_decoder_s() {
    let files: [(&str, &[u8]); 6] = [
        ("png", include_bytes!("images/plain.png")),
        ("jpg", include_bytes!("images/plain.jpg")),
        ("gif", include_bytes!("images/plain.gif")),
        ("VP8", include_bytes!("images/lossy.webp")),
        ("VP8L", include_bytes!("images/lossless.webp")),
        ("VP8X", include_bytes!("images/alpha.webp")),
    ];
    for (kind, bytes) in files {
        assert_eq!(image_size(bytes), Some((5, 3)), "{kind}");
    }
}
