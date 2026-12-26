//! X11 协议底座（Linux）：连接与扩展窗口管理提示（EWMH）的活动窗口查询。
//!
//! 只懂协议：连接展示标记（DISPLAY）指到的显示服务、读根窗口的活动窗口
//! 属性（_NET_ACTIVE_WINDOW）与目标窗口的进程号属性（_NET_WM_PID）、
//! 原子名集中在这里；其余模块只做绑定。连接走纯本语言（Rust）实现，零
//! 手写外部函数接口、零不安全块。取值都是定长单值属性读，不做批量传输；
//! 剪贴板选区传输（选区原子名、等待超时与尺寸上限）住选区传输模块
//! （selection），注入与事件订阅随后续批次落在本目录，协议常数不散落。
//!
//! 长度为四字节的取值按本机字节序解析成无符号三十二位整数；属性缺席、
//! 取值形态不符（空、非整四字节）都返回缺席，调用方按“无事实”处理——
//! 探针读不到不该升级成拦截。

use gloss_core::model::GlossError;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{AtomEnum, ConnectionExt};
use x11rb::rust_connection::RustConnection;

pub(crate) mod selection;

const ACTIVE_WINDOW_ATOM: &str = "_NET_ACTIVE_WINDOW";
const WM_PID_ATOM: &str = "_NET_WM_PID";

pub(crate) fn connect() -> Result<RustConnection, GlossError> {
    let (connection, _screen) =
        RustConnection::connect(None).map_err(|err| GlossError::Config(format!("x11: {err}")))?;
    Ok(connection)
}

pub(crate) fn active_window_process_id(
    connection: &RustConnection,
) -> Result<Option<u32>, GlossError> {
    let root = connection
        .setup()
        .roots
        .first()
        .map(|screen| screen.root)
        .ok_or_else(|| GlossError::Config("x11: server reports no screen".into()))?;
    let window = get_u32(
        connection,
        root,
        intern(connection, ACTIVE_WINDOW_ATOM)?,
        AtomEnum::WINDOW,
    )?
    .filter(|window| *window != 0);
    let Some(window) = window else {
        return Ok(None);
    };
    get_u32(
        connection,
        window,
        intern(connection, WM_PID_ATOM)?,
        AtomEnum::CARDINAL,
    )
}

fn intern(connection: &RustConnection, name: &str) -> Result<u32, GlossError> {
    let cookie = connection
        .intern_atom(false, name.as_bytes())
        .map_err(x11_error)?;
    let reply = cookie.reply().map_err(x11_error)?;
    Ok(reply.atom)
}

fn get_u32(
    connection: &RustConnection,
    window: u32,
    property: u32,
    type_: AtomEnum,
) -> Result<Option<u32>, GlossError> {
    let cookie = connection
        .get_property(false, window, property, type_, 0, 1)
        .map_err(x11_error)?;
    let reply = cookie.reply().map_err(x11_error)?;
    Ok(first_u32(&reply.value))
}

fn x11_error(err: impl std::fmt::Display) -> GlossError {
    GlossError::Config(format!("x11: {err}"))
}

fn first_u32(bytes: &[u8]) -> Option<u32> {
    bytes
        .chunks_exact(4)
        .next()
        .and_then(|chunk| chunk.try_into().ok())
        .map(u32::from_ne_bytes)
}

#[cfg(test)]
mod tests {
    use super::first_u32;

    #[test]
    fn first_u32_reads_the_leading_four_bytes_in_native_order() {
        let value = 0x01_02_03_04_u32;
        let bytes = value.to_ne_bytes();

        assert_eq!(first_u32(&bytes), Some(value));
        assert_eq!(first_u32(&[bytes.as_slice(), &bytes].concat()), Some(value));
    }

    #[test]
    fn absent_or_misshapen_values_read_as_absent() {
        assert_eq!(first_u32(&[]), None);
        assert_eq!(first_u32(&[1, 2, 3]), None);
    }
}
