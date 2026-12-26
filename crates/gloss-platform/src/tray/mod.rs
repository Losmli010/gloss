//! 托盘族：系统（Windows）与系统（Linux）恰好同形的托盘菜单实现，按移植
//! 方案的族目录约定落位，编译目标门只写在包入口（lib），两个平台目录的同
//! 名菜单模块各留一行别名指向本族实现。
//!
//! 托盘宿主在场判定是本族唯一的平台缝（装配前的降级缝）：系统（Windows）
//! 的通知区域恒在，恒判在场；系统（Linux）的键值网络标准（ksni）托盘是
//! 纯总线实现，托盘宿主缺席时托盘库照常注册成功、图标无处置放，故装配前
//! 向会话总线查询托盘宿主（StatusNotifierWatcher）的总线名归属——宿主缺
//! 席、会话总线缺席或查询失败一律按缺席降级，装配返回假、应用照常运行。
//! 判定全程有界：总线查询跑辅助线程，装配线程按预算窗收等，方法调用另设
//! 同长时限兜底，超窗按缺席降级——会话总线可连不回话时不拖住装配线程。

pub(crate) mod menu;

#[cfg(target_os = "windows")]
pub(crate) fn host_present() -> bool {
    true
}

#[cfg(target_os = "linux")]
pub(crate) fn host_present() -> bool {
    let (sender, receiver) = std::sync::mpsc::channel();
    let budget = std::time::Duration::from_millis(PROBE_BUDGET_MS);
    let spawned = std::thread::Builder::new().spawn(move || {
        let builder = zbus::blocking::connection::Builder::session()
            .ok()
            .map(|builder| builder.method_timeout(budget));
        #[allow(clippy::let_underscore_must_use)]
        let _ = sender.send(host_present_on(builder));
    });
    let outcome = spawned.map(|_| receiver.recv_timeout(budget));
    match outcome {
        Ok(Ok(present)) => present,
        _ => false,
    }
}

#[cfg(target_os = "linux")]
const PROBE_BUDGET_MS: u64 = 500;

#[cfg(target_os = "linux")]
fn host_present_on(builder: Option<zbus::blocking::connection::Builder>) -> bool {
    let Some(builder) = builder else {
        return false;
    };
    let Ok(conn) = builder.build() else {
        return false;
    };
    let Ok(proxy) = zbus::blocking::fdo::DBusProxy::new(&conn) else {
        return false;
    };
    let Ok(name) = zbus::names::BusName::try_from(TRAY_HOST_BUS_NAME) else {
        return false;
    };
    proxy.name_has_owner(name).unwrap_or(false)
}

#[cfg(target_os = "linux")]
const TRAY_HOST_BUS_NAME: &str = "org.kde.StatusNotifierWatcher";

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    #[test]
    fn a_failed_session_probe_reads_host_absent() {
        let (stream, peer) = std::os::unix::net::UnixStream::pair()
            .expect("in-memory socket pair for the dead probe");
        drop(peer);
        assert!(
            !host_present_on(Some(
                zbus::blocking::connection::Builder::async_io_unix_stream(stream)
            )),
            "an unreachable session probe must degrade to host absent"
        );
        assert!(
            !host_present_on(None),
            "a missing session bus builder must degrade to host absent"
        );
    }
}
