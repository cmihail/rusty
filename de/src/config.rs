use glib::prelude::ObjectExt;
use glib::subclass::prelude::*;
use glib::Object;
use gtk4::glib;
use serde::Deserialize;
use std::cell::RefCell;
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Default, Deserialize)]
pub struct ConfigData {
    #[serde(default)]
    pub bluetooth: BluetoothConfig,
    #[serde(default)]
    pub dock: DockConfig,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct DockConfig {
    /// Desktop entry ids, without `.desktop`, in dock order.
    #[serde(default)]
    pub pinned: Vec<String>,
    #[serde(default)]
    pub position: DockPosition,
}

/// The screen edge the dock sits on.
#[derive(Debug, Clone, Copy, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum DockPosition {
    Top,
    #[default]
    Bottom,
    Left,
    Right,
}

impl DockPosition {
    pub const ALL: [DockPosition; 4] = [Self::Top, Self::Bottom, Self::Left, Self::Right];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Top => "top",
            Self::Bottom => "bottom",
            Self::Left => "left",
            Self::Right => "right",
        }
    }

    /// Whether the dock lays its items out in a row, along the top or bottom edge.
    pub fn is_horizontal(self) -> bool {
        matches!(self, Self::Top | Self::Bottom)
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct BluetoothConfig {
    #[serde(default)]
    pub expected_devices: Vec<ExpectedDevice>,
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct ExpectedDevice {
    pub address: String,
    #[serde(default)]
    #[allow(dead_code)]
    pub name: Option<String>,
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

    pub fn bluetooth_expected_devices(&self) -> Vec<ExpectedDevice> {
        self.imp().bluetooth_expected_devices.borrow().clone()
    }

    pub fn dock_pinned(&self) -> Vec<String> {
        self.imp().dock_pinned.borrow().clone()
    }

    /// Writes the pinned apps to the config file, keeping the rest of it as it is.
    pub fn set_dock_pinned(&self, pinned: Vec<String>) -> Result<(), String> {
        Self::write(with_dock_pinned(&Self::read_file()?, &pinned)?)?;
        let mut config = self.current();
        config.dock.pinned = pinned;
        self.apply(config);
        Ok(())
    }

    pub fn dock_position(&self) -> DockPosition {
        self.imp().dock_position.get()
    }

    /// Writes the dock position to the config file, keeping the rest of it as it is.
    pub fn set_dock_position(&self, position: DockPosition) -> Result<(), String> {
        Self::write(with_dock_position(&Self::read_file()?, position)?)?;
        let mut config = self.current();
        config.dock.position = position;
        self.apply(config);
        Ok(())
    }

    fn current(&self) -> ConfigData {
        ConfigData {
            dock: DockConfig {
                pinned: self.dock_pinned(),
                position: self.dock_position(),
            },
            bluetooth: BluetoothConfig {
                expected_devices: self.bluetooth_expected_devices(),
            },
        }
    }

    fn read_file() -> Result<String, String> {
        let path = Self::config_path();
        match fs::read_to_string(&path) {
            Ok(contents) => Ok(contents),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
            Err(e) => Err(format!("failed to read {}: {}", path.display(), e)),
        }
    }

    fn write(contents: String) -> Result<(), String> {
        let path = Self::config_path();
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        fs::write(&path, contents).map_err(|e| format!("failed to write {}: {}", path.display(), e))
    }

    pub fn reload(&self) {
        self.apply(Self::read());
    }

    fn read() -> ConfigData {
        fs::read_to_string(Self::config_path())
            .ok()
            .and_then(|contents| toml::from_str::<ConfigData>(&contents).ok())
            .unwrap_or_default()
    }

    fn apply(&self, config: ConfigData) {
        let devices = config.bluetooth.expected_devices;
        if self.bluetooth_expected_devices() != devices {
            *self.imp().bluetooth_expected_devices.borrow_mut() = devices;
            self.notify("bluetooth-expected-devices");
        }
        if self.dock_pinned() != config.dock.pinned {
            *self.imp().dock_pinned.borrow_mut() = config.dock.pinned;
            self.notify("dock-pinned");
        }
        if self.dock_position() != config.dock.position {
            self.imp().dock_position.set(config.dock.position);
            self.notify("dock-position");
        }
    }

    pub fn config_path() -> PathBuf {
        let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
        PathBuf::from(home).join(".config/rusty/de.toml")
    }
}

/// `contents` with `[dock] pinned` set to `pinned`, keeping its comments and layout.
pub fn with_dock_pinned(contents: &str, pinned: &[String]) -> Result<String, String> {
    let ids: toml_edit::Array = pinned.iter().map(String::as_str).collect();
    with_dock_value(contents, "pinned", ids.into())
}

/// `contents` with `[dock] position` set to `position`, keeping its comments and layout.
pub fn with_dock_position(contents: &str, position: DockPosition) -> Result<String, String> {
    with_dock_value(contents, "position", position.as_str().into())
}

fn with_dock_value(contents: &str, key: &str, value: toml_edit::Value) -> Result<String, String> {
    let mut document = contents
        .parse::<toml_edit::DocumentMut>()
        .map_err(|e| format!("invalid config: {}", e))?;
    let dock = document
        .entry("dock")
        .or_insert_with(toml_edit::table)
        .as_table_like_mut()
        .ok_or("dock in the config is not a table")?;
    match dock.get_mut(key) {
        Some(item) => *item = toml_edit::value(value),
        None => {
            dock.insert(key, toml_edit::value(value));
        }
    }
    Ok(document.to_string())
}

/// `pinned` with `id` removed when it is there, otherwise added at the end.
pub fn toggled_pin(mut pinned: Vec<String>, id: &str) -> Vec<String> {
    match pinned.iter().position(|pin| pin == id) {
        Some(index) => {
            pinned.remove(index);
        }
        None => pinned.push(id.to_string()),
    }
    pinned
}

/// Moves pinned `id` next to pinned `target`, after it when `after` is set.
pub fn moved_pin(mut pinned: Vec<String>, id: &str, target: &str, after: bool) -> Vec<String> {
    if id == target || !pinned.iter().any(|pin| pin == target) {
        return pinned;
    }
    let Some(from) = pinned.iter().position(|pin| pin == id) else {
        return pinned;
    };
    let moved = pinned.remove(from);
    let to = pinned
        .iter()
        .position(|pin| pin == target)
        .unwrap_or(pinned.len());
    pinned.insert(to + usize::from(after), moved);
    pinned
}

mod imp {
    use super::*;
    use glib::prelude::ToValue;
    use glib::subclass::prelude::*;
    use glib::{ParamSpec, ParamSpecBuilderExt};
    use std::cell::{Cell, RefCell};
    use std::sync::OnceLock;

    pub struct Config {
        pub bluetooth_expected_devices: RefCell<Vec<ExpectedDevice>>,
        pub dock_pinned: RefCell<Vec<String>>,
        pub dock_position: Cell<DockPosition>,
    }

    impl Default for Config {
        fn default() -> Self {
            Self {
                bluetooth_expected_devices: RefCell::new(Vec::new()),
                dock_pinned: RefCell::new(Vec::new()),
                dock_position: Cell::new(DockPosition::default()),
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

            let config = super::Config::read();
            *self.bluetooth_expected_devices.borrow_mut() = config.bluetooth.expected_devices;
            *self.dock_pinned.borrow_mut() = config.dock.pinned;
            self.dock_position.set(config.dock.position);
        }

        fn properties() -> &'static [ParamSpec] {
            static PROPERTIES: OnceLock<Vec<ParamSpec>> = OnceLock::new();
            PROPERTIES.get_or_init(|| {
                vec![
                    glib::ParamSpecString::builder("bluetooth-expected-devices")
                        .read_only()
                        .build(),
                    glib::ParamSpecString::builder("dock-pinned")
                        .read_only()
                        .build(),
                    glib::ParamSpecString::builder("dock-position")
                        .read_only()
                        .build(),
                ]
            })
        }

        fn property(&self, _id: usize, pspec: &ParamSpec) -> glib::Value {
            match pspec.name() {
                "bluetooth-expected-devices" => {
                    format!("{:?}", self.bluetooth_expected_devices.borrow()).to_value()
                }
                "dock-pinned" => format!("{:?}", self.dock_pinned.borrow()).to_value(),
                "dock-position" => self.dock_position.get().as_str().to_value(),
                _ => unimplemented!(),
            }
        }
    }
}
