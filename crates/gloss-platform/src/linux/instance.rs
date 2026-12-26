//! 单实例认领：实例守卫端口的系统（Linux）实现。
//!
//! 主副判定落在会话总线：认领时以不排队方式申请应用的总线名——与密钥
//! 存储共用的同一服务名（io.github.losmli010.gloss），申请到即主实例，
//! 会话连接随守卫对象存活——总线名在即主实例在；名已有属主即副实例，
//! 守卫只留
//! 一条调用面向现属主请求现身。守卫在认领时就把激活对象挂上会话连接
//! （激活回调留空位，登记时填入，缩小副实例在回调登记前请求现身而扑空
//! 的竞态窗），对象由连接的内部执行线程服务，激活回调只做一次投递。
//! 会话总线缺席或会话建立、占名调用失败一律视为主实例（单实例是便利设
//! 施，不阻断启动；总线不在场时无协调对象），降级留警告痕；总线交互的
//! 有界性分两半边：认领半边跑辅助线程并按预算窗收等（照托盘宿主判定的
//! 既有形态），会话总线可连不回话时不拖住进程入口，超窗同样按主实例降
//! 级——迟到的连接随线程结束释放，不残留总线名；现身请求半边走在副实
//! 例的退出路径上，连接按同一预算值设方法时限兜底，主实例收话不答或被
//! 暂停时不无限期挂住退出。总线名对同会话本地进程不鉴权（同用户进程之
//! 间不做防护，与另两个平台同威胁模型）：任何进程抢先占名都会让本进程
//! 误判为副实例退出，不加固。

use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use gloss_core::log::{info, thread, warn};
use gloss_core::model::GlossError;
use gloss_core::ports::{InstanceGuard, InstanceRole};
use zbus::blocking::Connection;
use zbus::blocking::connection::Builder;
use zbus::fdo::{RequestNameFlags, RequestNameReply};

use crate::common::secret::SERVICE;

const OBJECT_PATH: &str = "/io/github/losmli010/gloss";
const INTERFACE_NAME: &str = "io.github.losmli010.gloss";
const CLAIM_BUDGET_MS: u64 = 500;

type ActivationHandler = Box<dyn Fn() + Send>;
type ActivationSlot = Arc<Mutex<Option<ActivationHandler>>>;

pub struct SystemInstanceGuard {
    slot: ActivationSlot,
    bus_name: &'static str,
    state: Mutex<ClaimState>,
}

#[derive(Default)]
struct ClaimState {
    role: Option<InstanceRole>,
    connection: Option<Connection>,
}

struct ActivationService(ActivationSlot);

#[zbus::interface(name = "io.github.losmli010.gloss")]
impl ActivationService {
    fn activate(&self) {
        let handler = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(handler) = handler.as_ref() {
            handler();
        }
    }
}

pub fn system_instance_guard() -> SystemInstanceGuard {
    SystemInstanceGuard::new()
}

impl SystemInstanceGuard {
    pub fn new() -> Self {
        Self {
            slot: Arc::new(Mutex::new(None)),
            bus_name: SERVICE,
            state: Mutex::new(ClaimState::default()),
        }
    }

    #[cfg(test)]
    fn with_bus_name(bus_name: &'static str) -> Self {
        Self {
            slot: Arc::new(Mutex::new(None)),
            bus_name,
            state: Mutex::new(ClaimState::default()),
        }
    }

    fn lock_state(&self) -> std::sync::MutexGuard<'_, ClaimState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Default for SystemInstanceGuard {
    fn default() -> Self {
        Self::new()
    }
}

impl InstanceGuard for SystemInstanceGuard {
    fn claim(&self) -> Result<InstanceRole, GlossError> {
        let mut state = self.lock_state();
        if let Some(role) = state.role {
            return Ok(role);
        }
        let (role, connection) = claim_with_budget(&self.slot, self.bus_name);
        state.role = Some(role);
        state.connection = connection;
        match role {
            InstanceRole::Primary => info!(
                thread = thread::UI,
                "single-instance role resolved to the primary instance"
            ),
            InstanceRole::Secondary => info!(
                thread = thread::UI,
                "single-instance role resolved to the secondary instance"
            ),
        }
        Ok(role)
    }

    fn on_activate(&self, handler: ActivationHandler) {
        *self.slot.lock().unwrap_or_else(PoisonError::into_inner) = Some(handler);
    }

    fn activate_primary(&self) -> Result<(), GlossError> {
        let state = self.lock_state();
        if state.role != Some(InstanceRole::Secondary) {
            return Ok(());
        }
        let Some(connection) = state.connection.as_ref() else {
            return Ok(());
        };
        let proxy =
            zbus::blocking::Proxy::new(connection, self.bus_name, OBJECT_PATH, INTERFACE_NAME)
                .map_err(|err| {
                    GlossError::Config(format!("instance activation proxy failed: {err}"))
                })?;
        proxy
            .call::<_, _, ()>("Activate", &())
            .map_err(|err| GlossError::Config(format!("instance activation failed: {err}")))
    }
}

fn session_builder(slot: &ActivationSlot) -> Option<Builder<'_>> {
    Builder::session().ok().and_then(|builder| {
        builder
            .method_timeout(Duration::from_millis(CLAIM_BUDGET_MS))
            .serve_at(OBJECT_PATH, ActivationService(Arc::clone(slot)))
            .ok()
    })
}

fn claim_with_budget(
    slot: &ActivationSlot,
    bus_name: &'static str,
) -> (InstanceRole, Option<Connection>) {
    let (sender, receiver) = std::sync::mpsc::channel();
    let budget = Duration::from_millis(CLAIM_BUDGET_MS);
    let slot_for_thread = Arc::clone(slot);
    let spawned = std::thread::Builder::new().spawn(move || {
        let builder = session_builder(&slot_for_thread);
        #[allow(clippy::let_underscore_must_use)]
        let _ = sender.send(claim_on(builder, bus_name));
    });
    let outcome = spawned.map(|_| receiver.recv_timeout(budget));
    match outcome {
        Ok(Ok(outcome)) => outcome,
        Ok(Err(std::sync::mpsc::RecvTimeoutError::Timeout)) => {
            warn!(
                thread = thread::UI,
                "single-instance claim exceeded its budget window, running as the primary instance"
            );
            (InstanceRole::Primary, None)
        }
        Ok(Err(err)) => {
            warn!(
                thread = thread::UI,
                error = ?err,
                "single-instance claim helper exited without a result, running as the primary instance"
            );
            (InstanceRole::Primary, None)
        }
        Err(err) => {
            warn!(
                thread = thread::UI,
                error = ?err,
                "single-instance claim helper failed to spawn, running as the primary instance"
            );
            (InstanceRole::Primary, None)
        }
    }
}

fn claim_on(
    builder: Option<Builder<'_>>,
    bus_name: &'static str,
) -> (InstanceRole, Option<Connection>) {
    let Some(builder) = builder else {
        warn!(
            thread = thread::UI,
            "session bus unavailable, running as the primary instance without coordination"
        );
        return (InstanceRole::Primary, None);
    };
    let Ok(connection) = builder.build() else {
        warn!(
            thread = thread::UI,
            "session bus unreachable, running as the primary instance without coordination"
        );
        return (InstanceRole::Primary, None);
    };
    let flags = RequestNameFlags::DoNotQueue.into();
    match connection.request_name_with_flags(bus_name, flags) {
        Err(zbus::Error::NameTaken) => (InstanceRole::Secondary, Some(connection)),
        Ok(reply) => (role_from_reply(reply), Some(connection)),
        Err(err) => {
            warn!(
                thread = thread::UI,
                error = ?err,
                "single-instance name request failed, running as the primary instance"
            );
            (InstanceRole::Primary, None)
        }
    }
}

fn role_from_reply(reply: RequestNameReply) -> InstanceRole {
    match reply {
        RequestNameReply::PrimaryOwner | RequestNameReply::AlreadyOwner => InstanceRole::Primary,
        RequestNameReply::Exists | RequestNameReply::InQueue => InstanceRole::Secondary,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dead_or_missing_session_bus_degrades_to_primary() {
        let (stream, peer) = std::os::unix::net::UnixStream::pair()
            .expect("in-memory socket pair for the dead session bus");
        drop(peer);
        for builder in [
            Some(zbus::blocking::connection::Builder::async_io_unix_stream(
                stream,
            )),
            None,
        ] {
            let (role, connection) = claim_on(builder, SERVICE);
            assert_eq!(
                role,
                InstanceRole::Primary,
                "an unusable session bus must degrade to the primary role"
            );
            assert!(
                connection.is_none(),
                "a degraded claim must not hold a session connection"
            );
        }
    }

    #[test]
    fn non_queued_replies_decide_the_role() {
        assert_eq!(
            role_from_reply(RequestNameReply::PrimaryOwner),
            InstanceRole::Primary
        );
        assert_eq!(
            role_from_reply(RequestNameReply::AlreadyOwner),
            InstanceRole::Primary
        );
        assert_eq!(
            role_from_reply(RequestNameReply::Exists),
            InstanceRole::Secondary
        );
        assert_eq!(
            role_from_reply(RequestNameReply::InQueue),
            InstanceRole::Secondary
        );
    }

    #[test]
    fn a_registered_handler_runs_on_activation() {
        let (sender, receiver) = std::sync::mpsc::channel();
        let slot: ActivationSlot = Arc::new(Mutex::new(None));
        *slot.lock().unwrap() = Some(Box::new(move || {
            #[allow(clippy::let_underscore_must_use)]
            let _ = sender.send(());
        }));
        ActivationService(slot).activate();
        receiver
            .recv_timeout(Duration::from_secs(2))
            .expect("the activation dispatch must run the registered handler");
    }

    #[test]
    #[ignore = "the round trip touches the real session bus and needs one present; \
                run with --ignored on a session-bus machine"]
    fn instance_roles_round_trip_on_real_session_bus() {
        let guard = SystemInstanceGuard::with_bus_name("io.github.losmli010.gloss.test");
        assert_eq!(
            guard
                .claim()
                .expect("the first claim must reach the session bus"),
            InstanceRole::Primary
        );
        let (sender, receiver) = std::sync::mpsc::channel();
        guard.on_activate(Box::new(move || {
            #[allow(clippy::let_underscore_must_use)]
            let _ = sender.send(());
        }));
        let second = SystemInstanceGuard::with_bus_name("io.github.losmli010.gloss.test");
        assert_eq!(
            second
                .claim()
                .expect("the second claim must reach the session bus"),
            InstanceRole::Secondary
        );
        second
            .activate_primary()
            .expect("the activation request must reach the primary instance");
        receiver
            .recv_timeout(Duration::from_secs(5))
            .expect("the primary instance must run the registered handler on activation");
    }
}
