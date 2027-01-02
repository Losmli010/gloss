//! X11 协议底座（Linux）：连接、扩展窗口管理提示（EWMH）的活动窗口查询、
//! 输入扩展（XInput2）的原始按钮事件订阅与指针坐标查询。
//!
//! 只懂协议：连接展示标记（DISPLAY）指到的显示服务、读根窗口的活动窗口
//! 属性（_NET_ACTIVE_WINDOW）与目标窗口的进程号属性（_NET_WM_PID）、
//! 原子名集中在这里；其余模块只做绑定。连接走纯本语言（Rust）实现，零
//! 手写外部函数接口、零不安全块。取值都是定长单值属性读，不做批量传输；
//! 剪贴板选区传输（选区原子名、等待超时与尺寸上限）住选区传输模块
//! （selection），原始按钮事件订阅住输入底座（input），复制快捷键注入与
//! 键码跨组解析住注入底座（test），协议常数不散落。
//!
//! 长度为四字节的取值按本机字节序解析成无符号三十二位整数；属性缺席、
//! 取值形态不符（空、非整四字节）都返回缺席，调用方按“无事实”处理——
//! 探针读不到不该升级成拦截。活动窗口号单独交出：原生 Wayland 窗口持焦点
//! 时活动窗口属性取零（实测记录 S3（d）），值缺席与零值同作缺席，进程号
//! 查询与兜底注入的档位闸门各自消费（进程号查询按窗口续读，注入闸门按窗
//! 口在场与否分派）。
//!
//! 第一层测试不需要真机：连接可架在内存双工流上，测试装置（fake_server）
//! 提供内存双工流与一个只讲所需协议子集的假显示服务，选区传输与输入底座
//! 各自装配假服务并接流入连接。

use gloss_core::model::GlossError;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{AtomEnum, ConnectionExt};
use x11rb::rust_connection::RustConnection;

pub(crate) mod input;
pub(crate) mod selection;
pub(crate) mod test;

const ACTIVE_WINDOW_ATOM: &str = "_NET_ACTIVE_WINDOW";
const WM_PID_ATOM: &str = "_NET_WM_PID";

pub(crate) fn connect() -> Result<RustConnection, GlossError> {
    let (connection, _screen) =
        RustConnection::connect(None).map_err(|err| GlossError::Config(format!("x11: {err}")))?;
    Ok(connection)
}

pub(crate) fn active_window(connection: &RustConnection) -> Result<Option<u32>, GlossError> {
    let root = connection
        .setup()
        .roots
        .first()
        .map(|screen| screen.root)
        .ok_or_else(|| GlossError::Config("x11: server reports no screen".into()))?;
    Ok(get_u32(
        connection,
        root,
        intern(connection, ACTIVE_WINDOW_ATOM)?,
        AtomEnum::WINDOW,
    )?
    .filter(|window| *window != 0))
}

pub(crate) fn active_window_process_id(
    connection: &RustConnection,
) -> Result<Option<u32>, GlossError> {
    let Some(window) = active_window(connection)? else {
        return Ok(None);
    };
    window_process_id(connection, window)
}

pub(crate) fn window_process_id(
    connection: &RustConnection,
    window: u32,
) -> Result<Option<u32>, GlossError> {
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
pub(crate) mod fake_server {
    use std::collections::HashMap;
    use std::io::{Read, Write};
    use std::net::Shutdown;
    use std::os::unix::net::UnixStream;
    use std::sync::atomic::{AtomicU16, Ordering};
    use std::sync::{Arc, Mutex};

    use x11rb::protocol::xproto::{
        BackingStore, Depth, EventMask, Format, ImageOrder, Screen, Setup, VisualClass, Visualtype,
    };
    use x11rb::rust_connection::{DefaultStream, RustConnection};
    use x11rb::x11_utils::Serialize;

    const MAJOR_OPCODE_QUERY_EXTENSION: u8 = 98;

    pub(crate) type Dispatch = dyn Fn(u16, &[u8]) + Send + Sync;

    #[derive(Clone, Copy)]
    pub(crate) struct Extension {
        pub(crate) name: &'static str,
        pub(crate) major_opcode: u8,
        pub(crate) first_event: u8,
    }

    pub(crate) struct FakeServer {
        writer: Arc<Mutex<UnixStream>>,
        latest_seq: Arc<AtomicU16>,
    }

    impl FakeServer {
        pub(crate) fn spawn<F>(extensions: &[Extension], make_dispatch: F) -> (DefaultStream, Self)
        where
            F: FnOnce(Arc<Mutex<UnixStream>>) -> Arc<Dispatch>,
        {
            let (client, server) = UnixStream::pair().expect("socket pair");
            let writer = Arc::new(Mutex::new(server.try_clone().expect("clone")));
            let latest_seq = Arc::new(AtomicU16::new(0));
            let table: Arc<HashMap<&'static str, (u8, u8)>> = Arc::new(
                extensions
                    .iter()
                    .map(|ext| (ext.name, (ext.major_opcode, ext.first_event)))
                    .collect(),
            );
            let dispatch = make_dispatch(Arc::clone(&writer));
            let thread_writer = Arc::clone(&writer);
            let thread_seq = Arc::clone(&latest_seq);
            let _thread = std::thread::Builder::new()
                .name("fake-x11-server".into())
                .spawn(move || run_server(server, thread_writer, thread_seq, table, dispatch))
                .expect("fake server thread");
            let stream = DefaultStream::from_unix_stream(client).expect("stream").0;
            (stream, Self { writer, latest_seq })
        }

        pub(crate) fn latest_seq(&self) -> u16 {
            self.latest_seq.load(Ordering::Relaxed)
        }

        pub(crate) fn deliver(&self, bytes: &[u8]) {
            let mut stream = self.writer.lock().unwrap();
            stream.write_all(bytes).expect("write");
        }

        pub(crate) fn drop_connection(&self) {
            let stream = self.writer.lock().unwrap();
            #[allow(clippy::let_underscore_must_use)]
            let _ = stream.shutdown(Shutdown::Both);
        }
    }

    pub(crate) fn connect_to(stream: DefaultStream) -> RustConnection {
        RustConnection::connect_to_stream(stream, 0).expect("in-memory handshake")
    }

    fn run_server(
        mut server: UnixStream,
        writer: Arc<Mutex<UnixStream>>,
        latest_seq: Arc<AtomicU16>,
        extensions: Arc<HashMap<&'static str, (u8, u8)>>,
        dispatch: Arc<Dispatch>,
    ) {
        serve_setup(&mut server, &writer);
        let mut seq = 0u16;
        loop {
            let mut header = [0u8; 4];
            if server.read_exact(&mut header).is_err() {
                return;
            }
            let units = u16::from_ne_bytes([header[2], header[3]]) as usize;
            assert!(units > 0, "big-request encoding is not supported here");
            let mut request = header.to_vec();
            request.resize(units * 4, 0);
            if server.read_exact(&mut request[4..]).is_err() {
                return;
            }
            seq = seq.wrapping_add(1);
            latest_seq.store(seq, Ordering::Relaxed);
            if request[0] == MAJOR_OPCODE_QUERY_EXTENSION {
                query_extension(&writer, seq, &request, &extensions);
                continue;
            }
            dispatch(seq, &request);
        }
    }

    fn serve_setup(server: &mut UnixStream, writer: &Mutex<UnixStream>) {
        let mut header = [0u8; 12];
        server.read_exact(&mut header).expect("setup header");
        let name_len = u16::from_ne_bytes([header[6], header[7]]) as usize;
        let data_len = u16::from_ne_bytes([header[8], header[9]]) as usize;
        let rest = name_len + (4 - name_len % 4) % 4 + data_len + (4 - data_len % 4) % 4;
        let mut rest = vec![0u8; rest];
        server.read_exact(&mut rest).expect("setup rest");
        deliver(writer, &setup_reply());
    }

    fn setup_reply() -> Vec<u8> {
        let mut setup = Setup {
            status: 1,
            protocol_major_version: 11,
            protocol_minor_version: 0,
            length: 0,
            release_number: 0,
            resource_id_base: 0x0040_0000,
            resource_id_mask: 0x001f_ffff,
            motion_buffer_size: 0,
            maximum_request_length: 65535,
            image_byte_order: ImageOrder::LSB_FIRST,
            bitmap_format_bit_order: ImageOrder::LSB_FIRST,
            bitmap_format_scanline_unit: 32,
            bitmap_format_scanline_pad: 32,
            min_keycode: 8,
            max_keycode: 255,
            vendor: b"fake-x11-tests".to_vec(),
            pixmap_formats: vec![Format {
                depth: 24,
                bits_per_pixel: 32,
                scanline_pad: 32,
            }],
            roots: vec![fake_screen()],
        };
        let length = ((setup.serialize().len() - 8) / 4) as u16;
        setup.length = length;
        setup.serialize()
    }

    fn fake_screen() -> Screen {
        Screen {
            root: 0x003c0,
            default_colormap: 0x0020,
            white_pixel: 0x00ff_ffff,
            black_pixel: 0,
            current_input_masks: EventMask::NO_EVENT,
            width_in_pixels: 1024,
            height_in_pixels: 768,
            width_in_millimeters: 300,
            height_in_millimeters: 200,
            min_installed_maps: 1,
            max_installed_maps: 1,
            root_visual: 0x0021,
            backing_stores: BackingStore::NOT_USEFUL,
            save_unders: false,
            root_depth: 24,
            allowed_depths: vec![Depth {
                depth: 24,
                visuals: vec![Visualtype {
                    visual_id: 0x0021,
                    class: VisualClass::TRUE_COLOR,
                    bits_per_rgb_value: 8,
                    colormap_entries: 256,
                    red_mask: 0x00ff_0000,
                    green_mask: 0x0000_ff00,
                    blue_mask: 0x0000_00ff,
                }],
            }],
        }
    }

    fn query_extension(
        writer: &Arc<Mutex<UnixStream>>,
        seq: u16,
        request: &[u8],
        extensions: &HashMap<&'static str, (u8, u8)>,
    ) {
        let name_len = u16::from_ne_bytes([request[4], request[5]]) as usize;
        let name = std::str::from_utf8(&request[8..8 + name_len]).expect("utf-8 name");
        let mut bytes = vec![1u8, 0];
        bytes.extend(seq.to_ne_bytes());
        bytes.extend(0u32.to_ne_bytes());
        if let Some((major_opcode, first_event)) = extensions.get(name) {
            bytes.extend([1u8, *major_opcode, *first_event, 128]);
        } else {
            bytes.extend([0u8, 0, 0, 0]);
        }
        bytes.extend([0u8; 20]);
        deliver(writer, &bytes);
    }

    pub(crate) fn deliver(writer: &Mutex<UnixStream>, bytes: &[u8]) {
        let mut stream = writer.lock().unwrap();
        stream.write_all(bytes).expect("write");
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use x11rb::rust_connection::DefaultStream;

    use super::fake_server;
    use super::first_u32;

    const MAJOR_OPCODE_INTERN_ATOM: u8 = 16;
    const MAJOR_OPCODE_GET_PROPERTY: u8 = 20;
    const WINDOW_TYPE_ATOM: u32 = 33;
    const ACTIVE_WINDOW_ATOM_ID: u32 = 1_770;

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

    fn staged_active_window(active: Option<u32>) -> DefaultStream {
        let (stream, _server) = fake_server::FakeServer::spawn(&[], move |writer| {
            Arc::new(move |seq: u16, request: &[u8]| match request[0] {
                MAJOR_OPCODE_INTERN_ATOM => {
                    let mut bytes = vec![1u8, 0];
                    bytes.extend(seq.to_ne_bytes());
                    bytes.extend(0u32.to_ne_bytes());
                    bytes.extend(ACTIVE_WINDOW_ATOM_ID.to_ne_bytes());
                    bytes.extend([0u8; 20]);
                    fake_server::deliver(&writer, &bytes);
                }
                MAJOR_OPCODE_GET_PROPERTY => match active {
                    Some(value) => {
                        let mut bytes = vec![1u8, 32];
                        bytes.extend(seq.to_ne_bytes());
                        bytes.extend(1u32.to_ne_bytes());
                        bytes.extend(WINDOW_TYPE_ATOM.to_ne_bytes());
                        bytes.extend(0u32.to_ne_bytes());
                        bytes.extend(1u32.to_ne_bytes());
                        bytes.extend([0u8; 12]);
                        bytes.extend(value.to_ne_bytes());
                        fake_server::deliver(&writer, &bytes);
                    }
                    None => {
                        let mut bytes = vec![1u8, 0];
                        bytes.extend(seq.to_ne_bytes());
                        bytes.extend(0u32.to_ne_bytes());
                        bytes.extend(0u32.to_ne_bytes());
                        bytes.extend(0u32.to_ne_bytes());
                        bytes.extend(0u32.to_ne_bytes());
                        bytes.extend([0u8; 12]);
                        fake_server::deliver(&writer, &bytes);
                    }
                },
                opcode => panic!("unexpected request opcode {opcode}"),
            })
        });
        stream
    }

    fn active_window_on(active: Option<u32>) -> Result<Option<u32>, gloss_core::model::GlossError> {
        let connection = fake_server::connect_to(staged_active_window(active));
        super::active_window(&connection)
    }

    #[test]
    fn the_active_window_reads_the_root_property_value() {
        assert_eq!(
            active_window_on(Some(0x2a)),
            Ok(Some(0x2a)),
            "an X11 window holding focus surfaces as the active window"
        );
    }

    #[test]
    fn a_zero_active_window_reads_as_absent() {
        assert_eq!(
            active_window_on(Some(0)),
            Ok(None),
            "a native wayland window holding focus zeroes the property (S3(d)), \
             and zero means absent like an unset property"
        );
    }

    #[test]
    fn an_absent_active_window_property_reads_as_absent() {
        assert_eq!(active_window_on(None), Ok(None));
    }
}
