//! The Android side of Breeze: hands the downloaded add-on to Minecraft and
//! opens the game. All of it goes through Android's own intents (a content
//! URI from a FileProvider, read-only, granted to the game alone), so the app
//! never writes into the game's folders. Kotlin: `android/src/main/java`.
//!
//! Only the app's Rust calls this; the page has no command here.

use serde::Deserialize;
use std::path::PathBuf;
use tauri::{
    plugin::{Builder, TauriPlugin},
    Manager, Runtime,
};

/// Minecraft (Bedrock Edition) on Android.
pub const GAME_PACKAGE: &str = "com.mojang.minecraftpe";

/// What Kotlin answers to a hand-off or a launch.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Outcome {
    pub ok: bool,
    /// `not_installed`, `bad_name`, `missing` or `game_refused` when `ok` is false.
    pub reason: Option<String>,
}

/// A file the player picked or opened with Breeze, copied by Kotlin into the
/// app's cache/incoming/ (never shared with any app) for its checks.
#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Incoming {
    #[serde(default)]
    pub ok: bool,
    #[serde(default)]
    pub none: bool,
    pub path: Option<String>,
    pub name: Option<String>,
    pub size: Option<u64>,
    /// `picker`, `open` or `share`.
    pub source: Option<String>,
    /// `cancelled`, `too_big`, `read_failed` or `no_picker` when `ok` is false.
    pub reason: Option<String>,
}

#[cfg_attr(not(target_os = "android"), allow(dead_code))]
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct GameStatus {
    installed: bool,
}

#[cfg_attr(not(target_os = "android"), allow(dead_code))]
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct AddonDir {
    path: String,
}

pub struct Handoff<R: Runtime> {
    #[cfg(target_os = "android")]
    handle: tauri::plugin::PluginHandle<R>,
    #[cfg(not(target_os = "android"))]
    _runtime: std::marker::PhantomData<fn() -> R>,
}

#[cfg(target_os = "android")]
impl<R: Runtime> Handoff<R> {
    fn call<T: serde::de::DeserializeOwned>(&self, command: &str, payload: serde_json::Value) -> Result<T, String> {
        self.handle
            .run_mobile_plugin::<T>(command, payload)
            .map_err(|e| format!("Android said no: {e}"))
    }

    /// Whether Minecraft is installed on this phone.
    pub fn game_installed(&self) -> Result<bool, String> {
        Ok(self.call::<GameStatus>("gameStatus", serde_json::json!({}))?.installed)
    }

    /// The folder the add-on must be saved in before it is handed over (the
    /// app's own cache, the only folder the FileProvider shares).
    pub fn addon_dir(&self) -> Result<PathBuf, String> {
        Ok(PathBuf::from(self.call::<AddonDir>("addonDir", serde_json::json!({}))?.path))
    }

    /// Hands `<addon_dir>/<file_name>` to Minecraft, which imports it itself.
    pub fn share_addon(&self, file_name: &str) -> Result<Outcome, String> {
        self.call("shareAddon", serde_json::json!({ "fileName": file_name, "folder": "addon" }))
    }

    /// The folder a checked pack is moved to before the hand-off.
    pub fn packs_dir(&self) -> Result<PathBuf, String> {
        Ok(PathBuf::from(self.call::<AddonDir>("packsDir", serde_json::json!({}))?.path))
    }

    /// Hands `<packs_dir>/<file_name>` to Minecraft.
    pub fn share_pack(&self, file_name: &str) -> Result<Outcome, String> {
        self.call("shareAddon", serde_json::json!({ "fileName": file_name, "folder": "packs" }))
    }

    /// Android's file picker; waits for the player's choice.
    pub async fn pick_pack(&self) -> Result<Incoming, String> {
        let handle = self.handle.clone();
        // The picker answers only when the player returns, so this must not
        // hold a thread of the async runtime.
        tauri::async_runtime::spawn_blocking(move || {
            handle.run_mobile_plugin::<Incoming>("pickPack", serde_json::json!({})).map_err(|e| format!("Android said no: {e}"))
        })
        .await
        .map_err(|e| e.to_string())?
    }

    /// A file opened with Breeze since the last call, if any.
    pub fn take_incoming(&self) -> Result<Option<Incoming>, String> {
        let i = self.call::<Incoming>("takeIncoming", serde_json::json!({}))?;
        Ok(if i.none { None } else { Some(i) })
    }

    /// Opens Minecraft.
    pub fn open_game(&self) -> Result<Outcome, String> {
        self.call("openGame", serde_json::json!({}))
    }
}

/// Desktop builds (development only) have no Minecraft to hand anything to.
#[cfg(not(target_os = "android"))]
impl<R: Runtime> Handoff<R> {
    pub fn game_installed(&self) -> Result<bool, String> {
        Ok(false)
    }

    pub fn addon_dir(&self) -> Result<PathBuf, String> {
        let dir = std::env::temp_dir().join("breeze-mobile-addon");
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        Ok(dir)
    }

    pub fn share_addon(&self, _file_name: &str) -> Result<Outcome, String> {
        Ok(Outcome { ok: false, reason: Some("not_installed".into()) })
    }

    pub fn open_game(&self) -> Result<Outcome, String> {
        Ok(Outcome { ok: false, reason: Some("not_installed".into()) })
    }

    pub fn packs_dir(&self) -> Result<PathBuf, String> {
        let dir = std::env::temp_dir().join("breeze-mobile-packs");
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        Ok(dir)
    }

    pub fn share_pack(&self, _file_name: &str) -> Result<Outcome, String> {
        Ok(Outcome { ok: false, reason: Some("not_installed".into()) })
    }

    pub async fn pick_pack(&self) -> Result<Incoming, String> {
        Ok(Incoming { reason: Some("no_picker".into()), ..Default::default() })
    }

    pub fn take_incoming(&self) -> Result<Option<Incoming>, String> {
        Ok(None)
    }
}

pub trait HandoffExt<R: Runtime> {
    fn handoff(&self) -> &Handoff<R>;
}

impl<R: Runtime, T: Manager<R>> HandoffExt<R> for T {
    fn handoff(&self) -> &Handoff<R> {
        self.state::<Handoff<R>>().inner()
    }
}

pub fn init<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("handoff")
        .setup(|app, api| {
            #[cfg(target_os = "android")]
            let handoff = Handoff { handle: api.register_android_plugin("net.breezeclient.handoff", "HandoffPlugin")? };
            #[cfg(not(target_os = "android"))]
            let handoff = {
                let _ = api;
                Handoff::<R> { _runtime: std::marker::PhantomData }
            };
            app.manage(handoff);
            Ok(())
        })
        .build()
}
