use glib::prelude::ObjectExt;
use glib::subclass::prelude::*;
use glib::Object;
use gtk4::glib;
use serde::Deserialize;
use std::cell::RefCell;
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum HintStyle {
    #[default]
    None,
    Ripple,
}

impl HintStyle {
    pub fn from_config(value: Option<&str>) -> Self {
        match value {
            None | Some("none") => HintStyle::None,
            Some("ripple") => HintStyle::Ripple,
            Some(other) => {
                eprintln!(
                    "Unknown hint \"{}\" in hot-corner.toml, expected none or ripple",
                    other
                );
                HintStyle::None
            }
        }
    }
}

pub const MAX_HINT_SIZE: u32 = 96;

pub type Rgb = (f64, f64, f64);

pub fn rgb(c: &gtk4::gdk::RGBA) -> Rgb {
    (c.red() as f64, c.green() as f64, c.blue() as f64)
}

#[derive(Debug, Clone, PartialEq)]
pub enum HintColor {
    Fixed(Rgb),
    Theme(String),
}

pub fn parse_hint_color(value: Option<&str>) -> Option<HintColor> {
    let value = value?;
    if let Some(name) = value.strip_prefix('@') {
        return Some(HintColor::Theme(name.to_string()));
    }
    match gtk4::gdk::RGBA::parse(value) {
        Ok(c) => Some(HintColor::Fixed(rgb(&c))),
        Err(e) => {
            eprintln!("Invalid hint_color \"{}\" in hot-corner.toml: {}", value, e);
            None
        }
    }
}

#[derive(Debug, Default, Deserialize, Clone)]
pub struct ConfigData {
    pub top_left_corner_command: Option<String>,
    pub top_left_corner_on_all_monitors: Option<bool>,
    pub top_right_corner_command: Option<String>,
    pub top_right_corner_on_all_monitors: Option<bool>,
    pub bottom_left_corner_command: Option<String>,
    pub bottom_left_corner_on_all_monitors: Option<bool>,
    pub bottom_right_corner_command: Option<String>,
    pub bottom_right_corner_on_all_monitors: Option<bool>,
    pub trigger_delay_ms: Option<u32>,
    pub hint: Option<String>,
    pub hint_color: Option<String>,
    pub hint_size: Option<u32>,
}

glib::wrapper! {
    pub struct Config(ObjectSubclass<imp::Config>);
}

thread_local! {
    static CONFIG_INSTANCE: RefCell<Option<Config>> = const { RefCell::new(None) };
}

impl Config {
    pub fn instance() -> Config {
        CONFIG_INSTANCE.with(|instance| {
            let mut instance_mut = instance.borrow_mut();
            if instance_mut.is_none() {
                let obj: Config = Object::builder().build();
                *instance_mut = Some(obj);
            }
            instance_mut.as_ref().unwrap().clone()
        })
    }

    pub fn top_left_corner_command(&self) -> Option<String> {
        self.imp().top_left_corner_command.borrow().clone()
    }

    pub fn top_left_corner_on_all_monitors(&self) -> bool {
        self.imp()
            .top_left_corner_on_all_monitors
            .borrow()
            .unwrap_or(false)
    }

    pub fn top_right_corner_command(&self) -> Option<String> {
        self.imp().top_right_corner_command.borrow().clone()
    }

    pub fn top_right_corner_on_all_monitors(&self) -> bool {
        self.imp()
            .top_right_corner_on_all_monitors
            .borrow()
            .unwrap_or(false)
    }

    pub fn bottom_left_corner_command(&self) -> Option<String> {
        self.imp().bottom_left_corner_command.borrow().clone()
    }

    pub fn bottom_left_corner_on_all_monitors(&self) -> bool {
        self.imp()
            .bottom_left_corner_on_all_monitors
            .borrow()
            .unwrap_or(false)
    }

    pub fn bottom_right_corner_command(&self) -> Option<String> {
        self.imp().bottom_right_corner_command.borrow().clone()
    }

    pub fn bottom_right_corner_on_all_monitors(&self) -> bool {
        self.imp()
            .bottom_right_corner_on_all_monitors
            .borrow()
            .unwrap_or(false)
    }

    pub fn trigger_delay_ms(&self) -> u32 {
        self.imp().trigger_delay_ms.borrow().unwrap_or(1000)
    }

    pub fn hint(&self) -> HintStyle {
        self.imp().hint.get()
    }

    pub fn hint_color(&self) -> Option<HintColor> {
        self.imp().hint_color.borrow().clone()
    }

    pub fn hint_size(&self) -> u32 {
        self.imp()
            .hint_size
            .get()
            .unwrap_or(MAX_HINT_SIZE)
            .min(MAX_HINT_SIZE)
    }

    pub fn reload(&self) {
        let config = fs::read_to_string(Self::config_path())
            .ok()
            .and_then(|contents| toml::from_str::<ConfigData>(&contents).ok())
            .unwrap_or_default();
        let imp = self.imp();

        imp.hint.set(HintStyle::from_config(config.hint.as_deref()));
        *imp.hint_color.borrow_mut() = parse_hint_color(config.hint_color.as_deref());
        imp.hint_size.set(config.hint_size);

        self.update_corners(&config);
        self.update_or_default(
            &imp.trigger_delay_ms,
            config.trigger_delay_ms,
            1000,
            "trigger-delay-ms",
        );
    }

    fn update_corners(&self, config: &ConfigData) {
        let imp = self.imp();
        self.update_command(
            &imp.top_left_corner_command,
            &config.top_left_corner_command,
            "top-left-corner-command",
        );
        self.update_or_default(
            &imp.top_left_corner_on_all_monitors,
            config.top_left_corner_on_all_monitors,
            false,
            "top-left-corner-on-all-monitors",
        );
        self.update_command(
            &imp.top_right_corner_command,
            &config.top_right_corner_command,
            "top-right-corner-command",
        );
        self.update_or_default(
            &imp.top_right_corner_on_all_monitors,
            config.top_right_corner_on_all_monitors,
            false,
            "top-right-corner-on-all-monitors",
        );
        self.update_command(
            &imp.bottom_left_corner_command,
            &config.bottom_left_corner_command,
            "bottom-left-corner-command",
        );
        self.update_or_default(
            &imp.bottom_left_corner_on_all_monitors,
            config.bottom_left_corner_on_all_monitors,
            false,
            "bottom-left-corner-on-all-monitors",
        );
        self.update_command(
            &imp.bottom_right_corner_command,
            &config.bottom_right_corner_command,
            "bottom-right-corner-command",
        );
        self.update_or_default(
            &imp.bottom_right_corner_on_all_monitors,
            config.bottom_right_corner_on_all_monitors,
            false,
            "bottom-right-corner-on-all-monitors",
        );
    }

    fn update_command(
        &self,
        field: &RefCell<Option<String>>,
        new: &Option<String>,
        property: &str,
    ) {
        if *field.borrow() != *new {
            field.replace(new.clone());
            self.notify(property);
        }
    }

    fn update_or_default<T: Copy + PartialEq>(
        &self,
        field: &RefCell<Option<T>>,
        new: Option<T>,
        default: T,
        property: &str,
    ) {
        let old = *field.borrow();
        if old.unwrap_or(default) != new.unwrap_or(default) {
            field.replace(new);
            self.notify(property);
        }
    }

    pub fn config_path() -> PathBuf {
        let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
        PathBuf::from(home).join(".config/rusty/hot-corner.toml")
    }
}

mod imp {
    use super::*;
    use glib::prelude::ToValue;
    use glib::subclass::prelude::*;
    use glib::{ParamSpec, ParamSpecBuilderExt, Value};
    use std::cell::{Cell, RefCell};
    use std::sync::OnceLock;

    pub struct Config {
        pub top_left_corner_command: RefCell<Option<String>>,
        pub top_left_corner_on_all_monitors: RefCell<Option<bool>>,
        pub top_right_corner_command: RefCell<Option<String>>,
        pub top_right_corner_on_all_monitors: RefCell<Option<bool>>,
        pub bottom_left_corner_command: RefCell<Option<String>>,
        pub bottom_left_corner_on_all_monitors: RefCell<Option<bool>>,
        pub bottom_right_corner_command: RefCell<Option<String>>,
        pub bottom_right_corner_on_all_monitors: RefCell<Option<bool>>,
        pub trigger_delay_ms: RefCell<Option<u32>>,
        pub hint: Cell<HintStyle>,
        pub hint_color: RefCell<Option<HintColor>>,
        pub hint_size: Cell<Option<u32>>,
    }

    impl Default for Config {
        fn default() -> Self {
            Self {
                top_left_corner_command: RefCell::new(None),
                top_left_corner_on_all_monitors: RefCell::new(None),
                top_right_corner_command: RefCell::new(None),
                top_right_corner_on_all_monitors: RefCell::new(None),
                bottom_left_corner_command: RefCell::new(None),
                bottom_left_corner_on_all_monitors: RefCell::new(None),
                bottom_right_corner_command: RefCell::new(None),
                bottom_right_corner_on_all_monitors: RefCell::new(None),
                trigger_delay_ms: RefCell::new(None),
                hint: Cell::new(HintStyle::None),
                hint_color: RefCell::new(None),
                hint_size: Cell::new(None),
            }
        }
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Config {
        const NAME: &'static str = "Config";
        type Type = super::Config;
    }

    impl ObjectImpl for Config {
        fn constructed(&self) {
            self.parent_constructed();

            // Load initial config
            let config_path = super::Config::config_path();
            if let Ok(contents) = std::fs::read_to_string(&config_path) {
                if let Ok(config) = toml::from_str::<ConfigData>(&contents) {
                    *self.top_left_corner_command.borrow_mut() = config.top_left_corner_command;
                    *self.top_left_corner_on_all_monitors.borrow_mut() =
                        config.top_left_corner_on_all_monitors;
                    *self.top_right_corner_command.borrow_mut() = config.top_right_corner_command;
                    *self.top_right_corner_on_all_monitors.borrow_mut() =
                        config.top_right_corner_on_all_monitors;
                    *self.bottom_left_corner_command.borrow_mut() =
                        config.bottom_left_corner_command;
                    *self.bottom_left_corner_on_all_monitors.borrow_mut() =
                        config.bottom_left_corner_on_all_monitors;
                    *self.bottom_right_corner_command.borrow_mut() =
                        config.bottom_right_corner_command;
                    *self.bottom_right_corner_on_all_monitors.borrow_mut() =
                        config.bottom_right_corner_on_all_monitors;
                    *self.trigger_delay_ms.borrow_mut() = config.trigger_delay_ms;
                    self.hint
                        .set(HintStyle::from_config(config.hint.as_deref()));
                    *self.hint_color.borrow_mut() = parse_hint_color(config.hint_color.as_deref());
                    self.hint_size.set(config.hint_size);
                }
            }
        }

        fn properties() -> &'static [ParamSpec] {
            static PROPERTIES: OnceLock<Vec<ParamSpec>> = OnceLock::new();
            PROPERTIES.get_or_init(|| {
                vec![
                    glib::ParamSpecString::builder("top-left-corner-command")
                        .read_only()
                        .build(),
                    glib::ParamSpecBoolean::builder("top-left-corner-on-all-monitors")
                        .read_only()
                        .build(),
                    glib::ParamSpecString::builder("top-right-corner-command")
                        .read_only()
                        .build(),
                    glib::ParamSpecBoolean::builder("top-right-corner-on-all-monitors")
                        .read_only()
                        .build(),
                    glib::ParamSpecString::builder("bottom-left-corner-command")
                        .read_only()
                        .build(),
                    glib::ParamSpecBoolean::builder("bottom-left-corner-on-all-monitors")
                        .read_only()
                        .build(),
                    glib::ParamSpecString::builder("bottom-right-corner-command")
                        .read_only()
                        .build(),
                    glib::ParamSpecBoolean::builder("bottom-right-corner-on-all-monitors")
                        .read_only()
                        .build(),
                    glib::ParamSpecUInt::builder("trigger-delay-ms")
                        .read_only()
                        .build(),
                ]
            })
        }

        fn property(&self, _id: usize, pspec: &ParamSpec) -> Value {
            match pspec.name() {
                "top-left-corner-command" => self.top_left_corner_command.borrow().to_value(),
                "top-left-corner-on-all-monitors" => self
                    .top_left_corner_on_all_monitors
                    .borrow()
                    .unwrap_or(false)
                    .to_value(),
                "top-right-corner-command" => self.top_right_corner_command.borrow().to_value(),
                "top-right-corner-on-all-monitors" => self
                    .top_right_corner_on_all_monitors
                    .borrow()
                    .unwrap_or(false)
                    .to_value(),
                "bottom-left-corner-command" => self.bottom_left_corner_command.borrow().to_value(),
                "bottom-left-corner-on-all-monitors" => self
                    .bottom_left_corner_on_all_monitors
                    .borrow()
                    .unwrap_or(false)
                    .to_value(),
                "bottom-right-corner-command" => {
                    self.bottom_right_corner_command.borrow().to_value()
                }
                "bottom-right-corner-on-all-monitors" => self
                    .bottom_right_corner_on_all_monitors
                    .borrow()
                    .unwrap_or(false)
                    .to_value(),
                "trigger-delay-ms" => self.trigger_delay_ms.borrow().unwrap_or(1000).to_value(),
                _ => unimplemented!(),
            }
        }
    }
}
