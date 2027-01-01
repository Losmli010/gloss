//! X11 协议底座（Linux）的输入订阅：输入扩展（XInput2）原始按钮事件在根
//! 窗口的登记，与原始事件到共享手势事件的翻译。创建相协商扩展版本、在根
//! 窗口上登记全部主设备的原始按钮按下与释放并以同步校验收尾；宿主相阻塞
//! 等待事件，翻译后交汇点。绑定侧（events/mouse.rs）只取创建与运行两个闭
//! 包，交给共享监听脚手架（common/gesture）装配，手势判定状态机零改动复
//! 用，共享层零改动。
//!
//! 订阅面最小：登记只含原始按钮按下与释放，翻译只认左键（按钮明细 1），
//! 其余按钮与事件不进手势通道。原始事件不带屏幕坐标，坐标由收到事件后的
//! 指针查询补齐（实测记录 S3(e)：X11 档下查询结果与真实指针逐像素一致）；
//! 时间戳取服务器毫秒时间换算成时长，判定只比较时长。坐标补查失败丢弃当
//! 前事件并留痕迹，连接断裂结束宿主相——运行中失效由共享脚手架异步置位
//! 降级标志。零手写外部函数接口、零不安全块。
//!
//! 第一层测试不需要真机：连接架在内存双工流上，测试装置接协议底座
//! （fake_server）的假显示服务，创建闭包在测试里接流入连接。

use std::fmt;
use std::time::Duration;

use gloss_core::log::{debug, thread};
use gloss_core::model::GlossError;
use x11rb::connection::Connection;
use x11rb::protocol::Event;
use x11rb::protocol::xinput::{ConnectionExt as XinputExt, EventMask, XIEventMask};
use x11rb::protocol::xproto::{ConnectionExt as XprotoExt, Window};
use x11rb::rust_connection::RustConnection;

use crate::common::gesture::{ButtonEvent, LeftButton, Sink};

const XI_MAJOR_VERSION: u16 = 2;

const XI_MINOR_VERSION: u16 = 2;

const XI_ALL_MASTER_DEVICES: u16 = 1;

const LEFT_BUTTON_DETAIL: u32 = 1;

#[derive(Debug)]
pub(crate) enum ListenError {
    Connect(GlossError),
    Protocol(String),
}

impl From<GlossError> for ListenError {
    fn from(err: GlossError) -> Self {
        Self::Connect(err)
    }
}

impl fmt::Display for ListenError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Connect(err) => write!(f, "{err}"),
            Self::Protocol(detail) => write!(f, "{detail}"),
        }
    }
}

pub(crate) struct TapHandle {
    connection: RustConnection,
    root: Window,
    sink: Sink,
}

pub(crate) fn create(sink: Sink) -> Result<TapHandle, ListenError> {
    assemble(super::connect()?, sink)
}

pub(crate) fn assemble(connection: RustConnection, sink: Sink) -> Result<TapHandle, ListenError> {
    let root = root_window(&connection)?;
    connection
        .xinput_xi_query_version(XI_MAJOR_VERSION, XI_MINOR_VERSION)
        .map_err(listen_error)?
        .reply()
        .map_err(listen_error)?;
    let mask = EventMask {
        deviceid: XI_ALL_MASTER_DEVICES,
        mask: vec![XIEventMask::RAW_BUTTON_PRESS | XIEventMask::RAW_BUTTON_RELEASE],
    };
    connection
        .xinput_xi_select_events(root, &[mask])
        .map_err(listen_error)?
        .check()
        .map_err(listen_error)?;
    connection.flush().map_err(listen_error)?;
    Ok(TapHandle {
        connection,
        root,
        sink,
    })
}

pub(crate) fn run(handle: TapHandle) {
    let TapHandle {
        connection,
        root,
        sink,
    } = handle;
    while let Ok(event) = connection.wait_for_event() {
        let Some((action, time)) = raw_button(&event) else {
            continue;
        };
        let Some(pos) = pointer_position(&connection, root) else {
            debug!(
                thread = thread::MOUSE_TAP,
                "pointer position unavailable, button event dropped"
            );
            continue;
        };
        sink(ButtonEvent { action, pos, time });
    }
}

fn raw_button(event: &Event) -> Option<(LeftButton, Duration)> {
    let (detail, action, time) = match event {
        Event::XinputRawButtonPress(event) => (event.detail, LeftButton::Pressed, event.time),
        Event::XinputRawButtonRelease(event) => (event.detail, LeftButton::Released, event.time),
        _ => return None,
    };
    (detail == LEFT_BUTTON_DETAIL).then_some((action, Duration::from_millis(u64::from(time))))
}

fn pointer_position(connection: &RustConnection, root: Window) -> Option<(f64, f64)> {
    let reply = connection.query_pointer(root).ok()?.reply().ok()?;
    Some((f64::from(reply.root_x), f64::from(reply.root_y)))
}

fn root_window(connection: &RustConnection) -> Result<Window, ListenError> {
    connection
        .setup()
        .roots
        .first()
        .map(|screen| screen.root)
        .ok_or_else(|| ListenError::Protocol("x11: server reports no screen".into()))
}

fn listen_error(err: impl std::fmt::Display) -> ListenError {
    ListenError::Protocol(format!("x11: {err}"))
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use gloss_core::model::ScreenPoint;
    use gloss_core::ports::SelectionGestureSource;
    use x11rb::protocol::xinput::{
        RAW_BUTTON_PRESS_EVENT, RAW_BUTTON_RELEASE_EVENT, RawButtonPressEvent,
        RawButtonReleaseEvent,
    };
    use x11rb::protocol::xproto::GE_GENERIC_EVENT;
    use x11rb::rust_connection::DefaultStream;

    use super::super::fake_server;
    use super::*;
    use crate::common::gesture::{MouseSource, SLOT_LOCK, set_last_drag_release_ms_for_test};

    const INPUT_MAJOR_OPCODE: u8 = 131;
    const INPUT_FIRST_EVENT: u8 = 85;
    const MAJOR_OPCODE_GET_INPUT_FOCUS: u8 = 43;
    const MAJOR_OPCODE_QUERY_POINTER: u8 = 38;
    const MAJOR_OPCODE_XI_SELECT_EVENTS: u8 = 46;
    const MAJOR_OPCODE_XI_QUERY_VERSION: u8 = 47;
    const ROOT_WINDOW: u32 = 0x003c0;
    const RIGHT_BUTTON_DETAIL: u32 = 2;
    const PACING: Duration = Duration::from_millis(5);
    const PULSES: usize = 400;

    struct ServerState {
        selected: Option<(u32, u16, u32)>,
        pointer_staging: VecDeque<(i16, i16)>,
    }

    struct FakeServer {
        core: fake_server::FakeServer,
        state: Arc<Mutex<ServerState>>,
    }

    impl FakeServer {
        fn spawn(extension_present: bool) -> (DefaultStream, Self) {
            let state = Arc::new(Mutex::new(ServerState {
                selected: None,
                pointer_staging: VecDeque::new(),
            }));
            let dispatch_state = Arc::clone(&state);
            let extensions: &[fake_server::Extension] = if extension_present {
                &[fake_server::Extension {
                    name: "XInputExtension",
                    major_opcode: INPUT_MAJOR_OPCODE,
                    first_event: INPUT_FIRST_EVENT,
                }]
            } else {
                &[]
            };
            let (stream, core) = fake_server::FakeServer::spawn(extensions, |writer| {
                Arc::new(move |seq: u16, request: &[u8]| {
                    dispatch(&writer, &dispatch_state, seq, request)
                })
            });
            (stream, Self { core, state })
        }

        fn stage_pointer(&self, x: i16, y: i16) {
            self.state.lock().unwrap().pointer_staging.push_back((x, y));
        }

        fn selected(&self) -> Option<(u32, u16, u32)> {
            self.state.lock().unwrap().selected
        }

        fn drop_connection(&self) {
            self.core.drop_connection();
        }

        fn deliver_raw_button(&self, event_type: u16, detail: u32, time: u32) {
            let seq = self.core.latest_seq();
            let mut bytes = vec![GE_GENERIC_EVENT, INPUT_MAJOR_OPCODE];
            bytes.extend(seq.to_ne_bytes());
            bytes.extend(0u32.to_ne_bytes());
            bytes.extend(event_type.to_ne_bytes());
            bytes.extend(1u16.to_ne_bytes());
            bytes.extend(time.to_ne_bytes());
            bytes.extend(detail.to_ne_bytes());
            bytes.extend(1u16.to_ne_bytes());
            bytes.extend(0u16.to_ne_bytes());
            bytes.extend(0u32.to_ne_bytes());
            bytes.extend([0u8; 4]);
            self.core.deliver(&bytes);
        }
    }

    fn dispatch(
        writer: &Arc<Mutex<std::os::unix::net::UnixStream>>,
        state: &Arc<Mutex<ServerState>>,
        seq: u16,
        request: &[u8],
    ) {
        match (request[0], request[1]) {
            (INPUT_MAJOR_OPCODE, MAJOR_OPCODE_XI_QUERY_VERSION) => {
                let mut bytes = vec![1u8, 0];
                bytes.extend(seq.to_ne_bytes());
                bytes.extend(0u32.to_ne_bytes());
                bytes.extend(2u16.to_ne_bytes());
                bytes.extend(2u16.to_ne_bytes());
                bytes.extend([0u8; 20]);
                fake_server::deliver(writer, &bytes);
            }
            (INPUT_MAJOR_OPCODE, MAJOR_OPCODE_XI_SELECT_EVENTS) => {
                let window = u32::from_ne_bytes(request[4..8].try_into().unwrap());
                let deviceid = u16::from_ne_bytes(request[12..14].try_into().unwrap());
                let mask = u32::from_ne_bytes(request[16..20].try_into().unwrap());
                state.lock().unwrap().selected = Some((window, deviceid, mask));
            }
            (MAJOR_OPCODE_QUERY_POINTER, _) => {
                let (x, y) = state
                    .lock()
                    .unwrap()
                    .pointer_staging
                    .pop_front()
                    .unwrap_or((0, 0));
                let mut bytes = vec![1u8, 1];
                bytes.extend(seq.to_ne_bytes());
                bytes.extend(0u32.to_ne_bytes());
                bytes.extend(ROOT_WINDOW.to_ne_bytes());
                bytes.extend(0u32.to_ne_bytes());
                bytes.extend(x.to_ne_bytes());
                bytes.extend(y.to_ne_bytes());
                bytes.extend(x.to_ne_bytes());
                bytes.extend(y.to_ne_bytes());
                bytes.extend(0u16.to_ne_bytes());
                bytes.extend(0u16.to_ne_bytes());
                bytes.extend([0u8; 4]);
                fake_server::deliver(writer, &bytes);
            }
            (MAJOR_OPCODE_GET_INPUT_FOCUS, _) => {
                let mut bytes = vec![1u8, 0];
                bytes.extend(seq.to_ne_bytes());
                bytes.extend(0u32.to_ne_bytes());
                bytes.extend(0u32.to_ne_bytes());
                bytes.extend([0u8; 20]);
                fake_server::deliver(writer, &bytes);
            }
            (opcode, minor) => panic!("unexpected request opcode {opcode}/{minor}"),
        }
    }

    fn spawn_source(
        stream: DefaultStream,
    ) -> (Option<MouseSource>, Arc<std::sync::atomic::AtomicBool>) {
        MouseSource::spawn_listening(
            move |sink: Sink| -> Result<TapHandle, ListenError> {
                assemble(fake_server::connect_to(stream), sink)
            },
            run,
        )
    }

    fn gestures_within(pulses: usize, source: &mut MouseSource) -> Vec<ScreenPoint> {
        for _ in 0..pulses {
            let fired = source.poll();
            if !fired.is_empty() {
                return fired;
            }
            std::thread::sleep(PACING);
        }
        Vec::new()
    }

    fn raw_press(detail: u32, time: u32) -> Event {
        Event::XinputRawButtonPress(RawButtonPressEvent {
            response_type: GE_GENERIC_EVENT,
            extension: 0,
            sequence: 0,
            length: 0,
            event_type: RAW_BUTTON_PRESS_EVENT,
            deviceid: 1,
            time,
            detail,
            sourceid: 1,
            flags: Default::default(),
            valuator_mask: Vec::new(),
            axisvalues: Vec::new(),
            axisvalues_raw: Vec::new(),
        })
    }

    fn raw_release(detail: u32, time: u32) -> Event {
        Event::XinputRawButtonRelease(RawButtonReleaseEvent {
            response_type: GE_GENERIC_EVENT,
            extension: 0,
            sequence: 0,
            length: 0,
            event_type: RAW_BUTTON_RELEASE_EVENT,
            deviceid: 1,
            time,
            detail,
            sourceid: 1,
            flags: Default::default(),
            valuator_mask: Vec::new(),
            axisvalues: Vec::new(),
            axisvalues_raw: Vec::new(),
        })
    }

    #[test]
    fn translation_carries_only_left_button_presses_and_releases() {
        assert_eq!(
            raw_button(&raw_press(LEFT_BUTTON_DETAIL, 1_000)),
            Some((LeftButton::Pressed, Duration::from_millis(1_000)))
        );
        assert_eq!(
            raw_button(&raw_release(LEFT_BUTTON_DETAIL, 1_800)),
            Some((LeftButton::Released, Duration::from_millis(1_800)))
        );
        for event in [
            raw_press(RIGHT_BUTTON_DETAIL, 1_000),
            raw_release(RIGHT_BUTTON_DETAIL, 1_800),
        ] {
            assert_eq!(
                raw_button(&event),
                None,
                "button {RIGHT_BUTTON_DETAIL} must never be handled"
            );
        }
        assert_eq!(raw_button(&raw_release(0, 0)), None);
    }

    #[test]
    fn subscription_registers_raw_button_events_for_all_master_devices() {
        let (stream, server) = FakeServer::spawn(true);
        assemble(fake_server::connect_to(stream), Box::new(|_| {}))
            .expect("subscription handshake");
        assert_eq!(
            server.selected(),
            Some((
                ROOT_WINDOW,
                XI_ALL_MASTER_DEVICES,
                u32::from(XIEventMask::RAW_BUTTON_PRESS)
                    | u32::from(XIEventMask::RAW_BUTTON_RELEASE)
            )),
            "the raw button mask must land on the root window for master devices"
        );
    }

    #[test]
    fn an_absent_input_extension_fails_creation() {
        let (stream, _server) = FakeServer::spawn(false);
        assert!(
            matches!(
                assemble(fake_server::connect_to(stream), Box::new(|_| {})),
                Err(ListenError::Protocol(_))
            ),
            "a server without XInput2 must fail the handshake"
        );
    }

    #[test]
    fn an_injected_drag_release_yields_the_selection_gesture() {
        let _guard = SLOT_LOCK.lock().unwrap();
        set_last_drag_release_ms_for_test(0);
        let (stream, server) = FakeServer::spawn(true);
        let (source, degraded) = spawn_source(stream);
        let mut source = source.expect("the subscription must resolve");
        assert!(
            !degraded.load(std::sync::atomic::Ordering::Relaxed),
            "startup failure must not set the mid-run flag"
        );

        server.stage_pointer(100, 100);
        server.deliver_raw_button(RAW_BUTTON_PRESS_EVENT, LEFT_BUTTON_DETAIL, 1_000);
        server.stage_pointer(200, 150);
        server.deliver_raw_button(RAW_BUTTON_RELEASE_EVENT, LEFT_BUTTON_DETAIL, 1_800);

        let gestures = gestures_within(PULSES, &mut source);
        assert_eq!(
            gestures,
            vec![ScreenPoint::new(200, 150)],
            "the release position (queried from the pointer) is the gesture anchor"
        );
        assert!(source.poll().is_empty(), "drained gestures stay drained");
        set_last_drag_release_ms_for_test(0);
    }

    #[test]
    fn non_left_button_events_never_trigger() {
        let (stream, server) = FakeServer::spawn(true);
        let (source, _degraded) = spawn_source(stream);
        let mut source = source.expect("the subscription must resolve");

        server.stage_pointer(100, 100);
        server.deliver_raw_button(RAW_BUTTON_PRESS_EVENT, RIGHT_BUTTON_DETAIL, 1_000);
        server.stage_pointer(200, 150);
        server.deliver_raw_button(RAW_BUTTON_RELEASE_EVENT, RIGHT_BUTTON_DETAIL, 1_800);

        assert!(
            gestures_within(PULSES, &mut source).is_empty(),
            "a right-button drag must stay filtered"
        );
    }

    #[test]
    fn a_dropped_connection_sets_the_degraded_flag() {
        let (stream, server) = FakeServer::spawn(true);
        let (_source, degraded) = spawn_source(stream);
        server.drop_connection();
        for _ in 0..PULSES {
            if degraded.load(std::sync::atomic::Ordering::Relaxed) {
                return;
            }
            std::thread::sleep(PACING);
        }
        panic!("a dropped connection must surface as the degraded flag");
    }
}
