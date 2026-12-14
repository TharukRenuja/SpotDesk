//! Linux launcher artwork must decode at its installed hicolor size.
#[test]
fn linux_icon_is_a_transparent_512_pixel_png() {
    let icon = image::load_from_memory(include_bytes!("../packaging/icons/spotdesk.png"))
        .expect("SpotDesk launcher PNG")
        .to_rgba8();
    assert_eq!(icon.dimensions(), (512, 512));
    assert_eq!(icon.get_pixel(0, 0)[3], 0);
    assert_eq!(icon.get_pixel(256, 256)[3], 0, "waveform cutout");
    assert!(icon.pixels().any(|pixel| pixel.0 == [30, 215, 96, 255]));
}
