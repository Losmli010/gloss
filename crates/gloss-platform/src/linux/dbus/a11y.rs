//! 无障碍开关的打开与一次性告知（Linux）：会话总线上的无障碍状态接口
//! （org.a11y.Status）绑定。
//!
//! 只懂协议：读无障碍开关属性（IsEnabled），为假经属性接口置真；置真后
//! 桌面设置的随动键一并保存，下一次启动读到真，告知只发一次。同一接口上
//! 的屏幕阅读器标志（ScreenReaderEnabled）不读不写——会话见它置真会拉起
//! 读屏软件并改持久设置（先行实测结论）。状态确实翻转时经桌面通知弹一条
//! 一次性告知并记日志；开关是系统级状态，本应用不提供关回的入口、退出不
//! 复位，与系统（macOS）的辅助功能授权同位，由用户在系统设置里自行管理。
//! 装配期幂等触发一次：跑辅助线程并按预算设方法时限，会话总线缺席、服务
//! 不可激活或属性读写失败一律按降级放行、留警告痕，不阻断启动——开关缺
//! 席时取词主路读不到、照常落兜底，Wayland 档的触发面随之收窄。通知文
//! 案是平台层自有的中英两份词条，按系统语言取用。
//!
//! 第一层测试不需要真总线：进程内套接字对（UnixStream）两端各架一个点对
//! 点连接，服务端起假服务（状态接口与通知服务各一份），客户端经同一内存
//! 流对接；降级路径用缺构造器与死对端内存流压出。

use std::collections::HashMap;
use std::sync::OnceLock;
use std::time::Duration;

use gloss_core::log::{info, thread, warn};
use gloss_core::model::{GlossError, Locale};
use zbus::blocking::Connection;
use zbus::blocking::Proxy;
use zbus::blocking::connection::Builder;
use zbus::zvariant::Value;

use crate::linux::session::SessionProfile;

const STATUS_BUS_NAME: &str = "org.a11y.Bus";
const STATUS_PATH: &str = "/org/a11y/bus";
const STATUS_INTERFACE: &str = "org.a11y.Status";
const ENABLED_PROPERTY: &str = "IsEnabled";
const NOTICE_BUS_NAME: &str = "org.freedesktop.Notifications";
const NOTICE_PATH: &str = "/org/freedesktop/Notifications";
const NOTICE_INTERFACE: &str = "org.freedesktop.Notifications";
const NOTICE_METHOD: &str = "Notify";
const APP_NAME: &str = "Gloss";
const METHOD_BUDGET_MS: u64 = 500;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Outcome {
    Flipped,
    AlreadyEnabled,
    Degraded,
}

struct NoticeCopy {
    summary: &'static str,
    body: &'static str,
}

const ZH: NoticeCopy = NoticeCopy {
    summary: "Gloss 已打开系统无障碍访问", // i18n:allow 平台层启动期通知词条，文案表装入点之前
    body: "划词翻译现在可以读取正在运行的应用。在打开之前就已运行的应用，重启后才能被读取。", // i18n:allow 平台层启动期通知词条，文案表装入点之前
};

const EN: NoticeCopy = NoticeCopy {
    summary: "Gloss turned on accessibility access",
    body: "Selection reading now reaches running apps. Apps that were already running need a \
           restart before Gloss can read them.",
};

pub(crate) fn enable_at_assembly(profile: &SessionProfile) {
    if matches!(profile, SessionProfile::Unsupported) {
        return;
    }
    static ONCE: OnceLock<()> = OnceLock::new();
    if ONCE.set(()).is_err() {
        return;
    }
    let spawned = std::thread::Builder::new().spawn(|| {
        let builder = Builder::session()
            .ok()
            .map(|builder| builder.method_timeout(Duration::from_millis(METHOD_BUDGET_MS)));
        enable_on(builder, crate::locale::system_locale());
    });
    if let Err(err) = spawned {
        warn!(
            thread = thread::UI,
            error = ?err,
            "accessibility switch helper failed to spawn, leaving the switch untouched"
        );
    }
}

fn enable_on(builder: Option<Builder<'static>>, locale: Locale) -> Outcome {
    let Some(builder) = builder else {
        warn!(
            thread = thread::UI,
            "accessibility switch unreachable without a session bus, leaving it untouched"
        );
        return Outcome::Degraded;
    };
    let Ok(connection) = builder.build() else {
        warn!(
            thread = thread::UI,
            "accessibility switch unreachable, session bus connect failed; leaving it untouched"
        );
        return Outcome::Degraded;
    };
    match status_enabled(&connection) {
        Ok(true) => {
            info!(
                thread = thread::UI,
                "accessibility switch already enabled, no notification due"
            );
            Outcome::AlreadyEnabled
        }
        Ok(false) => flip(&connection, locale),
        Err(err) => {
            warn!(
                thread = thread::UI,
                error = %err,
                "accessibility switch state not readable, leaving it untouched"
            );
            Outcome::Degraded
        }
    }
}

fn status_enabled(connection: &Connection) -> Result<bool, GlossError> {
    let proxy = status_proxy(connection)?;
    proxy
        .get_property::<bool>(ENABLED_PROPERTY)
        .map_err(|err| GlossError::Config(format!("a11y status read: {err}")))
}

fn flip(connection: &Connection, locale: Locale) -> Outcome {
    let proxy = match status_proxy(connection) {
        Ok(proxy) => proxy,
        Err(err) => return degraded_after(err),
    };
    if let Err(err) = proxy.set_property(ENABLED_PROPERTY, true) {
        let err = GlossError::Config(format!("a11y status write: {err}"));
        return degraded_after(err);
    }
    info!(
        thread = thread::UI,
        "accessibility switch turned on, one-time notification due"
    );
    if let Err(err) = notice(connection, notice_copy(locale)) {
        warn!(
            thread = thread::UI,
            error = %err,
            "accessibility switch notification failed to deliver, the flip stays"
        );
    }
    Outcome::Flipped
}

fn notice(connection: &Connection, copy: NoticeCopy) -> Result<(), GlossError> {
    let proxy = Proxy::new(connection, NOTICE_BUS_NAME, NOTICE_PATH, NOTICE_INTERFACE)
        .map_err(|err| GlossError::Config(format!("notification proxy: {err}")))?;
    let actions: Vec<&str> = Vec::new();
    let hints: HashMap<&str, Value> = HashMap::new();
    let args = (
        APP_NAME,
        0_u32,
        "",
        copy.summary,
        copy.body,
        actions,
        hints,
        -1_i32,
    );
    let notice_id: u32 = proxy
        .call(NOTICE_METHOD, &args)
        .map_err(|err| GlossError::Config(format!("notification call: {err}")))?;
    info!(
        thread = thread::UI,
        notice_id, "desktop notification delivered for the accessibility switch"
    );
    Ok(())
}

fn notice_copy(locale: Locale) -> NoticeCopy {
    match locale {
        Locale::Zh => ZH,
        Locale::En => EN,
    }
}

fn status_proxy(connection: &Connection) -> Result<Proxy<'static>, GlossError> {
    Proxy::new(connection, STATUS_BUS_NAME, STATUS_PATH, STATUS_INTERFACE)
        .map_err(|err| GlossError::Config(format!("a11y status proxy: {err}")))
}

fn degraded_after(err: GlossError) -> Outcome {
    warn!(
        thread = thread::UI,
        error = %err,
        "accessibility switch could not be turned on, leaving it untouched"
    );
    Outcome::Degraded
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::os::unix::net::UnixStream;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex, PoisonError};
    use std::time::Duration;

    use gloss_core::log::capture;
    use gloss_core::model::Locale;
    use zbus::Guid;
    use zbus::blocking::Connection;
    use zbus::blocking::connection::Builder;
    use zbus::zvariant::Value;

    use super::{NOTICE_PATH, Outcome, STATUS_PATH, enable_on, notice_copy};

    type CapturedNotices = Arc<Mutex<Vec<(String, String)>>>;
    type OutcomeSlot = Arc<Mutex<Option<Outcome>>>;

    struct StatusService {
        enabled: Arc<AtomicBool>,
        screen_reader_sets: Arc<AtomicUsize>,
    }

    #[zbus::interface(name = "org.a11y.Status")]
    impl StatusService {
        #[zbus(property)]
        fn is_enabled(&self) -> bool {
            self.enabled.load(Ordering::SeqCst)
        }

        #[zbus(property)]
        fn set_is_enabled(&mut self, value: bool) {
            self.enabled.store(value, Ordering::SeqCst);
        }

        #[zbus(property)]
        fn screen_reader_enabled(&self) -> bool {
            false
        }

        #[zbus(property)]
        fn set_screen_reader_enabled(&mut self, _value: bool) {
            self.screen_reader_sets.fetch_add(1, Ordering::SeqCst);
        }
    }

    struct NotificationService {
        fail: bool,
        captured: CapturedNotices,
    }

    #[zbus::interface(name = "org.freedesktop.Notifications")]
    impl NotificationService {
        #[allow(clippy::too_many_arguments)]
        fn notify(
            &self,
            _app_name: &str,
            _replaces_id: u32,
            _app_icon: &str,
            summary: &str,
            body: &str,
            _actions: Vec<&str>,
            _hints: HashMap<&str, Value<'_>>,
            _expire_timeout: i32,
        ) -> zbus::fdo::Result<u32> {
            if self.fail {
                return Err(zbus::fdo::Error::Failed(
                    "fake notice daemon is down".into(),
                ));
            }
            self.lock_captured()
                .push((summary.to_owned(), body.to_owned()));
            Ok(7)
        }
    }

    impl NotificationService {
        fn lock_captured(&self) -> std::sync::MutexGuard<'_, Vec<(String, String)>> {
            self.captured.lock().unwrap_or_else(PoisonError::into_inner)
        }
    }

    struct FakeBus {
        _server: std::sync::mpsc::Receiver<Connection>,
        enabled: Arc<AtomicBool>,
        screen_reader_sets: Arc<AtomicUsize>,
        notices: CapturedNotices,
        client: Option<Builder<'static>>,
    }

    fn serve_fake_bus(initial_enabled: bool, notice_fails: bool) -> FakeBus {
        let (server_stream, client_stream) =
            UnixStream::pair().expect("in-memory socket pair for the fake bus");
        let enabled = Arc::new(AtomicBool::new(initial_enabled));
        let screen_reader_sets = Arc::new(AtomicUsize::new(0));
        let notices: CapturedNotices = Arc::new(Mutex::new(Vec::new()));
        let (sender, receiver) = std::sync::mpsc::channel();
        let _thread = std::thread::Builder::new()
            .spawn({
                let enabled = Arc::clone(&enabled);
                let screen_reader_sets = Arc::clone(&screen_reader_sets);
                let notices = Arc::clone(&notices);
                move || {
                    let server = Builder::async_io_unix_stream(server_stream)
                        .server(Guid::generate())
                        .expect("fake server builder")
                        .p2p()
                        .serve_at(
                            STATUS_PATH,
                            StatusService {
                                enabled,
                                screen_reader_sets,
                            },
                        )
                        .expect("serve the fake status interface")
                        .serve_at(
                            NOTICE_PATH,
                            NotificationService {
                                fail: notice_fails,
                                captured: notices,
                            },
                        )
                        .expect("serve the fake notification interface")
                        .build()
                        .expect("fake bus server connection");
                    #[allow(clippy::let_underscore_must_use)]
                    let _ = sender.send(server);
                }
            })
            .expect("fake bus server thread");
        let client = Builder::async_io_unix_stream(client_stream)
            .p2p()
            .method_timeout(Duration::from_secs(10));
        FakeBus {
            _server: receiver,
            enabled,
            screen_reader_sets,
            notices,
            client: Some(client),
        }
    }

    fn take_client(bus: &mut FakeBus) -> Option<Builder<'static>> {
        bus.client.take()
    }

    fn captured_notices(bus: &FakeBus) -> Vec<(String, String)> {
        bus.notices
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn captured_enable(builder: Option<Builder<'static>>, locale: Locale) -> (Outcome, String) {
        let slot: OutcomeSlot = Arc::new(Mutex::new(None));
        let text = capture({
            let slot = Arc::clone(&slot);
            move || {
                *slot.lock().unwrap_or_else(PoisonError::into_inner) =
                    Some(enable_on(builder, locale));
            }
        });
        let outcome = slot.lock().unwrap_or_else(PoisonError::into_inner).take();
        (outcome.expect("the enable outcome must be recorded"), text)
    }

    #[test]
    fn notice_copy_speaks_the_system_language_per_locale() {
        for (locale, expect_cjk) in [(Locale::Zh, true), (Locale::En, false)] {
            let copy = notice_copy(locale);
            for row in [copy.summary, copy.body] {
                let has_cjk = row.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c));
                assert_eq!(has_cjk, expect_cjk, "notice copy language mismatch: {row}");
                assert!(!row.trim().is_empty(), "notice copy must not be blank");
            }
        }
    }

    #[test]
    fn a_missing_session_bus_degrades_and_leaves_a_trace() {
        let (outcome, text) = captured_enable(None, Locale::En);
        assert_eq!(outcome, Outcome::Degraded);
        assert!(
            text.contains("accessibility switch") && text.contains("untouched"),
            "the degradation must leave a warning trace: {text}"
        );
    }

    #[test]
    fn a_dead_session_bus_degrades_and_leaves_a_trace() {
        let (stream, peer) = UnixStream::pair().expect("in-memory socket pair");
        drop(peer);
        let (outcome, text) =
            captured_enable(Some(Builder::async_io_unix_stream(stream)), Locale::En);
        assert_eq!(outcome, Outcome::Degraded);
        assert!(
            text.contains("leaving it untouched"),
            "the degradation must leave a warning trace: {text}"
        );
    }

    #[test]
    fn a_disabled_switch_flips_and_notifies_in_the_system_language() {
        for locale in [Locale::En, Locale::Zh] {
            let mut bus = serve_fake_bus(false, false);
            let outcome = enable_on(take_client(&mut bus), locale);
            assert_eq!(outcome, Outcome::Flipped, "locale {locale:?} must flip");
            assert!(
                bus.enabled.load(Ordering::SeqCst),
                "the switch must be enabled after the flip"
            );
            let copy = notice_copy(locale);
            assert_eq!(
                captured_notices(&bus),
                vec![(copy.summary.to_owned(), copy.body.to_owned())],
                "exactly one notice must be delivered with the locale copy"
            );
        }
    }

    #[test]
    fn an_already_enabled_switch_stays_quiet_and_sends_no_notice() {
        let mut bus = serve_fake_bus(true, false);
        let enabled = Arc::clone(&bus.enabled);
        let (outcome, text) = captured_enable(take_client(&mut bus), Locale::En);
        assert_eq!(outcome, Outcome::AlreadyEnabled);
        assert!(enabled.load(Ordering::SeqCst));
        assert!(
            text.contains("already enabled"),
            "the quiet path must stay observable: {text}"
        );
        assert!(
            captured_notices(&bus).is_empty(),
            "no notification may be sent when the switch is already on"
        );
    }

    #[test]
    fn a_failed_notice_delivery_does_not_undo_the_flip() {
        let mut bus = serve_fake_bus(false, true);
        let enabled = Arc::clone(&bus.enabled);
        let (outcome, text) = captured_enable(take_client(&mut bus), Locale::En);
        assert_eq!(outcome, Outcome::Flipped);
        assert!(
            enabled.load(Ordering::SeqCst),
            "a failed notification must not roll the flip back"
        );
        assert!(
            text.contains("failed to deliver"),
            "the failed delivery must leave a warning trace: {text}"
        );
    }

    #[test]
    fn the_screen_reader_flag_is_never_touched_during_the_flip() {
        let mut bus = serve_fake_bus(false, false);
        let screen_reader_sets = Arc::clone(&bus.screen_reader_sets);
        let outcome = enable_on(take_client(&mut bus), Locale::En);
        assert_eq!(outcome, Outcome::Flipped);
        assert_eq!(
            screen_reader_sets.load(Ordering::SeqCst),
            0,
            "the screen reader flag must stay untouched"
        );
    }
}
