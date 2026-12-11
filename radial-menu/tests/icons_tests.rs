use gtk4::cairo::{Format, ImageSurface};
use rusty_radial_menu::icons::tint;

#[test]
fn tint_recolors_pixels_and_keeps_alpha() {
    let mut surf = ImageSurface::create(Format::ARgb32, 1, 1).unwrap();
    {
        let mut data = surf.data().unwrap();
        // Half-transparent grey, premultiplied BGRA.
        data.copy_from_slice(&[64, 64, 64, 128]);
    }
    let mut tinted = tint(surf, "ff0000").unwrap();
    let data = tinted.data().unwrap();
    assert_eq!(&data[..], &[0, 0, 128, 128]);
}
