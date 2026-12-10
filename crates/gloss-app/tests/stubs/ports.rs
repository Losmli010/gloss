//! 端口桩：本包测试用到的配置存储、场景探针与端口替身。

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use gloss_core::config::Config;
use gloss_core::guard::SceneFacts;
use gloss_core::model::{GlossError, Locale};
use gloss_core::ports::{
    ClipboardWriter, ConfigStore, MemoryRelief, MenuController, SceneProbe, SecretStore,
};

use super::lock_or_recover;

#[derive(Default)]
pub struct MemoryConfigStore {
    secrets: Mutex<HashMap<String, String>>,
    config: Mutex<Option<Config>>,
    load_failure: Mutex<Option<GlossError>>,
    save_failure: Mutex<Option<GlossError>>,
    secret_failure: Mutex<Option<GlossError>>,
}

impl MemoryConfigStore {
    pub fn with_load_failure(self, error: GlossError) -> Self {
        *lock_or_recover(&self.load_failure) = Some(error);
        self
    }

    pub fn with_save_failure(self, error: GlossError) -> Self {
        *lock_or_recover(&self.save_failure) = Some(error);
        self
    }

    pub fn with_secret_failure(self, error: GlossError) -> Self {
        *lock_or_recover(&self.secret_failure) = Some(error);
        self
    }
}

impl ConfigStore for MemoryConfigStore {
    fn load(&self) -> Result<Config, GlossError> {
        if let Some(err) = lock_or_recover(&self.load_failure).clone() {
            return Err(err);
        }
        Ok(lock_or_recover(&self.config).clone().unwrap_or_default())
    }

    fn save(&self, config: &Config) -> Result<(), GlossError> {
        if let Some(err) = lock_or_recover(&self.save_failure).clone() {
            return Err(err);
        }
        *lock_or_recover(&self.config) = Some(config.clone());
        Ok(())
    }
}

impl SecretStore for MemoryConfigStore {
    fn secret(&self, key: &str) -> Result<Option<String>, GlossError> {
        if let Some(err) = lock_or_recover(&self.secret_failure).clone() {
            return Err(err);
        }
        Ok(lock_or_recover(&self.secrets).get(key).cloned())
    }

    fn set_secret(&self, key: &str, value: &str) -> Result<(), GlossError> {
        lock_or_recover(&self.secrets).insert(key.to_owned(), value.to_owned());
        Ok(())
    }

    fn delete_secret(&self, key: &str) -> Result<(), GlossError> {
        lock_or_recover(&self.secrets).remove(key);
        Ok(())
    }
}

#[derive(Default)]
pub struct StubSceneProbe {
    facts: Mutex<SceneFacts>,
}

impl StubSceneProbe {
    pub fn with_facts(facts: SceneFacts) -> Self {
        Self {
            facts: Mutex::new(facts),
        }
    }

    pub fn set_facts(&self, facts: SceneFacts) {
        *lock_or_recover(&self.facts) = facts;
    }
}

impl SceneProbe for StubSceneProbe {
    fn facts(&self) -> SceneFacts {
        lock_or_recover(&self.facts).clone()
    }
}

pub struct StubMenuController;

impl MenuController for StubMenuController {
    fn install(
        &self,
        _locale: Locale,
        _on_open_settings: Box<dyn Fn() + Send>,
        _on_quit: Box<dyn Fn() + Send>,
    ) -> bool {
        false
    }
}

pub struct StubClipboardWriter;

impl ClipboardWriter for StubClipboardWriter {
    fn copy_text(&self, _text: &str) -> Result<(), String> {
        Ok(())
    }
}

#[derive(Default)]
pub struct StubMemoryRelief {
    calls: Arc<AtomicUsize>,
}

impl StubMemoryRelief {
    pub fn shared(&self) -> Arc<AtomicUsize> {
        Arc::clone(&self.calls)
    }
}

impl MemoryRelief for StubMemoryRelief {
    fn relieve(&self) {
        self.calls.fetch_add(1, Ordering::Relaxed);
    }
}
