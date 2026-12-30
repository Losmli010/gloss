//! X11 协议底座（Linux）的按键注入：测试扩展（XTest）的复制快捷键键序与
//! 键码的跨组解析。
//!
//! 只懂协议：连接展示标记（DISPLAY）指到的显示服务、协商测试扩展版本、读
//! 当前键表（GetKeyboardMapping）与伪造核心按键事件（FakeInput）。复制快
//! 捷键是四步键序：控制键按下、复制文本键按下、复制文本键释放、控制键释
//! 放，与另两个平台的复制键序同形。注入前置一步地点闸门（闭包注入）：底
//! 底不识会话档，闸门由绑定侧提供，连上后在协商、解析与归属动作之前运行，
//! 拒绝原样上抛且不协商扩展、不读键表、不占归属、不伪造事件——Wayland 档
//! 焦点在原生 Wayland 窗口时注入本就到不了目标，先行拒绝免去无谓的板面占
//! 归属与确认等待（实测记录 S3（c））。键码按当前键表跨组解析——全部键码 ×
//! 全部列（换档位与键组一并扫描），不写死任何布局的固定键码；解析不出控
//! 制键或复制文本键的键码返回平台未支持（键表不含该拉丁字母的布局，目标
//! 应用也不认替代键序，实测记录 S2）。解析与键序之间留给注入方一步归属动
//! 作（兜底注入的哨兵占归属）：先闸门、再解析、后占归属、再注入，闸门拒
//! 绝与未支持的布局都不触用户键盘也不占归属。单步伪造失败按已注入的按下
//! 键逆序补放释放，不留卡住的修饰键。零手写外部函数接口、零不安全块。
//!
//! 第一层测试不需要真机：连接可架在内存双工流上，键表与键序由测试装置的
//! 假显示服务预置与记录。

use gloss_core::log::{debug, thread};
use gloss_core::model::GlossError;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{ConnectionExt as XprotoExt, KEY_PRESS_EVENT, KEY_RELEASE_EVENT};
use x11rb::protocol::xtest::ConnectionExt as XtestExt;
use x11rb::rust_connection::RustConnection;

const XTEST_MAJOR: u8 = 2;
const XTEST_MINOR: u16 = 2;

const CONTROL_L_KEYSYM: u32 = 0xffe3;
const C_KEYSYM: u32 = 0x0063;

pub(crate) type CopySequence = [(u8, bool); 4];

pub(crate) fn inject_copy(
    gate: impl FnOnce(&RustConnection) -> Result<(), GlossError>,
    claim: impl FnOnce() -> Result<(), GlossError>,
) -> Result<(), GlossError> {
    let connection = super::connect()?;
    inject_copy_on(&connection, gate, claim)
}

pub(crate) fn inject_copy_on(
    connection: &RustConnection,
    gate: impl FnOnce(&RustConnection) -> Result<(), GlossError>,
    claim: impl FnOnce() -> Result<(), GlossError>,
) -> Result<(), GlossError> {
    gate(connection)?;
    negotiate(connection)?;
    let sequence = copy_sequence(connection)?;
    claim()?;
    run_sequence(connection, &sequence)
}

fn negotiate(connection: &RustConnection) -> Result<(), GlossError> {
    connection
        .xtest_get_version(XTEST_MAJOR, XTEST_MINOR)
        .map_err(x11_error)?
        .reply()
        .map_err(x11_error)?;
    Ok(())
}

fn copy_sequence(connection: &RustConnection) -> Result<CopySequence, GlossError> {
    let (first, count) = keycode_range(connection);
    let reply = connection
        .get_keyboard_mapping(first, count)
        .map_err(x11_error)?
        .reply()
        .map_err(x11_error)?;
    let control = resolve_keycode(
        &reply.keysyms,
        reply.keysyms_per_keycode,
        first,
        CONTROL_L_KEYSYM,
    )
    .ok_or(GlossError::PlatformUnsupported)?;
    let c = resolve_keycode(&reply.keysyms, reply.keysyms_per_keycode, first, C_KEYSYM)
        .ok_or(GlossError::PlatformUnsupported)?;
    Ok([(control, true), (c, true), (c, false), (control, false)])
}

fn keycode_range(connection: &RustConnection) -> (u8, u8) {
    let setup = connection.setup();
    let first = setup.min_keycode;
    let count = setup.max_keycode.saturating_sub(first).saturating_add(1);
    (first, count)
}

fn resolve_keycode(keysyms: &[u32], per_keycode: u8, first_keycode: u8, target: u32) -> Option<u8> {
    if per_keycode == 0 {
        return None;
    }
    keysyms
        .chunks_exact(usize::from(per_keycode))
        .position(|columns| columns.contains(&target))
        .and_then(|index| u8::try_from(index).ok())
        .and_then(|offset| first_keycode.checked_add(offset))
}

fn run_sequence(connection: &RustConnection, sequence: &CopySequence) -> Result<(), GlossError> {
    let root = root_window(connection);
    for (index, &(keycode, down)) in sequence.iter().enumerate() {
        if inject_step(connection, root, keycode, down).is_err() {
            for keycode in keys_to_release(sequence, index) {
                if inject_step(connection, root, keycode, false).is_err() {
                    debug!(
                        thread = thread::EVENT,
                        keycode, "releasing a pressed key failed"
                    );
                }
            }
            return Err(GlossError::SelectionUnavailable);
        }
    }
    Ok(())
}

fn keys_to_release(sequence: &CopySequence, index: usize) -> Vec<u8> {
    sequence
        .iter()
        .take(index)
        .rev()
        .filter(|(_, down)| *down)
        .map(|(keycode, _)| *keycode)
        .collect()
}

fn inject_step(
    connection: &RustConnection,
    root: u32,
    keycode: u8,
    down: bool,
) -> Result<(), GlossError> {
    let type_ = if down {
        KEY_PRESS_EVENT
    } else {
        KEY_RELEASE_EVENT
    };
    let cookie = connection
        .xtest_fake_input(type_, keycode, 0, root, 0, 0, 0)
        .map_err(x11_error)?;
    cookie.check().map_err(x11_error)
}

fn root_window(connection: &RustConnection) -> u32 {
    connection
        .setup()
        .roots
        .first()
        .map(|screen| screen.root)
        .unwrap_or(0)
}

fn x11_error(err: impl std::fmt::Display) -> GlossError {
    GlossError::Config(format!("x11: {err}"))
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use x11rb::rust_connection::DefaultStream;

    use super::super::fake_server;
    use super::*;

    const MAJOR_OPCODE_GET_KEYBOARD_MAPPING: u8 = 101;
    const MAJOR_OPCODE_GET_INPUT_FOCUS: u8 = 43;
    const XTEST_MAJOR_OPCODE: u8 = 146;
    const XTEST_MINOR_GET_VERSION: u8 = 0;
    const XTEST_MINOR_FAKE_INPUT: u8 = 2;
    const ROOT_WINDOW: u32 = 0x003c0;
    const BAD_VALUE_ERROR: u8 = 2;
    const KEYSYMS_PER_KEYCODE: u8 = 4;

    const CONTROL_KEYCODE: u8 = 37;
    const C_KEYCODE: u8 = 54;

    struct ServerState {
        keysyms: Vec<u32>,
        faked: Vec<(u8, bool)>,
        fail_fake_at: usize,
        negotiated: usize,
    }

    struct FakeServer {
        state: Arc<Mutex<ServerState>>,
    }

    impl FakeServer {
        fn spawn(keymap: &[u32], fail_fake_at: usize) -> (DefaultStream, Self) {
            let state = Arc::new(Mutex::new(ServerState {
                keysyms: keymap.to_vec(),
                faked: Vec::new(),
                fail_fake_at,
                negotiated: 0,
            }));
            let dispatch_state = Arc::clone(&state);
            let (stream, _core) = fake_server::FakeServer::spawn(
                &[fake_server::Extension {
                    name: "XTEST",
                    major_opcode: XTEST_MAJOR_OPCODE,
                    first_event: 0,
                }],
                move |writer| {
                    Arc::new(move |seq: u16, request: &[u8]| {
                        dispatch(&writer, &dispatch_state, seq, request)
                    })
                },
            );
            (stream, Self { state })
        }

        fn faked(&self) -> Vec<(u8, bool)> {
            self.state.lock().unwrap().faked.clone()
        }

        fn negotiated(&self) -> usize {
            self.state.lock().unwrap().negotiated
        }
    }

    fn no_claim() -> Result<(), GlossError> {
        Ok(())
    }

    fn allow_gate(_: &RustConnection) -> Result<(), GlossError> {
        Ok(())
    }

    fn dispatch(
        writer: &Arc<Mutex<std::os::unix::net::UnixStream>>,
        state: &Arc<Mutex<ServerState>>,
        seq: u16,
        request: &[u8],
    ) {
        match (request[0], request[1]) {
            (XTEST_MAJOR_OPCODE, XTEST_MINOR_GET_VERSION) => {
                state.lock().unwrap().negotiated += 1;
                let mut bytes = vec![1u8, XTEST_MAJOR];
                bytes.extend(seq.to_ne_bytes());
                bytes.extend(0u32.to_ne_bytes());
                bytes.extend(XTEST_MINOR.to_ne_bytes());
                bytes.extend([0u8; 22]);
                fake_server::deliver(writer, &bytes);
            }
            (XTEST_MAJOR_OPCODE, XTEST_MINOR_FAKE_INPUT) => {
                let keycode = request[5];
                let down = request[4] == KEY_PRESS_EVENT;
                let mut state = state.lock().unwrap();
                let failed = state.faked.len() == state.fail_fake_at;
                state.faked.push((keycode, down));
                drop(state);
                if failed {
                    let mut bytes = vec![0u8, BAD_VALUE_ERROR];
                    bytes.extend(seq.to_ne_bytes());
                    bytes.extend([0u8; 28]);
                    fake_server::deliver(writer, &bytes);
                }
            }
            (MAJOR_OPCODE_GET_KEYBOARD_MAPPING, _) => {
                let keysyms = state.lock().unwrap().keysyms.clone();
                let mut bytes = vec![1u8, KEYSYMS_PER_KEYCODE];
                bytes.extend(seq.to_ne_bytes());
                bytes.extend((keysyms.len() as u32).to_ne_bytes());
                bytes.extend([0u8; 24]);
                bytes.extend(keysyms.iter().flat_map(|keysym| keysym.to_ne_bytes()));
                fake_server::deliver(writer, &bytes);
            }
            (MAJOR_OPCODE_GET_INPUT_FOCUS, _) => {
                let mut bytes = vec![1u8, 0];
                bytes.extend(seq.to_ne_bytes());
                bytes.extend(0u32.to_ne_bytes());
                bytes.extend(ROOT_WINDOW.to_ne_bytes());
                bytes.extend([0u8; 20]);
                fake_server::deliver(writer, &bytes);
            }
            (opcode, minor) => panic!("unexpected request opcode {opcode}/{minor}"),
        }
    }

    fn keymap_with(c_column: usize) -> Vec<u32> {
        let mut keysyms = vec![0u32; 248 * usize::from(KEYSYMS_PER_KEYCODE)];
        let control_at = usize::from(CONTROL_KEYCODE) - 8;
        keysyms[control_at * usize::from(KEYSYMS_PER_KEYCODE)] = CONTROL_L_KEYSYM;
        let c_at = usize::from(C_KEYCODE) - 8;
        keysyms[c_at * usize::from(KEYSYMS_PER_KEYCODE) + c_column] = C_KEYSYM;
        let cyrillic_es: u32 = 0x064d;
        keysyms[c_at * usize::from(KEYSYMS_PER_KEYCODE) + 1] = cyrillic_es;
        keysyms
    }

    #[test]
    fn copy_sequence_presses_the_modifier_first_and_releases_it_last() {
        let sequence = [(37u8, true), (54, true), (54, false), (37, false)];
        assert_eq!(keys_to_release(&sequence, 0), Vec::<u8>::new());
        assert_eq!(
            keys_to_release(&sequence, 1),
            vec![37],
            "C 按下失败：只需补放修饰键"
        );
        assert_eq!(
            keys_to_release(&sequence, 2),
            vec![54, 37],
            "C 释放失败：先补 C 再补修饰键"
        );
        assert_eq!(
            keys_to_release(&sequence, 3),
            vec![54, 37],
            "修饰键释放失败：C 已释放，补放幂等"
        );
    }

    #[test]
    fn injection_runs_the_four_step_sequence_with_the_resolved_keycodes() {
        let (stream, server) = FakeServer::spawn(&keymap_with(0), usize::MAX);
        let connection = fake_server::connect_to(stream);
        inject_copy_on(&connection, allow_gate, no_claim).expect("injection succeeds");
        assert_eq!(
            server.faked(),
            vec![(37, true), (54, true), (54, false), (37, false)],
            "the copy sequence is modifier first, C, C, modifier last"
        );
    }

    #[test]
    fn keysym_resolution_scans_every_column_of_the_keymap() {
        let (stream, server) = FakeServer::spawn(&keymap_with(2), usize::MAX);
        let connection = fake_server::connect_to(stream);
        inject_copy_on(&connection, allow_gate, no_claim).expect("a second group C resolves");
        assert_eq!(
            server.faked()[1],
            (C_KEYCODE, true),
            "the C keysym resolves from the column it lives in"
        );
    }

    #[test]
    fn an_unresolvable_c_keysym_declines_before_any_injection() {
        let mut keymap = keymap_with(0);
        let c_at = (usize::from(C_KEYCODE) - 8) * usize::from(KEYSYMS_PER_KEYCODE);
        for column in 0..usize::from(KEYSYMS_PER_KEYCODE) {
            keymap[c_at + column] = 0;
        }
        let (stream, server) = FakeServer::spawn(&keymap, usize::MAX);
        let connection = fake_server::connect_to(stream);
        let outcome = inject_copy_on(&connection, allow_gate, no_claim)
            .expect_err("no latin C on the keymap");
        assert_eq!(
            outcome,
            GlossError::PlatformUnsupported,
            "a layout without the latin C keysym is unsupported, not unavailable"
        );
        assert!(
            server.faked().is_empty(),
            "an unsupported layout must not touch the user's keyboard"
        );
    }

    #[test]
    fn a_failed_injection_step_releases_the_pressed_keys_in_reverse() {
        let (stream, server) = FakeServer::spawn(&keymap_with(0), 1);
        let connection = fake_server::connect_to(stream);
        let outcome =
            inject_copy_on(&connection, allow_gate, no_claim).expect_err("the second step fails");
        assert_eq!(outcome, GlossError::SelectionUnavailable);
        assert_eq!(
            server.faked(),
            vec![(37, true), (54, true), (37, false)],
            "the pressed modifier is released after the failed C press"
        );
    }

    #[test]
    fn keycodes_resolve_from_the_first_matching_keycode_in_map_order() {
        let first_keycode = 8u8;
        let per_keycode = 2u8;
        let keysyms = vec![1u32, 2, 3, 4, 5, 6, 7, 8];
        assert_eq!(
            resolve_keycode(&keysyms, per_keycode, first_keycode, 3),
            Some(9)
        );
        assert_eq!(
            resolve_keycode(&keysyms, per_keycode, first_keycode, 6),
            Some(10)
        );
        assert_eq!(
            resolve_keycode(&keysyms, per_keycode, first_keycode, 42),
            None,
            "a missing keysym does not resolve"
        );
        assert_eq!(resolve_keycode(&keysyms, 0, first_keycode, 1), None);
    }

    #[test]
    fn the_claim_step_runs_after_resolution_and_before_the_first_injection() {
        let (stream, server) = FakeServer::spawn(&keymap_with(0), usize::MAX);
        let connection = fake_server::connect_to(stream);
        let faked_at_claim = std::cell::Cell::new(0usize);
        inject_copy_on(&connection, allow_gate, || {
            faked_at_claim.set(server.faked().len());
            Ok(())
        })
        .expect("injection succeeds");
        assert_eq!(
            faked_at_claim.get(),
            0,
            "no keyboard event precedes the ownership step"
        );
        assert_eq!(server.faked().len(), 4, "all four steps follow the claim");
    }

    #[test]
    fn a_failed_claim_skips_the_injection() {
        let (stream, server) = FakeServer::spawn(&keymap_with(0), usize::MAX);
        let connection = fake_server::connect_to(stream);
        let outcome = inject_copy_on(&connection, allow_gate, || {
            Err(GlossError::SelectionUnavailable)
        })
        .expect_err("the ownership step fails");
        assert_eq!(outcome, GlossError::SelectionUnavailable);
        assert!(
            server.faked().is_empty(),
            "a failed ownership step must not touch the user's keyboard"
        );
    }

    #[test]
    fn the_gate_runs_before_any_server_traffic_and_the_claim() {
        let (stream, server) = FakeServer::spawn(&keymap_with(0), usize::MAX);
        let connection = fake_server::connect_to(stream);
        let gate_order = std::cell::Cell::new(None::<&'static str>);
        inject_copy_on(
            &connection,
            |_| {
                gate_order.set(Some("gate"));
                Ok(())
            },
            || {
                gate_order.set(Some("claim"));
                Ok(())
            },
        )
        .expect("an allowing gate lets the round through");
        assert_eq!(
            gate_order.get(),
            Some("claim"),
            "the claim runs after the gate, keeping the gate the earliest step"
        );
        assert_eq!(
            server.negotiated(),
            1,
            "the extension negotiation happens after the allowing gate"
        );
    }

    #[test]
    fn a_declining_gate_declines_before_negotiation_claim_and_injection() {
        let (stream, server) = FakeServer::spawn(&keymap_with(0), usize::MAX);
        let connection = fake_server::connect_to(stream);
        let claimed = std::cell::Cell::new(false);
        let outcome = inject_copy_on(
            &connection,
            |_| Err(GlossError::PlatformUnsupported),
            || {
                claimed.set(true);
                Ok(())
            },
        )
        .expect_err("a declining gate refuses the round");
        assert_eq!(
            outcome,
            GlossError::PlatformUnsupported,
            "a gate refusal surfaces verbatim as platform unsupported"
        );
        assert_eq!(
            server.negotiated(),
            0,
            "a declined round pays no extension negotiation"
        );
        assert!(
            !claimed.get(),
            "a declined round claims no clipboard ownership"
        );
        assert!(
            server.faked().is_empty(),
            "a declined round must not touch the user's keyboard"
        );
    }
}
