use gtk4::gdk::{Display, Monitor};
use gtk4::prelude::*;
use gtk4::{Application, Box, Orientation, Window};
use rusty_de::window::dock::Dock;

#[test]
fn test_close_leaves_no_dock_windows_behind() {
    if gtk4::init().is_err() || !gtk4_layer_shell::is_supported() {
        eprintln!("skipped: needs a compositor with layer shell");
        return;
    }
    let monitor = Display::default()
        .and_then(|display| display.monitors().item(0))
        .and_downcast::<Monitor>()
        .expect("a monitor");
    let app = Application::builder().build();
    let before = Window::list_toplevels().len();

    let status = Box::new(Orientation::Horizontal, 0);
    let dock = Dock::new(&app, &monitor, status.upcast());
    assert_eq!(Window::list_toplevels().len(), before + 2);

    dock.close();

    assert_eq!(Window::list_toplevels().len(), before);
}
