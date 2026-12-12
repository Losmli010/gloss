//! 评测真机装配：真机凭据环境变量的读取、引擎与配置的端点组装、密钥
//! 的脱敏调试形态。凭据环境变量只在本模块读取（库层零环境副作用）；
//! 引擎与配置句柄的装配收口一份，迭代实跑与评委复核共用；密钥只经密
//! 钥存储端口注入引擎，调试形态只区分在与不在，值不落任何输出。

use std::sync::Arc;

use gloss_core::config::Config;
use gloss_core::config_handle::ConfigHandle;
use gloss_core::model::GlossError;
use gloss_core::ports::{AiEngine, ConfigStore, SecretStore};
use gloss_llm::LlmClient;

pub(crate) struct LiveEnv {
    base_url: String,
    model: String,
    api_key: String,
}

impl std::fmt::Debug for LiveEnv {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LiveEnv")
            .field("base_url", &self.base_url)
            .field("model", &self.model)
            .field(
                "api_key",
                &if self.api_key.is_empty() {
                    "<none>"
                } else {
                    "<set>"
                },
            )
            .finish()
    }
}

impl LiveEnv {
    pub(crate) fn from_env() -> Result<Self, String> {
        let read = |name: &str| {
            std::env::var(name)
                .ok()
                .filter(|value| !value.trim().is_empty())
                .ok_or_else(|| {
                    format!(
                        "missing {name}; set GLOSS_LIVE_API_KEY=sk-... \
                         GLOSS_LIVE_BASE_URL=https://api.deepseek.com/v1 \
                         GLOSS_LIVE_MODEL=deepseek-flash before running live commands"
                    )
                })
        };
        Ok(Self {
            base_url: read("GLOSS_LIVE_BASE_URL")?,
            model: read("GLOSS_LIVE_MODEL")?,
            api_key: read("GLOSS_LIVE_API_KEY")?,
        })
    }
}

pub(crate) fn live_runtime(env: LiveEnv) -> Result<(Arc<ConfigHandle>, Arc<dyn AiEngine>), String> {
    let (config, store) = live_config(env);
    let engine: Arc<dyn AiEngine> = Arc::new(
        LlmClient::new(Arc::clone(&config), store).map_err(|err| format!("http client: {err}"))?,
    );
    Ok((config, engine))
}

fn live_config(env: LiveEnv) -> (Arc<ConfigHandle>, Arc<dyn SecretStore>) {
    let store = Arc::new(EnvSecretStore::new(env.api_key));
    let config = Config {
        base_url: env.base_url,
        model: env.model,
        ..Config::default()
    };
    let handle = Arc::new(ConfigHandle::with_config(
        Arc::clone(&store) as Arc<dyn ConfigStore>,
        config,
    ));
    (handle, Arc::clone(&store) as Arc<dyn SecretStore>)
}

struct EnvSecretStore {
    key: String,
}

impl EnvSecretStore {
    fn new(key: String) -> Self {
        Self { key }
    }
}

impl ConfigStore for EnvSecretStore {
    fn load(&self) -> Result<Config, GlossError> {
        Ok(Config::default())
    }

    fn save(&self, _config: &Config) -> Result<(), GlossError> {
        Ok(())
    }
}

impl SecretStore for EnvSecretStore {
    fn secret(&self, _key: &str) -> Result<Option<String>, GlossError> {
        Ok(Some(self.key.clone()))
    }

    fn set_secret(&self, _key: &str, _value: &str) -> Result<(), GlossError> {
        Ok(())
    }

    fn delete_secret(&self, _key: &str) -> Result<(), GlossError> {
        Ok(())
    }
}
