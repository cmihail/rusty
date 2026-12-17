use glib::prelude::ObjectExt;
use glib::subclass::prelude::*;
use glib::Object;
use gtk4::glib;
use serde::Deserialize;
use std::cell::RefCell;
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Default, Deserialize)]
pub struct ConfigData {
    #[serde(default)]
    pub bluetooth: BluetoothConfig,
    #[serde(default)]
    pub dock: DockConfig,
    #[serde(default)]
    pub cursor: Option<CursorConfig>,
}

/// The cursor theme that cursor alerts switch from. Without it there are no cursor alerts.
#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct CursorConfig {
    pub theme: String,
    #[serde(default = "default_cursor_size")]
    pub size: u32,
}

fn default_cursor_size() -> u32 {
    24
}

#[derive(Debug, Clone, Deserialize)]
pub struct DockConfig {
    /// Read when the bars are created, so a change needs a restart.
    #[serde(default = "default_dock_enabled")]
    pub enabled: bool,
    /// Desktop entry ids, without `.desktop`, in dock order.
    #[serde(default)]
    pub pinned: Vec<String>,
    /// The main monitor's position, and the default for the other monitors.
    #[serde(default)]
    pub position: DockPosition,
    /// Positions of the other monitors, by monitor key, where they differ from the main one.
    #[serde(default)]
    pub positions: HashMap<String, DockPosition>,
}

fn default_dock_enabled() -> bool {
    true
}

impl Default for DockConfig {
    fn default() -> Self {
        Self {
            enabled: default_dock_enabled(),
            pinned: Vec::new(),
            position: DockPosition::default(),
            positions: HashMap::new(),
        }
    }
}

impl DockConfig {
    pub fn position_for(&self, monitor_key: &str, is_main: bool) -> DockPosition {
        if is_main {
            return self.position;
        }
        self.positions
            .get(monitor_key)
            .copied()
            .unwrap_or(self.position)
    }

    /// An entry equal to the main position is dropped, so the monitor follows the main one.
    pub fn set_position_for(&mut self, monitor_key: &str, is_main: bool, position: DockPosition) {
        if is_main {
            self.position = position;
        } else if position == self.position {
            self.positions.remove(monitor_key);
        } else {
            self.positions.insert(monitor_key.to_string(), position);
        }
    }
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

    pub fn dock_positions(&self) -> HashMap<String, DockPosition> {
        self.imp().dock_positions.borrow().clone()
    }

    pub fn dock_position_for(&self, monitor_key: &str, is_main: bool) -> DockPosition {
        self.current().dock.position_for(monitor_key, is_main)
    }

    /// Writes the monitor's dock position to the config file, keeping the rest of it as it is.
    pub fn set_dock_position_for(
        &self,
        monitor_key: &str,
        is_main: bool,
        position: DockPosition,
    ) -> Result<(), String> {
        let mut config = self.current();
        config.dock.set_position_for(monitor_key, is_main, position);
        let contents = Self::read_file()?;
        let contents = if is_main {
            with_dock_position(&contents, position)?
        } else {
            let entry = config.dock.positions.get(monitor_key).copied();
            with_dock_monitor_position(&contents, monitor_key, entry)?
        };
        Self::write(contents)?;
        self.apply(config);
        Ok(())
    }

    fn current(&self) -> ConfigData {
        ConfigData {
            dock: DockConfig {
                pinned: self.dock_pinned(),
                position: self.dock_position(),
                positions: self.dock_positions(),
                ..Default::default()
            },
            bluetooth: BluetoothConfig {
                expected_devices: self.bluetooth_expected_devices(),
            },
            cursor: None,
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

    pub fn read() -> ConfigData {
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
        if self.dock_positions() != config.dock.positions {
            *self.imp().dock_positions.borrow_mut() = config.dock.positions;
            self.notify("dock-positions");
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

/// `contents` with `[dock.positions]` set to `position` for `monitor_key`, or without the
/// monitor's entry when `position` is `None`.
pub fn with_dock_monitor_position(
    contents: &str,
    monitor_key: &str,
    position: Option<DockPosition>,
) -> Result<String, String> {
    let mut document = parse(contents)?;
    let dock = dock_table(&mut document)?;
    let positions = dock
        .entry("positions")
        .or_insert_with(toml_edit::table)
        .as_table_like_mut()
        .ok_or("dock.positions in the config is not a table")?;
    match position {
        Some(position) => {
            positions.insert(monitor_key, toml_edit::value(position.as_str()));
        }
        None => {
            positions.remove(monitor_key);
        }
    }
    if positions.is_empty() {
        dock.remove("positions");
    }
    Ok(document.to_string())
}

fn parse(contents: &str) -> Result<toml_edit::DocumentMut, String> {
    contents
        .parse::<toml_edit::DocumentMut>()
        .map_err(|e| format!("invalid config: {}", e))
}

fn dock_table(
    document: &mut toml_edit::DocumentMut,
) -> Result<&mut dyn toml_edit::TableLike, String> {
    document
        .entry("dock")
        .or_insert_with(toml_edit::table)
        .as_table_like_mut()
        .ok_or_else(|| "dock in the config is not a table".to_string())
}

fn with_dock_value(contents: &str, key: &str, value: toml_edit::Value) -> Result<String, String> {
    let mut document = parse(contents)?;
    let dock = dock_table(&mut document)?;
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
        pub dock_positions: RefCell<HashMap<String, DockPosition>>,
    }

    impl Default for Config {
        fn default() -> Self {
            Self {
                bluetooth_expected_devices: RefCell::new(Vec::new()),
                dock_pinned: RefCell::new(Vec::new()),
                dock_position: Cell::new(DockPosition::default()),
                dock_positions: RefCell::new(HashMap::new()),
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
            *self.dock_positions.borrow_mut() = config.dock.positions;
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
                    glib::ParamSpecString::builder("dock-positions")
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
                "dock-positions" => format!("{:?}", self.dock_positions.borrow()).to_value(),
                _ => unimplemented!(),
            }
        }
    }
}
