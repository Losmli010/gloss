//! 配置存储的密钥半边（系统（Linux）绑定）：密钥服务（Secret Service）密钥句柄即
//! 系统安全存储。
//!
//! 语义骨架——进程内读取缓存、读写删编排、缺条目读空与错误降级——住平台
//! 中立共享层（common::secret），本模块只留密钥服务的阻塞调用面：条目以
//! 应用服务名与键名作为条目属性，映射到通用模式（条目属性服务名加账户名
//! 加模式标记），写入落在默认钥匙环上并带替换语义（同属性即同条目，覆盖
//! 写无归属残留）。服务缺席、钥匙环锁定与解码失败一律如实上抛为配置错误
//! 形态并带成因——不降级为明文落盘；钥匙环锁定时系统会弹解锁框，这一交
//! 互写进首次打开指引。密钥永不落明文、不进日志或错误消息——密钥红线。
//! 每次调用各自建一条会话总线连接并协商加密会话，连接不跨调用驻留；读取
//! 缓存把连接开销收敛到每进程每键一次，设置页改密钥经同一实例写入缓存
//! 即时生效，无需重启。

use std::collections::HashMap;

use gloss_core::model::GlossError;
use secret_service::EncryptionType;
use secret_service::blocking::SecretService;

use crate::common::secret::{CachedSecretStore, SERVICE, SecretCache, SecretIo};

const GENERIC_SCHEMA: &str = "org.freedesktop.Secret.Generic";
const CONTENT_TYPE: &str = "text/plain";

#[derive(Debug, Clone)]
pub struct SecretServiceSecret {
    store: CachedSecretStore<SecretServiceIo>,
}

impl Default for SecretServiceSecret {
    fn default() -> Self {
        Self::new()
    }
}

impl SecretServiceSecret {
    pub fn new() -> Self {
        Self::assemble(SERVICE)
    }

    #[cfg(test)]
    pub fn with_service(service: impl Into<String>) -> Self {
        Self::assemble(service)
    }

    fn assemble(service: impl Into<String>) -> Self {
        Self {
            store: CachedSecretStore::with_io(service, SecretServiceIo),
        }
    }

    pub(crate) fn get(&self, key: &str) -> Result<Option<String>, GlossError> {
        self.store.get(key)
    }

    pub(crate) fn set(&self, key: &str, value: &str) -> Result<(), GlossError> {
        self.store.set(key, value)
    }

    pub(crate) fn delete(&self, key: &str) -> Result<(), GlossError> {
        self.store.delete(key)
    }
}

#[derive(Debug, Clone)]
struct SecretServiceIo;

impl SecretIo for SecretServiceIo {
    fn read(
        &self,
        cache: &SecretCache,
        service: &str,
        key: &str,
    ) -> Result<Option<String>, GlossError> {
        let value = with_service(|ss| read_item(ss, service, key))?;
        Ok(cache.settle(key, value))
    }

    fn write(
        &self,
        _cache: &SecretCache,
        service: &str,
        key: &str,
        value: &str,
    ) -> Result<(), GlossError> {
        with_service(|ss| write_item(ss, service, key, value))
    }

    fn remove(&self, service: &str, key: &str) -> Result<(), GlossError> {
        with_service(|ss| delete_items(ss, service, key))
    }
}

fn with_service<T>(
    op: impl FnOnce(&SecretService<'_>) -> Result<T, GlossError>,
) -> Result<T, GlossError> {
    let service = SecretService::connect(EncryptionType::Dh)
        .map_err(|err| GlossError::Config(format!("secret service unavailable: {err}")))?;
    op(&service)
}

fn read_item(
    service: &SecretService<'_>,
    service_name: &str,
    key: &str,
) -> Result<Option<String>, GlossError> {
    let found = service
        .search_items(entry_attributes(service_name, key))
        .map_err(|err| GlossError::Config(format!("secret service search failed: {err}")))?;
    if !found.locked.is_empty() {
        return Err(GlossError::Config(
            "secret service entry is locked; unlock the keyring and try again".into(),
        ));
    }
    let Some(item) = found.unlocked.first() else {
        return Ok(None);
    };
    let blob = item
        .get_secret()
        .map_err(|err| GlossError::Config(format!("secret service read failed: {err}")))?;
    decode(blob).map(Some)
}

fn write_item(
    service: &SecretService<'_>,
    service_name: &str,
    key: &str,
    value: &str,
) -> Result<(), GlossError> {
    let collection = service.get_default_collection().map_err(|err| {
        GlossError::Config(format!("secret service has no default collection: {err}"))
    })?;
    collection
        .create_item(
            key,
            entry_attributes(service_name, key),
            value.as_bytes(),
            true,
            CONTENT_TYPE,
        )
        .map_err(|err| GlossError::Config(format!("secret service write failed: {err}")))?;
    Ok(())
}

fn delete_items(
    service: &SecretService<'_>,
    service_name: &str,
    key: &str,
) -> Result<(), GlossError> {
    let found = service
        .search_items(entry_attributes(service_name, key))
        .map_err(|err| GlossError::Config(format!("secret service search failed: {err}")))?;
    if !found.locked.is_empty() {
        return Err(GlossError::Config(
            "secret service entry is locked; unlock the keyring and try again".into(),
        ));
    }
    found
        .unlocked
        .iter()
        .try_for_each(|item| {
            item.delete()
                .map_err(|err| GlossError::Config(format!("secret service delete failed: {err}")))
        })
        .map(|_| ())
}

fn entry_attributes<'a>(service: &'a str, key: &'a str) -> HashMap<&'a str, &'a str> {
    HashMap::from([
        ("service", service),
        ("account", key),
        ("xdg:schema", GENERIC_SCHEMA),
    ])
}

fn decode(blob: Vec<u8>) -> Result<String, GlossError> {
    String::from_utf8(blob)
        .map_err(|err| GlossError::Config(format!("stored secret is not valid utf-8: {err}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_store() -> SecretServiceSecret {
        SecretServiceSecret::with_service("io.github.losmli010.gloss.test")
    }

    #[test]
    fn entry_attributes_carry_service_account_and_schema() {
        let attributes = entry_attributes("io.github.losmli010.gloss.test", "test/attr");

        assert_eq!(
            attributes.get("service"),
            Some(&"io.github.losmli010.gloss.test")
        );
        assert_eq!(attributes.get("account"), Some(&"test/attr"));
        assert_eq!(attributes.get("xdg:schema"), Some(&GENERIC_SCHEMA));
        assert_eq!(attributes.len(), 3);
    }

    #[test]
    fn decode_round_trips_utf8_and_rejects_other_bytes_without_echoing_them() {
        assert_eq!(
            decode("sk-test-value".as_bytes().to_vec()).expect("decode should succeed"),
            "sk-test-value"
        );

        let err = decode(vec![0xff, 0xfe]).expect_err("non-utf-8 must fail");
        assert!(matches!(err, GlossError::Config(_)), "got: {err:?}");
        assert!(
            !err.to_string().contains('\u{fffd}') && !err.to_string().contains("ff fe"),
            "error text must not quote secret bytes: {err}"
        );
    }

    #[test]
    #[ignore = "the round trip touches the real secret service and needs a session bus \
                with the keyring unlocked; run with --ignored"]
    fn secret_round_trip_on_real_service() {
        let store = test_store();
        let key = "test/secret-service-round-trip";

        store.delete(key).expect("preset delete should succeed");
        assert_eq!(store.get(key).expect("read should succeed"), None);

        store.set(key, "sk-test-value").expect("set should succeed");
        assert_eq!(
            store.get(key).expect("read should succeed"),
            Some("sk-test-value".into())
        );

        store
            .set(key, "sk-test-value-2")
            .expect("overwrite should succeed");
        assert_eq!(
            store.get(key).expect("read should succeed"),
            Some("sk-test-value-2".into())
        );

        store.delete(key).expect("delete should succeed");
        assert_eq!(store.get(key).expect("read should succeed"), None);
    }
}
