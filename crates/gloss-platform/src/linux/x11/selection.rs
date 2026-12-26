//! X11 协议底座（Linux）的选区传输：剪贴板（CLIPBOARD）选区的原子名、等待
//! 超时与传输尺寸上限集中在本模块，连接复用协议底座的展示标记装配（x11
//! 模块入口），绑定侧（剪贴板目录）只做取用。归属通知（XFixes）的累计数是
//! 哨兵的变更计数：每一次成功占归属都发一条通知，同窗口重复占归属与放弃
//! 归属各发一条（实测记录 S8），累计数前进即剪贴板变化。有图判定读目标
//! 清单（TARGETS），取材直取图片目标（image/png）的字节，经共享归一化管
//! 线解码。
//!
//! 设界对齐共享层：目标清单与目标字节都受共享取材字节上限
//! （MAX_SELECTION_BYTES）约束，属主拒绝、目标缺席、清单与字节超单次回复
//! 上限、等待超时分别落入无图与图片不可用；大块传输（INCR）不做分块续传，
//! 直接判图片不可用。等待超时复用共享层的读等待预算（技术决策 T10，不在
//! 本目录另设同义常量），属主应答以轮询事件等待，间隔只收窄应答延迟。
//! 观察与取材之间的竞态判定要求哨兵与读取器看到同一份累计数：共享宿主是
//! 进程级单例，一条连接一份累计数，连接断裂就地废弃，下一次取用重连并按
//! 新基线重记。零手写外部函数接口、零不安全块；选区内容与图像字节永不落
//! 日志、不进错误消息。
//!
//! 第一层测试不需要真机：连接可架在内存双工流上，测试装置（tests_harness）
//! 提供内存双工流与一个只讲所需协议子集的假显示服务，装配入口在测试里接
//! 流入连接。

use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use gloss_core::log::{debug, thread};
use gloss_core::model::GlossError;
use x11rb::connection::Connection;
use x11rb::protocol::Event;
use x11rb::protocol::xfixes::{ConnectionExt as XfixesExt, SelectionEventMask};
use x11rb::protocol::xproto::{
    AtomEnum, ConnectionExt as XprotoExt, CreateWindowAux, GetPropertyReply, SelectionNotifyEvent,
    WindowClass,
};
use x11rb::rust_connection::RustConnection;

use crate::common::composite::READ_WAIT_BUDGET;
use crate::common::image::MAX_SELECTION_BYTES;

const CLIPBOARD_ATOM: &str = "CLIPBOARD";
const TARGETS_ATOM: &str = "TARGETS";
const PNG_TARGET: &str = "image/png";
const INCR_TARGET: &str = "INCR";
const PROPERTY_ATOM: &str = "GLOSS_CLIPBOARD_PROP";

const XFIXES_MAJOR: u32 = 6;
const XFIXES_MINOR: u32 = 0;

const CURRENT_TIME: u32 = 0;

const NOTIFY_PACING: Duration = Duration::from_millis(5);

const PROPERTY_REPLY_UNITS: u32 = (MAX_SELECTION_BYTES / 4) as u32;

static SHARED_HOST: Mutex<Option<SelectionHost>> = Mutex::new(None);

struct Atoms {
    clipboard: u32,
    targets: u32,
    png: u32,
    incr: u32,
    property: u32,
}

pub(crate) struct SelectionHost {
    connection: RustConnection,
    window: u32,
    atoms: Atoms,
    ownership_count: u64,
    pending_notify: Option<SelectionNotifyEvent>,
    broken: bool,
}

impl SelectionHost {
    fn connect() -> Result<Self, GlossError> {
        Self::assemble(super::connect()?)
    }

    fn assemble(connection: RustConnection) -> Result<Self, GlossError> {
        let root = root_window(&connection)?;
        let window = connection.generate_id().map_err(x11_error)?;
        connection
            .create_window(
                0,
                window,
                root,
                0,
                0,
                1,
                1,
                0,
                WindowClass::INPUT_ONLY,
                0,
                &CreateWindowAux::new(),
            )
            .map_err(x11_error)?;
        let atoms = Atoms {
            clipboard: intern(&connection, CLIPBOARD_ATOM, true)?,
            targets: intern(&connection, TARGETS_ATOM, true)?,
            png: intern(&connection, PNG_TARGET, true)?,
            incr: intern(&connection, INCR_TARGET, true)?,
            property: intern(&connection, PROPERTY_ATOM, false)?,
        };
        connection
            .xfixes_query_version(XFIXES_MAJOR, XFIXES_MINOR)
            .map_err(x11_error)?
            .reply()
            .map_err(x11_error)?;
        let mask = SelectionEventMask::SET_SELECTION_OWNER
            | SelectionEventMask::SELECTION_WINDOW_DESTROY
            | SelectionEventMask::SELECTION_CLIENT_CLOSE;
        connection
            .xfixes_select_selection_input(window, atoms.clipboard, mask)
            .map_err(x11_error)?;
        connection.flush().map_err(x11_error)?;
        Ok(Self {
            connection,
            window,
            atoms,
            ownership_count: 0,
            pending_notify: None,
            broken: false,
        })
    }

    fn send<T>(
        &mut self,
        op: impl FnOnce(&RustConnection) -> Result<T, GlossError>,
    ) -> Result<T, GlossError> {
        let outcome = op(&self.connection);
        if outcome.is_err() {
            self.broken = true;
        }
        outcome
    }

    fn ownership_count(&mut self) -> Option<u64> {
        self.pump().ok()?;
        Some(self.ownership_count)
    }

    fn pump(&mut self) -> Result<(), GlossError> {
        self.send(|connection| connection.flush().map_err(x11_error))?;
        loop {
            let Some(event) =
                self.send(|connection| connection.poll_for_event().map_err(x11_error))?
            else {
                return Ok(());
            };
            self.classify(event);
        }
    }

    fn classify(&mut self, event: Event) {
        match event {
            Event::XfixesSelectionNotify(_) => self.ownership_count += 1,
            Event::SelectionNotify(notify) => self.pending_notify = Some(notify),
            _ => {}
        }
    }

    fn clipboard_has_image(&mut self) -> bool {
        let targets = match self.request_selection(self.atoms.targets, READ_WAIT_BUDGET) {
            Ok(Some(reply))
                if reply.type_ == u32::from(AtomEnum::ATOM) && reply.bytes_after == 0 =>
            {
                reply
            }
            _ => return false,
        };
        atom_list(&targets.value).contains(&self.atoms.png)
    }

    fn read_clipboard_png(&mut self, budget: Duration) -> Result<Option<Vec<u8>>, GlossError> {
        let Some(reply) = self.request_selection(self.atoms.png, budget)? else {
            return Ok(None);
        };
        if reply.type_ == self.atoms.incr || reply.bytes_after != 0 {
            debug!(
                thread = thread::EVENT,
                bytes = reply.value.len(),
                "clipboard image beyond the direct transfer shape, image unavailable"
            );
            return Err(GlossError::ImageUnavailable);
        }
        if reply.type_ == self.atoms.png && !reply.value.is_empty() {
            return Ok(Some(reply.value));
        }
        Ok(None)
    }

    fn request_selection(
        &mut self,
        target: u32,
        budget: Duration,
    ) -> Result<Option<GetPropertyReply>, GlossError> {
        self.pending_notify = None;
        let (requestor, selection, property) =
            (self.window, self.atoms.clipboard, self.atoms.property);
        self.send(move |connection| {
            connection
                .convert_selection(requestor, selection, target, property, CURRENT_TIME)
                .map_err(x11_error)?;
            Ok(())
        })?;
        let started = Instant::now();
        loop {
            self.pump()?;
            if let Some(notify) = self.pending_notify.take() {
                if notify.property != self.atoms.property {
                    return Ok(None);
                }
                return self.fetch_property().map(Some);
            }
            if started.elapsed() >= budget {
                return Ok(None);
            }
            std::thread::sleep(NOTIFY_PACING);
        }
    }

    fn fetch_property(&mut self) -> Result<GetPropertyReply, GlossError> {
        let (window, property) = (self.window, self.atoms.property);
        self.send(move |connection| {
            let cookie = connection
                .get_property(
                    false,
                    window,
                    property,
                    AtomEnum::ANY,
                    0,
                    PROPERTY_REPLY_UNITS,
                )
                .map_err(x11_error)?;
            cookie.reply().map_err(x11_error)
        })
    }
}

fn root_window(connection: &RustConnection) -> Result<u32, GlossError> {
    connection
        .setup()
        .roots
        .first()
        .map(|screen| screen.root)
        .ok_or_else(|| GlossError::Config("x11: server reports no screen".into()))
}

fn intern(
    connection: &RustConnection,
    name: &str,
    only_if_exists: bool,
) -> Result<u32, GlossError> {
    let cookie = connection
        .intern_atom(only_if_exists, name.as_bytes())
        .map_err(x11_error)?;
    let reply = cookie.reply().map_err(x11_error)?;
    Ok(reply.atom)
}

fn atom_list(bytes: &[u8]) -> Vec<u32> {
    bytes
        .chunks_exact(4)
        .filter_map(|chunk| chunk.try_into().ok())
        .map(u32::from_ne_bytes)
        .collect()
}

fn x11_error(err: impl std::fmt::Display) -> GlossError {
    GlossError::Config(format!("x11: {err}"))
}

fn shared_slot() -> MutexGuard<'static, Option<SelectionHost>> {
    SHARED_HOST
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

pub(crate) fn with_shared_host<T>(
    op: impl FnOnce(&mut SelectionHost) -> Result<T, GlossError>,
) -> Result<T, GlossError> {
    let mut slot = shared_slot();
    if slot.is_none() {
        *slot = Some(SelectionHost::connect()?);
    }
    let Some(host) = slot.as_mut() else {
        return Err(GlossError::Config("x11: selection host unavailable".into()));
    };
    let outcome = op(host);
    if host.broken {
        *slot = None;
    }
    outcome
}

pub(crate) fn shared_ownership_count() -> Option<u64> {
    with_shared_host(|host| Ok(host.ownership_count()))
        .ok()
        .flatten()
}

pub(crate) fn shared_has_image() -> bool {
    with_shared_host(|host| Ok(host.clipboard_has_image())).unwrap_or(false)
}

pub(crate) fn shared_read_png() -> Result<Option<Vec<u8>>, GlossError> {
    with_shared_host(|host| host.read_clipboard_png(READ_WAIT_BUDGET))
}

#[cfg(test)]
pub(crate) mod tests_harness {
    use std::collections::HashMap;
    use std::io::{Cursor, Read, Write};
    use std::os::unix::net::UnixStream;
    use std::sync::{Arc, Mutex, MutexGuard};

    use x11rb::protocol::xproto::{
        BackingStore, Depth, EventMask, Format, ImageOrder, Screen, Setup, VisualClass, Visualtype,
    };
    use x11rb::rust_connection::{DefaultStream, RustConnection};
    use x11rb::x11_utils::Serialize;

    use super::{SHARED_HOST, SelectionHost};

    const MAJOR_OPCODE_QUERY_EXTENSION: u8 = 98;
    const MAJOR_OPCODE_INTERN_ATOM: u8 = 16;
    const MAJOR_OPCODE_CREATE_WINDOW: u8 = 1;
    const MAJOR_OPCODE_GET_PROPERTY: u8 = 20;
    const MAJOR_OPCODE_CONVERT_SELECTION: u8 = 24;
    const MAJOR_OPCODE_XFIXES: u8 = 130;
    const XFIXES_MINOR_QUERY_VERSION: u8 = 0;
    const XFIXES_MINOR_SELECT_SELECTION_INPUT: u8 = 2;
    const CORE_SELECTION_NOTIFY: u8 = 31;
    const XFIXES_FIRST_EVENT: u8 = 85;
    const ATOM_TYPE: u32 = 4;

    struct ServerState {
        atoms: HashMap<String, u32>,
        next_atom: u32,
        seq: u16,
        window: u32,
        clipboard: u32,
        targets: u32,
        png: u32,
        incr: u32,
        staged_targets: Option<Vec<u32>>,
        staged_targets_bytes_after: u32,
        staged_png: Option<PngStaged>,
        staged_property: Option<PropertyStaged>,
        mode: RespondMode,
    }

    impl ServerState {
        fn new() -> Self {
            Self {
                atoms: HashMap::new(),
                next_atom: 1000,
                seq: 0,
                window: 0,
                clipboard: 0,
                targets: 0,
                png: 0,
                incr: 0,
                staged_targets: None,
                staged_targets_bytes_after: 0,
                staged_png: None,
                staged_property: None,
                mode: RespondMode::Answer,
            }
        }
    }

    #[derive(Clone, Copy, PartialEq, Eq)]
    enum RespondMode {
        Answer,
        Refuse,
        Silent,
    }

    #[derive(Clone)]
    struct PngStaged {
        incr: bool,
        bytes: Vec<u8>,
        bytes_after: u32,
    }

    #[derive(Clone)]
    struct PropertyStaged {
        type_: u32,
        format: u8,
        value: Vec<u8>,
        bytes_after: u32,
    }

    pub(crate) struct FakeServer {
        writer: Arc<Mutex<UnixStream>>,
        state: Arc<Mutex<ServerState>>,
    }

    impl FakeServer {
        pub(crate) fn spawn() -> (DefaultStream, Self) {
            let (client, server) = UnixStream::pair().expect("socket pair");
            let writer = Arc::new(Mutex::new(server.try_clone().expect("clone")));
            let state = Arc::new(Mutex::new(ServerState::new()));
            let thread_writer = Arc::clone(&writer);
            let thread_state = Arc::clone(&state);
            let _thread = std::thread::Builder::new()
                .name("fake-x11-server".into())
                .spawn(move || run_server(server, thread_writer, thread_state));
            let stream = DefaultStream::from_unix_stream(client).expect("stream").0;
            let fake = Self { writer, state };
            (stream, fake)
        }

        pub(crate) fn claim(&self, owner: u32) {
            let (seq, window, selection) = {
                let state = self.state.lock().unwrap();
                (state.seq, state.window, state.clipboard)
            };
            let mut bytes = vec![XFIXES_FIRST_EVENT, 0];
            bytes.extend(seq.to_ne_bytes());
            bytes.extend(window.to_ne_bytes());
            bytes.extend(owner.to_ne_bytes());
            bytes.extend(selection.to_ne_bytes());
            bytes.extend(0u32.to_ne_bytes());
            bytes.extend(0u32.to_ne_bytes());
            bytes.extend([0u8; 8]);
            deliver(&self.writer, &bytes);
        }

        pub(crate) fn png_atom(&self) -> u32 {
            self.state.lock().unwrap().png
        }

        pub(crate) fn stage_targets(&self, atoms: &[u32]) {
            let mut state = self.state.lock().unwrap();
            state.staged_targets = Some(atoms.to_vec());
            state.staged_targets_bytes_after = 0;
            state.staged_property = None;
        }

        pub(crate) fn stage_oversize_targets(&self, atoms: &[u32], bytes_after: u32) {
            let mut state = self.state.lock().unwrap();
            state.staged_targets = Some(atoms.to_vec());
            state.staged_targets_bytes_after = bytes_after;
            state.staged_property = None;
        }

        pub(crate) fn stage_png(&self, bytes: &[u8]) {
            let mut state = self.state.lock().unwrap();
            state.staged_png = Some(PngStaged {
                incr: false,
                bytes: bytes.to_vec(),
                bytes_after: 0,
            });
            state.staged_property = None;
        }

        pub(crate) fn stage_incr_png(&self) {
            let mut state = self.state.lock().unwrap();
            state.staged_png = Some(PngStaged {
                incr: true,
                bytes: 0u32.to_ne_bytes().to_vec(),
                bytes_after: 0,
            });
            state.staged_property = None;
        }

        pub(crate) fn stage_oversize_png(&self, bytes: &[u8], bytes_after: u32) {
            let mut state = self.state.lock().unwrap();
            state.staged_png = Some(PngStaged {
                incr: false,
                bytes: bytes.to_vec(),
                bytes_after,
            });
            state.staged_property = None;
        }

        pub(crate) fn refuse_selection(&self) {
            self.state.lock().unwrap().mode = RespondMode::Refuse;
        }

        pub(crate) fn go_silent(&self) {
            self.state.lock().unwrap().mode = RespondMode::Silent;
        }

        pub(crate) fn answer_selection(&self) {
            self.state.lock().unwrap().mode = RespondMode::Answer;
        }
    }

    pub(crate) struct InstalledHost {
        pub(crate) server: FakeServer,
        _restore: SharedHostRestore,
        _lock: MutexGuard<'static, ()>,
    }

    pub(crate) fn install_connected_host() -> InstalledHost {
        let lock = lock_shared_host_tests();
        let (host, server) = connected_host();
        let restore = install_shared_host(host);
        InstalledHost {
            server,
            _restore: restore,
            _lock: lock,
        }
    }

    static TEST_SERIALIZATION: Mutex<()> = Mutex::new(());

    fn lock_shared_host_tests() -> MutexGuard<'static, ()> {
        TEST_SERIALIZATION
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    struct SharedHostRestore(Option<SelectionHost>);

    impl Drop for SharedHostRestore {
        fn drop(&mut self) {
            let mut slot = SHARED_HOST
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            *slot = self.0.take();
        }
    }

    fn install_shared_host(host: SelectionHost) -> SharedHostRestore {
        let mut slot = SHARED_HOST
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        SharedHostRestore(slot.replace(host))
    }

    pub(crate) fn connected_host() -> (SelectionHost, FakeServer) {
        let (stream, server) = FakeServer::spawn();
        let connection = RustConnection::connect_to_stream(stream, 0).expect("in-memory handshake");
        let host = SelectionHost::assemble(connection).expect("host assembly");
        (host, server)
    }

    pub(crate) fn encoded_png_2x2() -> Vec<u8> {
        let rgba = vec![
            255u8, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 255, 0,
        ];
        let canvas = image::RgbaImage::from_raw(2, 2, rgba).expect("canvas");
        let mut bytes = Cursor::new(Vec::new());
        canvas
            .write_to(&mut bytes, image::ImageFormat::Png)
            .expect("encode");
        bytes.into_inner()
    }

    fn deliver(writer: &Mutex<UnixStream>, bytes: &[u8]) {
        let mut stream = writer.lock().unwrap();
        stream.write_all(bytes).expect("write");
    }

    fn run_server(
        mut server: UnixStream,
        writer: Arc<Mutex<UnixStream>>,
        state: Arc<Mutex<ServerState>>,
    ) {
        serve_setup(&mut server, &writer);
        loop {
            let mut header = [0u8; 4];
            server.read_exact(&mut header).expect("request header");
            let units = u16::from_ne_bytes([header[2], header[3]]) as usize;
            assert!(units > 0, "big-request encoding is not supported here");
            let mut request = header.to_vec();
            request.resize(units * 4, 0);
            server.read_exact(&mut request[4..]).expect("request body");
            dispatch(&writer, &state, &request);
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

    fn dispatch(writer: &Arc<Mutex<UnixStream>>, state: &Arc<Mutex<ServerState>>, request: &[u8]) {
        let seq = {
            let mut state = state.lock().unwrap();
            state.seq += 1;
            state.seq
        };
        match request[0] {
            MAJOR_OPCODE_QUERY_EXTENSION => query_extension(writer, seq, request),
            MAJOR_OPCODE_INTERN_ATOM => intern_atom(writer, state, seq, request),
            MAJOR_OPCODE_CREATE_WINDOW => {
                state.lock().unwrap().window =
                    u32::from_ne_bytes(request[4..8].try_into().unwrap());
            }
            MAJOR_OPCODE_CONVERT_SELECTION => convert_selection(writer, state, seq, request),
            MAJOR_OPCODE_GET_PROPERTY => get_property(writer, state, seq),
            MAJOR_OPCODE_XFIXES => match request[1] {
                XFIXES_MINOR_QUERY_VERSION => xfixes_query_version(writer, seq),
                XFIXES_MINOR_SELECT_SELECTION_INPUT => {}
                minor => panic!("unexpected xfixes request minor opcode {minor}"),
            },
            opcode => panic!("unexpected request opcode {opcode}"),
        }
    }

    fn query_extension(writer: &Arc<Mutex<UnixStream>>, seq: u16, request: &[u8]) {
        let name_len = u16::from_ne_bytes([request[4], request[5]]) as usize;
        let name = std::str::from_utf8(&request[8..8 + name_len]).expect("utf-8 name");
        let mut bytes = vec![1u8, 0];
        bytes.extend(seq.to_ne_bytes());
        bytes.extend(0u32.to_ne_bytes());
        if name == "XFIXES" {
            bytes.extend([1u8, MAJOR_OPCODE_XFIXES, XFIXES_FIRST_EVENT, 128]);
        } else {
            bytes.extend([0u8, 0, 0, 0]);
        }
        bytes.extend([0u8; 20]);
        deliver(writer, &bytes);
    }

    fn intern_atom(
        writer: &Arc<Mutex<UnixStream>>,
        state: &Arc<Mutex<ServerState>>,
        seq: u16,
        request: &[u8],
    ) {
        let name_len = u16::from_ne_bytes([request[4], request[5]]) as usize;
        let name = std::str::from_utf8(&request[8..8 + name_len])
            .expect("utf-8 name")
            .to_owned();
        let atom = {
            let mut state = state.lock().unwrap();
            let known = state.atoms.get(&name).copied();
            let atom = known.unwrap_or_else(|| {
                state.next_atom += 1;
                let fresh = state.next_atom;
                state.atoms.insert(name.clone(), fresh);
                fresh
            });
            match name.as_str() {
                "CLIPBOARD" => state.clipboard = atom,
                "TARGETS" => state.targets = atom,
                "image/png" => state.png = atom,
                "INCR" => state.incr = atom,
                _ => {}
            }
            atom
        };
        let mut bytes = vec![1u8, 0];
        bytes.extend(seq.to_ne_bytes());
        bytes.extend(0u32.to_ne_bytes());
        bytes.extend(atom.to_ne_bytes());
        bytes.extend([0u8; 20]);
        deliver(writer, &bytes);
    }

    fn convert_selection(
        writer: &Arc<Mutex<UnixStream>>,
        state: &Arc<Mutex<ServerState>>,
        seq: u16,
        request: &[u8],
    ) {
        let requestor = u32::from_ne_bytes(request[4..8].try_into().unwrap());
        let selection = u32::from_ne_bytes(request[8..12].try_into().unwrap());
        let target = u32::from_ne_bytes(request[12..16].try_into().unwrap());
        let property = u32::from_ne_bytes(request[16..20].try_into().unwrap());
        let mut state = state.lock().unwrap();
        match state.mode {
            RespondMode::Silent => {}
            RespondMode::Refuse => {
                deliver_core_notify(
                    writer,
                    seq,
                    CoreNotify {
                        requestor,
                        selection,
                        target,
                        property: 0,
                    },
                );
            }
            RespondMode::Answer => {
                state.staged_property = match target {
                    t if t == state.targets => {
                        state.staged_targets.as_ref().map(|atoms| PropertyStaged {
                            type_: ATOM_TYPE,
                            format: 32,
                            value: pack_words(atoms),
                            bytes_after: state.staged_targets_bytes_after,
                        })
                    }
                    t if t == state.png => state.staged_png.as_ref().map(|png| PropertyStaged {
                        type_: if png.incr { state.incr } else { state.png },
                        format: 8,
                        value: png.bytes.clone(),
                        bytes_after: png.bytes_after,
                    }),
                    _ => None,
                };
                deliver_core_notify(
                    writer,
                    seq,
                    CoreNotify {
                        requestor,
                        selection,
                        target,
                        property,
                    },
                );
            }
        }
    }

    fn get_property(writer: &Arc<Mutex<UnixStream>>, state: &Arc<Mutex<ServerState>>, seq: u16) {
        let staged = state.lock().unwrap().staged_property.clone();
        let Some(staged) = staged else {
            let mut bytes = vec![1u8, 0];
            bytes.extend(seq.to_ne_bytes());
            bytes.extend(0u32.to_ne_bytes());
            bytes.extend([0u8; 24]);
            deliver(writer, &bytes);
            return;
        };
        let pad = (4 - staged.value.len() % 4) % 4;
        let units = ((staged.value.len() + pad) / 4) as u32;
        let value_len = match staged.format {
            32 => staged.value.len() / 4,
            _ => staged.value.len(),
        } as u32;
        let mut bytes = vec![1u8, staged.format];
        bytes.extend(seq.to_ne_bytes());
        bytes.extend(units.to_ne_bytes());
        bytes.extend(staged.type_.to_ne_bytes());
        bytes.extend(staged.bytes_after.to_ne_bytes());
        bytes.extend(value_len.to_ne_bytes());
        bytes.extend([0u8; 12]);
        bytes.extend(&staged.value);
        bytes.extend(vec![0u8; pad]);
        deliver(writer, &bytes);
    }

    fn xfixes_query_version(writer: &Arc<Mutex<UnixStream>>, seq: u16) {
        let mut bytes = vec![1u8, 0];
        bytes.extend(seq.to_ne_bytes());
        bytes.extend(0u32.to_ne_bytes());
        bytes.extend(6u32.to_ne_bytes());
        bytes.extend(0u32.to_ne_bytes());
        bytes.extend([0u8; 16]);
        deliver(writer, &bytes);
    }

    struct CoreNotify {
        requestor: u32,
        selection: u32,
        target: u32,
        property: u32,
    }

    fn deliver_core_notify(writer: &Arc<Mutex<UnixStream>>, seq: u16, notify: CoreNotify) {
        let mut bytes = vec![CORE_SELECTION_NOTIFY, 0];
        bytes.extend(seq.to_ne_bytes());
        bytes.extend(0u32.to_ne_bytes());
        bytes.extend(notify.requestor.to_ne_bytes());
        bytes.extend(notify.selection.to_ne_bytes());
        bytes.extend(notify.target.to_ne_bytes());
        bytes.extend(notify.property.to_ne_bytes());
        bytes.extend([0u8; 8]);
        deliver(writer, &bytes);
    }

    fn pack_words(atoms: &[u32]) -> Vec<u8> {
        atoms.iter().flat_map(|atom| atom.to_ne_bytes()).collect()
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use gloss_core::model::GlossError;

    use super::tests_harness::{connected_host, encoded_png_2x2};
    use super::*;

    #[test]
    fn assembly_completes_the_handshake_and_resolves_the_selection_atoms() {
        let (mut host, server) = connected_host();
        server.stage_targets(&[server.png_atom()]);
        assert!(host.clipboard_has_image(), "the interning must line up");
        assert_eq!(
            host.ownership_count(),
            Some(0),
            "a fresh host starts at zero"
        );
    }

    #[test]
    fn every_ownership_claim_advances_the_cumulative_count() {
        let (mut host, server) = connected_host();
        server.claim(0x1111);
        server.claim(0x1111);
        assert_eq!(
            host.ownership_count(),
            Some(2),
            "the same owner re-claiming counts (S8)"
        );
        server.claim(0);
        assert_eq!(
            host.ownership_count(),
            Some(3),
            "abandoning ownership counts too"
        );
    }

    #[test]
    fn has_image_follows_the_targets_list_membership() {
        let (mut host, server) = connected_host();
        server.stage_targets(&[server.png_atom(), 0x0077]);
        assert!(host.clipboard_has_image());
        server.stage_targets(&[0x0077]);
        assert!(
            !host.clipboard_has_image(),
            "a text-only board has no image"
        );
        server.refuse_selection();
        assert!(!host.clipboard_has_image(), "a refused read has no image");
    }

    #[test]
    fn targets_beyond_one_reply_are_not_an_image() {
        let (mut host, server) = connected_host();
        server.stage_oversize_targets(&[server.png_atom()], 64);
        assert!(
            !host.clipboard_has_image(),
            "a truncated targets list must not count as an image"
        );
    }

    #[test]
    fn a_png_round_trip_returns_the_preset_bytes() {
        let (mut host, server) = connected_host();
        let png = encoded_png_2x2();
        server.stage_png(&png);
        assert_eq!(
            host.read_clipboard_png(READ_WAIT_BUDGET).expect("read"),
            Some(png)
        );
    }

    #[test]
    fn an_incr_reply_is_judged_unavailable() {
        let (mut host, server) = connected_host();
        server.stage_incr_png();
        let err = host
            .read_clipboard_png(READ_WAIT_BUDGET)
            .expect_err("incr transfer is unavailable");
        assert_eq!(err, GlossError::ImageUnavailable);
    }

    #[test]
    fn a_property_beyond_one_reply_is_judged_unavailable() {
        let (mut host, server) = connected_host();
        server.stage_oversize_png(&[0xff; 16], MAX_SELECTION_BYTES as u32);
        let err = host
            .read_clipboard_png(READ_WAIT_BUDGET)
            .expect_err("oversize transfer is unavailable");
        assert_eq!(err, GlossError::ImageUnavailable);
    }

    #[test]
    fn a_refused_or_empty_target_delivers_nothing() {
        let (mut host, server) = connected_host();
        server.refuse_selection();
        assert_eq!(
            host.read_clipboard_png(READ_WAIT_BUDGET).expect("refused"),
            None,
            "a refused selection delivers no image"
        );
        server.answer_selection();
        server.stage_png(&[]);
        assert_eq!(
            host.read_clipboard_png(READ_WAIT_BUDGET).expect("empty"),
            None,
            "an empty png property delivers no image"
        );
    }

    #[test]
    fn a_silent_owner_exhausts_the_wait_budget() {
        let (mut host, server) = connected_host();
        server.go_silent();
        assert_eq!(
            host.read_clipboard_png(Duration::ZERO).expect("timeout"),
            None,
            "an unresponsive owner exhausts the budget quietly"
        );
    }

    #[test]
    fn atom_lists_parse_native_order_words() {
        let words = [1u32.to_ne_bytes(), 2u32.to_ne_bytes()].concat();
        assert_eq!(atom_list(&words), vec![1, 2]);
        assert_eq!(
            atom_list(&[1, 2, 3]),
            Vec::<u32>::new(),
            "a trailing partial word is dropped"
        );
    }
}
