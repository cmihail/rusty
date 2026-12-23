use gtk4::cairo;
use gtk4::prelude::*;
use gtk4::{Application, ApplicationWindow, DrawingArea};
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use std::cell::Cell;
use std::f64::consts::FRAC_PI_2;
use std::rc::Rc;
use std::time::Duration;

use super::hot_corner::CornerType;
use crate::config::{rgb, Config, HintColor, HintStyle, Rgb};

// Fits the ripple at its widest at `MAX_HINT_SIZE`.
const WINDOW_SIZE: i32 = 190;
const CANCEL_US: f64 = 140_000.0;
const FIRE_US: f64 = 240_000.0;
const ACCENT_COLOR: &str = "theme_selected_bg_color";
const FALLBACK_COLOR: Rgb = (0.91, 0.33, 0.13);

#[derive(Debug, Clone, Copy, PartialEq)]
enum Phase {
    Idle,
    Holding { start: i64, delay_us: f64 },
    Cancelling { start: i64, from: f64 },
    Firing { start: i64 },
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Frame {
    hold: f64,
    fire: f64,
}

impl Phase {
    fn frame(self, now: i64) -> Option<Frame> {
        // The frame clock can report a time slightly before the phase started.
        let elapsed = |start: i64| (now - start).max(0) as f64;
        match self {
            Phase::Idle => None,
            Phase::Holding { start, delay_us } => Some(Frame {
                hold: (elapsed(start) / delay_us.max(1.0)).min(1.0),
                fire: 0.0,
            }),
            Phase::Cancelling { start, from } => {
                let hold = from - elapsed(start) / CANCEL_US;
                (hold > 0.0).then_some(Frame { hold, fire: 0.0 })
            }
            Phase::Firing { start } => {
                let fire = elapsed(start) / FIRE_US;
                (fire < 1.0).then_some(Frame { hold: 1.0, fire })
            }
        }
    }
}

/// Click-through overlay that animates while the pointer waits in a hot corner.
///
/// The window stays mapped and draws nothing when idle, because Hyprland would
/// play its own layer animation on every map.
#[derive(Clone)]
pub struct Hint {
    window: ApplicationWindow,
    area: DrawingArea,
    phase: Rc<Cell<Phase>>,
    frame: Rc<Cell<Option<Frame>>>,
    color: Rc<Cell<Rgb>>,
    ticking: Rc<Cell<bool>>,
}

impl Hint {
    pub fn new(app: &Application, monitor: &gtk4::gdk::Monitor, corner_type: CornerType) -> Self {
        let (horizontal, vertical) = match corner_type {
            CornerType::TopLeft => (Edge::Left, Edge::Top),
            CornerType::TopRight => (Edge::Right, Edge::Top),
            CornerType::BottomLeft => (Edge::Left, Edge::Bottom),
            CornerType::BottomRight => (Edge::Right, Edge::Bottom),
        };
        let window = create_window(app, monitor, horizontal, vertical);

        let area = DrawingArea::builder()
            .content_width(WINDOW_SIZE)
            .content_height(WINDOW_SIZE)
            .build();
        let frame = Rc::new(Cell::new(None::<Frame>));
        let color = Rc::new(Cell::new(FALLBACK_COLOR));
        area.set_draw_func({
            let frame = frame.clone();
            let color = color.clone();
            move |_, cr, width, height| {
                let Some(frame) = frame.get() else {
                    return;
                };
                if horizontal == Edge::Right {
                    cr.translate(width as f64, 0.0);
                    cr.scale(-1.0, 1.0);
                }
                if vertical == Edge::Bottom {
                    cr.translate(0.0, height as f64);
                    cr.scale(1.0, -1.0);
                }
                draw_hint(cr, frame, color.get());
            }
        });

        window.set_child(Some(&area));
        window.set_visible(true);

        Self {
            window,
            area,
            phase: Rc::new(Cell::new(Phase::Idle)),
            frame,
            color,
            ticking: Rc::new(Cell::new(false)),
        }
    }

    pub fn start(&self, delay: Duration) {
        if Config::instance().hint() == HintStyle::None {
            return;
        }
        self.color.set(resolve_color(&self.area));
        self.animate(Phase::Holding {
            start: glib::monotonic_time(),
            delay_us: delay.as_micros() as f64,
        });
    }

    pub fn cancel(&self) {
        let now = glib::monotonic_time();
        if let phase @ Phase::Holding { .. } = self.phase.get() {
            let from = phase.frame(now).map_or(0.0, |frame| frame.hold);
            self.animate(Phase::Cancelling { start: now, from });
        }
    }

    pub fn fire(&self) {
        if let Phase::Holding { .. } = self.phase.get() {
            self.animate(Phase::Firing {
                start: glib::monotonic_time(),
            });
        }
    }

    pub fn close(&self) {
        self.window.set_visible(false);
        self.window.close();
    }

    fn animate(&self, phase: Phase) {
        self.phase.set(phase);
        if self.ticking.replace(true) {
            return;
        }
        let phase = self.phase.clone();
        let frame = self.frame.clone();
        let ticking = self.ticking.clone();
        self.area.add_tick_callback(move |area, clock| {
            let next = phase.get().frame(clock.frame_time());
            // A finished hold looks the same on every frame until it fires or cancels.
            if frame.replace(next) != next {
                area.queue_draw();
            }
            if next.is_some() {
                return glib::ControlFlow::Continue;
            }
            phase.set(Phase::Idle);
            ticking.set(false);
            glib::ControlFlow::Break
        });
    }
}

fn create_window(
    app: &Application,
    monitor: &gtk4::gdk::Monitor,
    horizontal: Edge,
    vertical: Edge,
) -> ApplicationWindow {
    let window = ApplicationWindow::builder()
        .application(app)
        .decorated(false)
        .build();
    window.init_layer_shell();
    window.set_layer(Layer::Overlay);
    window.set_monitor(Some(monitor));
    window.set_namespace(Some("HotCornerHint"));
    window.set_keyboard_mode(KeyboardMode::None);
    window.set_exclusive_zone(-1);
    window.add_css_class("HotCornerHint");

    window.set_anchor(horizontal, true);
    window.set_anchor(vertical, true);

    window.connect_map(|window| {
        if let Some(surface) = window.surface() {
            surface.set_input_region(&cairo::Region::create());
        }
    });

    window
}

fn draw_hint(cr: &cairo::Context, frame: Frame, color: Rgb) {
    let config = Config::instance();
    let size = config.hint_size() as f64;
    let result = match config.hint() {
        HintStyle::None => Ok(()),
        HintStyle::Ripple => draw_ripple(cr, frame, size, color),
    };
    if let Err(e) = result {
        eprintln!("Failed to draw hot corner hint: {}", e);
    }
}

fn resolve_color(area: &DrawingArea) -> Rgb {
    let theme_color = |name: &str| area.style_context().lookup_color(name).map(|c| rgb(&c));
    let configured = match Config::instance().hint_color() {
        Some(HintColor::Fixed(color)) => Some(color),
        Some(HintColor::Theme(name)) => {
            let color = theme_color(&name);
            if color.is_none() {
                eprintln!("The GTK theme has no color \"{}\" for hint_color", name);
            }
            color
        }
        None => None,
    };
    configured
        .or_else(|| theme_color(ACCENT_COLOR))
        .unwrap_or(FALLBACK_COLOR)
}

fn lighten((r, g, b): Rgb) -> Rgb {
    let mix = |c: f64| c + (1.0 - c) * 0.6;
    (mix(r), mix(g), mix(b))
}

fn ease_out(x: f64) -> f64 {
    1.0 - (1.0 - x).powi(3)
}

fn set_color(cr: &cairo::Context, (r, g, b): Rgb, alpha: f64) {
    cr.set_source_rgba(r, g, b, alpha);
}

fn fill_quarter_disc(cr: &cairo::Context, radius: f64) -> Result<(), cairo::Error> {
    cr.move_to(0.0, 0.0);
    cr.arc(0.0, 0.0, radius, 0.0, FRAC_PI_2);
    cr.close_path();
    cr.fill()
}

fn stroke_quarter_arc(cr: &cairo::Context, radius: f64) -> Result<(), cairo::Error> {
    cr.new_path();
    cr.arc(0.0, 0.0, radius, 0.0, FRAC_PI_2);
    cr.stroke()
}

fn draw_ripple(
    cr: &cairo::Context,
    frame: Frame,
    size: f64,
    accent: Rgb,
) -> Result<(), cairo::Error> {
    let alpha = 1.0 - frame.fire;
    cr.set_line_width((size * 0.025).max(1.5));
    for ring in 0..3 {
        let progress = (frame.hold * 1.7 - ring as f64 * 0.32).clamp(0.0, 1.0);
        if progress == 0.0 {
            continue;
        }
        let radius = size * 1.3 * ease_out(progress) * (1.0 + frame.fire * 0.5);
        set_color(cr, accent, 0.2 * alpha);
        fill_quarter_disc(cr, radius)?;
        set_color(cr, lighten(accent), (1.0 - progress * 0.55) * alpha);
        stroke_quarter_arc(cr, radius)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::MAX_HINT_SIZE;

    #[test]
    fn hold_fills_over_the_delay_and_stays_full() {
        let phase = Phase::Holding {
            start: 1_000,
            delay_us: 400_000.0,
        };
        assert_eq!(phase.frame(0).unwrap().hold, 0.0);
        assert_eq!(phase.frame(201_000).unwrap().hold, 0.5);
        assert_eq!(phase.frame(900_000).unwrap().hold, 1.0);
    }

    #[test]
    fn zero_delay_is_finite() {
        let phase = Phase::Holding {
            start: 0,
            delay_us: 0.0,
        };
        assert_eq!(phase.frame(0).unwrap().hold, 0.0);
        assert_eq!(phase.frame(16_000).unwrap().hold, 1.0);
    }

    #[test]
    fn cancel_shrinks_from_the_current_progress_then_ends() {
        let phase = Phase::Cancelling {
            start: 0,
            from: 0.5,
        };
        assert_eq!(phase.frame(0).unwrap().hold, 0.5);
        assert_eq!(phase.frame(70_000), None);
    }

    #[test]
    fn fire_ends() {
        let phase = Phase::Firing { start: 0 };
        assert_eq!(phase.frame(120_000).unwrap().fire, 0.5);
        assert_eq!(phase.frame(240_000), None);
    }

    #[test]
    fn ripple_draws_inside_the_window() {
        let limit = WINDOW_SIZE as f64;
        let longest = Frame {
            hold: 1.0,
            fire: 0.99,
        };
        let surface = cairo::RecordingSurface::create(cairo::Content::ColorAlpha, None)
            .expect("recording surface");
        let cr = cairo::Context::new(&surface).expect("context");
        draw_ripple(&cr, longest, MAX_HINT_SIZE as f64, (0.7, 0.3, 0.7)).expect("draw");
        let (x, y, width, height) = surface.ink_extents();
        assert!(width > 0.0 && height > 0.0);
        assert!(x + width <= limit && y + height <= limit);
    }
}
