//! X11 协议底座（Linux）的选区传输：剪贴板（CLIPBOARD）选区的原子名、等待
//! 超时与传输尺寸上限集中在本模块，连接复用协议底座的展示标记装配（x11
//! 模块入口），绑定侧（剪贴板目录）只做取用。归属通知（XFixes）的累计数是
//! 哨兵的变更计数：每一次成功占归属都发一条通知，同窗口重复占归属与放弃
//! 归属各发一条（实测记录 S8），累计数前进即剪贴板变化；本应用自身的占归
//! 属（兜底注入前的哨兵占归属）不进累计数——注入轮的写盘归因以“累计数是
//! 他人归属变更”为口径，哨兵轮次闩锁据此对齐。有图判定读目标清单
//! （TARGETS），取材直取图片目标（image/png）的字节，经共享归一化管
//! 线解码。每次计入的归属通知都记下通知自带的服务器毫秒时间戳作“最近变
//! 化时刻”，与划词释放时刻同钟可比（哨兵的新鲜度门据此判先后）。
//!
//! 哨兵占归属：兜底注入前由本应用占住剪贴板归属并放入哨兵文本（注入复制
//! 快捷键的确认基线，以“归属离开自己”为基线），哨兵在位期间本宿主应答取
//! 用请求——目标清单答复文本两个目标、文本目标答复哨兵字节、其余目标按
//! 属主拒答（应答通知的属性置空）。归属旁落（他人占归属）即清哨兵。
//!
//! 归属查询两面：板上是否有属主（快照据此把无主板的“读不到文本”判为空
//! 板而非不可保全——空板按空板保全、恢复轮清板，兜底不再因空板放弃）与
//! 归属是否仍在本宿主（兜底失败轮据此判定板上是本轮自己的哨兵而非他人
//! 内容，收尾按快照恢复，哨兵不在用户剪贴板上残留）。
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
    AtomEnum, ConnectionExt as XprotoExt, CreateWindowAux, EventMask, GetPropertyReply, PropMode,
    SELECTION_NOTIFY_EVENT, SelectionNotifyEvent, SelectionRequestEvent, WindowClass,
};
use x11rb::rust_connection::RustConnection;
use x11rb::x11_utils::Serialize;

use crate::common::composite::READ_WAIT_BUDGET;
use crate::common::image::MAX_SELECTION_BYTES;

const CLIPBOARD_ATOM: &str = "CLIPBOARD";
const TARGETS_ATOM: &str = "TARGETS";
const PNG_TARGET: &str = "image/png";
const INCR_TARGET: &str = "INCR";
const PROPERTY_ATOM: &str = "GLOSS_CLIPBOARD_PROP";

const XFIXES_MAJOR: u32 = 6;
const XFIXES_MINOR: u32 = 0;

const UTF8_STRING_ATOM: u32 = 53;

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
    utf8_string: u32,
    string: u32,
}

pub(crate) struct SelectionHost {
    connection: RustConnection,
    window: u32,
    atoms: Atoms,
    ownership_count: u64,
    last_change_ms: Option<u32>,
    pending_notify: Option<SelectionNotifyEvent>,
    sentinel: Option<Vec<u8>>,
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
            utf8_string: UTF8_STRING_ATOM,
            string: u32::from(AtomEnum::STRING),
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
            last_change_ms: None,
            pending_notify: None,
            sentinel: None,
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
            Event::XfixesSelectionNotify(event) => self.classify_ownership(event),
            Event::SelectionRequest(request) => self.serve_sentinel(request),
            Event::SelectionNotify(notify) => self.pending_notify = Some(notify),
            _ => {}
        }
    }

    fn classify_ownership(&mut self, event: x11rb::protocol::xfixes::SelectionNotifyEvent) {
        if event.owner == self.window {
            return;
        }
        self.ownership_count += 1;
        self.last_change_ms = Some(event.timestamp);
        self.sentinel = None;
    }

    fn last_change_ms(&mut self) -> Option<u32> {
        self.pump().ok()?;
        self.last_change_ms
    }

    fn claim_with_sentinel(&mut self, text: &str) -> Result<(), GlossError> {
        let (window, selection) = (self.window, self.atoms.clipboard);
        self.send(|connection| {
            connection
                .set_selection_owner(window, selection, CURRENT_TIME)
                .map_err(x11_error)?
                .check()
                .map_err(x11_error)
        })?;
        self.sentinel = Some(text.to_owned().into_bytes());
        Ok(())
    }

    fn owner(&mut self) -> Result<u32, GlossError> {
        self.pump()?;
        let selection = self.atoms.clipboard;
        self.send(move |connection| {
            let reply = connection
                .get_selection_owner(selection)
                .map_err(x11_error)?
                .reply()
                .map_err(x11_error)?;
            Ok(reply.owner)
        })
    }

    fn clipboard_held(&mut self) -> Result<bool, GlossError> {
        let held_by_us = self.owner()? == self.window;
        Ok(held_by_us && self.sentinel.is_some())
    }

    fn clipboard_owner_present(&mut self) -> Result<bool, GlossError> {
        Ok(self.owner()? != x11rb::NONE)
    }

    fn serve_sentinel(&mut self, request: SelectionRequestEvent) {
        if let Err(err) = self.answer_request(request) {
            debug!(thread = thread::EVENT, error = %err, "sentinel serve failed");
        }
    }

    fn answer_request(&mut self, request: SelectionRequestEvent) -> Result<(), GlossError> {
        let served = self.sentinel_payload(&request);
        let acknowledged = served.is_some();
        let (requestor, selection, target, property) = (
            request.requestor,
            request.selection,
            request.target,
            request.property,
        );
        self.send(move |connection| {
            if let Some((type_, format, data)) = &served {
                let units = u32::try_from(data.len())
                    .map(|len| len * 8 / u32::from(*format))
                    .unwrap_or(0);
                connection
                    .change_property(
                        PropMode::REPLACE,
                        requestor,
                        property,
                        *type_,
                        *format,
                        units,
                        data,
                    )
                    .map_err(x11_error)?;
            }
            let mut event = [0u8; 32];
            let notify = SelectionNotifyEvent {
                response_type: SELECTION_NOTIFY_EVENT,
                sequence: 0,
                time: CURRENT_TIME,
                requestor,
                selection,
                target,
                property: if acknowledged { property } else { 0 },
            };
            event
                .iter_mut()
                .zip(notify.serialize())
                .for_each(|(slot, byte)| *slot = byte);
            connection
                .send_event(false, requestor, EventMask::NO_EVENT, event)
                .map_err(x11_error)?;
            connection.flush().map_err(x11_error)?;
            Ok(())
        })
    }

    fn sentinel_payload(&self, request: &SelectionRequestEvent) -> Option<(u32, u8, Vec<u8>)> {
        let text = self.sentinel.as_ref()?;
        if request.selection != self.atoms.clipboard {
            return None;
        }
        match request.target {
            target if target == self.atoms.targets => {
                let targets = [self.atoms.utf8_string, self.atoms.string];
                Some((
                    u32::from(AtomEnum::ATOM),
                    32,
                    targets.iter().flat_map(|atom| atom.to_ne_bytes()).collect(),
                ))
            }
            target if target == self.atoms.utf8_string || target == self.atoms.string => {
                Some((target, 8, text.clone()))
            }
            _ => None,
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

pub(crate) fn shared_last_change_ms() -> Option<u32> {
    with_shared_host(|host| Ok(host.last_change_ms()))
        .ok()
        .flatten()
}

pub(crate) fn shared_claim_with_sentinel(text: &str) -> Result<(), GlossError> {
    with_shared_host(|host| host.claim_with_sentinel(text))
}

pub(crate) fn shared_clipboard_held() -> bool {
    match with_shared_host(|host| host.clipboard_held()) {
        Ok(held) => held,
        Err(err) => {
            debug!(
                thread = thread::EVENT,
                error = %err,
                "clipboard ownership query failed, sentinel restore declined"
            );
            false
        }
    }
}

pub(crate) fn shared_clipboard_owner_present() -> Option<bool> {
    with_shared_host(|host| host.clipboard_owner_present()).ok()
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
    use std::io::Cursor;
    use std::os::unix::net::UnixStream;
    use std::sync::{Arc, Mutex, MutexGuard};

    use x11rb::rust_connection::DefaultStream;

    use super::super::fake_server;
    use super::{SHARED_HOST, SelectionHost};

    const MAJOR_OPCODE_INTERN_ATOM: u8 = 16;
    const MAJOR_OPCODE_CREATE_WINDOW: u8 = 1;
    const MAJOR_OPCODE_GET_PROPERTY: u8 = 20;
    const MAJOR_OPCODE_CONVERT_SELECTION: u8 = 24;
    const MAJOR_OPCODE_SET_SELECTION_OWNER: u8 = 22;
    const MAJOR_OPCODE_GET_SELECTION_OWNER: u8 = 23;
    const MAJOR_OPCODE_CHANGE_PROPERTY: u8 = 18;
    const MAJOR_OPCODE_SEND_EVENT: u8 = 25;
    const MAJOR_OPCODE_GET_INPUT_FOCUS: u8 = 43;
    const MAJOR_OPCODE_XFIXES: u8 = 130;
    const XFIXES_MINOR_QUERY_VERSION: u8 = 0;
    const XFIXES_MINOR_SELECT_SELECTION_INPUT: u8 = 2;
    const CORE_SELECTION_NOTIFY: u8 = 31;
    const CORE_SELECTION_REQUEST: u8 = 30;
    const XFIXES_FIRST_EVENT: u8 = 85;
    const ATOM_TYPE: u32 = 4;

    struct ServerState {
        atoms: HashMap<String, u32>,
        next_atom: u32,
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
        owner_set: Option<(u32, u32)>,
        property_writes: Vec<PropertyWrite>,
        sent_events: Vec<Vec<u8>>,
    }

    impl ServerState {
        fn new() -> Self {
            Self {
                atoms: HashMap::new(),
                next_atom: 1000,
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
                owner_set: None,
                property_writes: Vec::new(),
                sent_events: Vec::new(),
            }
        }
    }

    #[derive(Clone)]
    pub(crate) struct PropertyWrite {
        pub(crate) window: u32,
        pub(crate) property: u32,
        pub(crate) type_: u32,
        pub(crate) format: u8,
        pub(crate) data: Vec<u8>,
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
        core: fake_server::FakeServer,
        state: Arc<Mutex<ServerState>>,
    }

    impl FakeServer {
        pub(crate) fn spawn() -> (DefaultStream, Self) {
            let state = Arc::new(Mutex::new(ServerState::new()));
            let dispatch_state = Arc::clone(&state);
            let (stream, core) = fake_server::FakeServer::spawn(
                &[fake_server::Extension {
                    name: "XFIXES",
                    major_opcode: MAJOR_OPCODE_XFIXES,
                    first_event: XFIXES_FIRST_EVENT,
                }],
                |writer| {
                    Arc::new(move |seq: u16, request: &[u8]| {
                        dispatch(&writer, &dispatch_state, seq, request)
                    })
                },
            );
            (stream, Self { core, state })
        }

        pub(crate) fn claim(&self, owner: u32) {
            let timestamp = self.state.lock().unwrap().window;
            self.claim_at(owner, timestamp);
        }

        pub(crate) fn claim_at(&self, owner: u32, timestamp: u32) {
            let (seq, window, selection) = {
                let mut state = self.state.lock().unwrap();
                state.owner_set = Some((owner, state.clipboard));
                (self.core.latest_seq(), state.window, state.clipboard)
            };
            let mut bytes = vec![XFIXES_FIRST_EVENT, 0];
            bytes.extend(seq.to_ne_bytes());
            bytes.extend(window.to_ne_bytes());
            bytes.extend(owner.to_ne_bytes());
            bytes.extend(selection.to_ne_bytes());
            bytes.extend(timestamp.to_ne_bytes());
            bytes.extend(0u32.to_ne_bytes());
            bytes.extend([0u8; 8]);
            self.core.deliver(&bytes);
        }

        pub(crate) fn host_window(&self) -> u32 {
            self.state.lock().unwrap().window
        }

        pub(crate) fn owner_set(&self) -> Option<(u32, u32)> {
            self.state.lock().unwrap().owner_set
        }

        pub(crate) fn property_writes(&self) -> Vec<PropertyWrite> {
            self.state.lock().unwrap().property_writes.clone()
        }

        pub(crate) fn sent_events(&self) -> Vec<Vec<u8>> {
            self.state.lock().unwrap().sent_events.clone()
        }

        pub(crate) fn clipboard_atom(&self) -> u32 {
            self.state.lock().unwrap().clipboard
        }

        pub(crate) fn targets_atom(&self) -> u32 {
            self.state.lock().unwrap().targets
        }

        pub(crate) fn deliver_selection_request(
            &self,
            requestor: u32,
            selection: u32,
            target: u32,
            property: u32,
        ) {
            let (seq, owner) = {
                let state = self.state.lock().unwrap();
                (self.core.latest_seq(), state.window)
            };
            let mut bytes = vec![CORE_SELECTION_REQUEST, 0];
            bytes.extend(seq.to_ne_bytes());
            bytes.extend(0u32.to_ne_bytes());
            bytes.extend(owner.to_ne_bytes());
            bytes.extend(requestor.to_ne_bytes());
            bytes.extend(selection.to_ne_bytes());
            bytes.extend(target.to_ne_bytes());
            bytes.extend(property.to_ne_bytes());
            bytes.extend([0u8; 4]);
            self.core.deliver(&bytes);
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
        let connection = fake_server::connect_to(stream);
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

    fn dispatch(
        writer: &Arc<Mutex<UnixStream>>,
        state: &Arc<Mutex<ServerState>>,
        seq: u16,
        request: &[u8],
    ) {
        match request[0] {
            MAJOR_OPCODE_INTERN_ATOM => intern_atom(writer, state, seq, request),
            MAJOR_OPCODE_CREATE_WINDOW => {
                state.lock().unwrap().window =
                    u32::from_ne_bytes(request[4..8].try_into().unwrap());
            }
            MAJOR_OPCODE_CONVERT_SELECTION => convert_selection(writer, state, seq, request),
            MAJOR_OPCODE_GET_PROPERTY => get_property(writer, state, seq),
            MAJOR_OPCODE_SET_SELECTION_OWNER => {
                let owner = u32::from_ne_bytes(request[4..8].try_into().unwrap());
                let selection = u32::from_ne_bytes(request[8..12].try_into().unwrap());
                state.lock().unwrap().owner_set = Some((owner, selection));
            }
            MAJOR_OPCODE_GET_SELECTION_OWNER => get_selection_owner(writer, state, seq),
            MAJOR_OPCODE_CHANGE_PROPERTY => {
                let units = u32::from_ne_bytes(request[20..24].try_into().unwrap()) as usize;
                let format = usize::from(request[16] / 8).max(1);
                let write = PropertyWrite {
                    window: u32::from_ne_bytes(request[4..8].try_into().unwrap()),
                    property: u32::from_ne_bytes(request[8..12].try_into().unwrap()),
                    type_: u32::from_ne_bytes(request[12..16].try_into().unwrap()),
                    format: request[16],
                    data: request[24..24 + units * format].to_vec(),
                };
                state.lock().unwrap().property_writes.push(write);
            }
            MAJOR_OPCODE_SEND_EVENT => {
                state
                    .lock()
                    .unwrap()
                    .sent_events
                    .push(request[12..44].to_vec());
            }
            MAJOR_OPCODE_GET_INPUT_FOCUS => get_input_focus(writer, seq),
            MAJOR_OPCODE_XFIXES => match request[1] {
                XFIXES_MINOR_QUERY_VERSION => xfixes_query_version(writer, seq),
                XFIXES_MINOR_SELECT_SELECTION_INPUT => {}
                minor => panic!("unexpected xfixes request minor opcode {minor}"),
            },
            opcode => panic!("unexpected request opcode {opcode}"),
        }
    }

    fn get_selection_owner(
        writer: &Arc<Mutex<UnixStream>>,
        state: &Arc<Mutex<ServerState>>,
        seq: u16,
    ) {
        let owner = state
            .lock()
            .unwrap()
            .owner_set
            .map_or(0, |(owner, _)| owner);
        let mut bytes = vec![1u8, 0];
        bytes.extend(seq.to_ne_bytes());
        bytes.extend(0u32.to_ne_bytes());
        bytes.extend(owner.to_ne_bytes());
        bytes.extend([0u8; 20]);
        fake_server::deliver(writer, &bytes);
    }

    fn get_input_focus(writer: &Arc<Mutex<UnixStream>>, seq: u16) {
        let mut bytes = vec![1u8, 0];
        bytes.extend(seq.to_ne_bytes());
        bytes.extend(0u32.to_ne_bytes());
        bytes.extend([0u8; 24]);
        fake_server::deliver(writer, &bytes);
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
        fake_server::deliver(writer, &bytes);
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
            fake_server::deliver(writer, &bytes);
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
        fake_server::deliver(writer, &bytes);
    }

    fn xfixes_query_version(writer: &Arc<Mutex<UnixStream>>, seq: u16) {
        let mut bytes = vec![1u8, 0];
        bytes.extend(seq.to_ne_bytes());
        bytes.extend(0u32.to_ne_bytes());
        bytes.extend(6u32.to_ne_bytes());
        bytes.extend(0u32.to_ne_bytes());
        bytes.extend([0u8; 16]);
        fake_server::deliver(writer, &bytes);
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
        fake_server::deliver(writer, &bytes);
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
    fn the_last_counted_notify_stamps_its_server_timestamp() {
        let (mut host, server) = connected_host();
        assert_eq!(
            host.last_change_ms(),
            None,
            "no ownership change means no change clock yet"
        );
        server.claim_at(0x1111, 700);
        assert_eq!(host.last_change_ms(), Some(700));
        server.claim_at(0x2222, 900);
        assert_eq!(
            host.last_change_ms(),
            Some(900),
            "the newest counted notify carries the change clock"
        );
        server.claim(0x3333);
        assert_eq!(
            host.last_change_ms(),
            Some(server.host_window()),
            "the default claim stamps the harness default, not a stale one"
        );
    }

    #[test]
    fn our_own_sentinel_claim_stays_ledger_neutral_and_lands_on_the_server() {
        let (mut host, server) = connected_host();
        host.claim_with_sentinel("gloss-clipboard-sentinel")
            .expect("claim");
        assert_eq!(
            host.ownership_count(),
            Some(0),
            "our own claim must not advance the count: the injection round's \
             attribution counts foreign ownership changes only"
        );
        assert_eq!(
            server.owner_set(),
            Some((server.host_window(), server.clipboard_atom())),
            "the claim must reach the server as the host window owning CLIPBOARD"
        );
    }

    #[test]
    fn clipboard_held_is_true_only_while_the_sentinel_still_owns_the_board() {
        let (mut host, server) = connected_host();
        assert!(
            !host.clipboard_held().expect("owner query"),
            "before any claim the board is not ours"
        );
        host.claim_with_sentinel("gloss-clipboard-sentinel")
            .expect("claim");
        assert!(
            host.clipboard_held().expect("owner query"),
            "an unconfirmed round leaves the sentinel in place: still ours"
        );
        server.claim(0x7171);
        assert!(
            !host.clipboard_held().expect("owner query"),
            "once another owner took the board it is no longer ours"
        );
        host.claim_with_sentinel("gloss-clipboard-sentinel")
            .expect("claim");
        server.claim(0);
        assert!(
            !host.clipboard_held().expect("owner query"),
            "an abandoned board reads as not ours, not as a held sentinel"
        );
    }

    #[test]
    fn clipboard_owner_present_follows_the_live_selection_owner() {
        let (mut host, server) = connected_host();
        assert!(
            !host.clipboard_owner_present().expect("owner query"),
            "a board nobody owns is empty"
        );
        server.claim(0x1111);
        assert!(host.clipboard_owner_present().expect("owner query"));
        server.claim(0);
        assert!(
            !host.clipboard_owner_present().expect("owner query"),
            "releasing the selection empties the board again"
        );
    }

    const SERVE_PULSES: usize = 400;
    const SERVE_PACING: Duration = Duration::from_millis(5);

    fn await_serves(server: &tests_harness::FakeServer, expected: usize) -> Vec<Vec<u8>> {
        for _ in 0..SERVE_PULSES {
            let events = server.sent_events();
            if events.len() >= expected {
                return events;
            }
            std::thread::sleep(SERVE_PACING);
        }
        server.sent_events()
    }

    #[test]
    fn the_sentinel_answers_a_targets_request_with_the_text_targets() {
        let (mut host, server) = connected_host();
        host.claim_with_sentinel("sentinel-bytes").expect("claim");

        server.deliver_selection_request(
            0x5151,
            server.clipboard_atom(),
            server.targets_atom(),
            0x6161,
        );
        host.ownership_count();
        let events = await_serves(&server, 1);
        let writes = server.property_writes();
        assert_eq!(writes.len(), 1, "the targets request is answered");
        assert_eq!(
            (
                writes[0].window,
                writes[0].property,
                writes[0].type_,
                writes[0].format
            ),
            (0x5151, 0x6161, u32::from(AtomEnum::ATOM), 32)
        );
        let targets: Vec<u32> = writes[0]
            .data
            .chunks_exact(4)
            .map(|chunk| u32::from_ne_bytes(chunk.try_into().unwrap()))
            .collect();
        assert_eq!(
            targets,
            vec![UTF8_STRING_ATOM, u32::from(AtomEnum::STRING)],
            "the sentinel serves the two text targets"
        );

        assert_eq!(events.len(), 1, "every request gets a selection notify");
        assert_eq!(events[0][0], SELECTION_NOTIFY_EVENT);
        assert_eq!(
            u32::from_ne_bytes(events[0][20..24].try_into().unwrap()),
            0x6161,
            "the acknowledged notify carries the request's property"
        );
    }

    #[test]
    fn the_sentinel_answers_text_requests_with_the_sentinel_bytes() {
        let (mut host, server) = connected_host();
        host.claim_with_sentinel("sentinel-bytes").expect("claim");

        server.deliver_selection_request(0x5151, server.clipboard_atom(), UTF8_STRING_ATOM, 0x6162);
        host.ownership_count();
        await_serves(&server, 1);
        let writes = server.property_writes();
        assert_eq!(writes.len(), 1);
        assert_eq!(
            (writes[0].property, writes[0].type_, writes[0].format),
            (0x6162, UTF8_STRING_ATOM, 8),
            "the text request is answered with the sentinel bytes"
        );
        assert_eq!(writes[0].data, b"sentinel-bytes".to_vec());
    }

    #[test]
    fn unknown_targets_and_a_lost_ownership_refuse_without_writes() {
        let (mut host, server) = connected_host();
        host.claim_with_sentinel("sentinel-bytes").expect("claim");

        server.deliver_selection_request(
            0x5151,
            server.clipboard_atom(),
            server.png_atom(),
            0x6161,
        );
        host.ownership_count();
        let events = await_serves(&server, 1);
        assert!(
            server.property_writes().is_empty(),
            "a non-text target is refused by the sentinel"
        );
        assert_eq!(events.len(), 1);
        assert_eq!(
            u32::from_ne_bytes(events[0][20..24].try_into().unwrap()),
            0,
            "the refusal notify carries a null property"
        );

        server.claim(0x7171);
        host.ownership_count();
        server.deliver_selection_request(0x5151, server.clipboard_atom(), UTF8_STRING_ATOM, 0x6163);
        host.ownership_count();
        let events = await_serves(&server, 2);
        assert_eq!(
            server.property_writes().len(),
            0,
            "once ownership left us the sentinel answers nothing"
        );
        assert_eq!(
            events.len(),
            2,
            "the stray request still gets a refusal notify"
        );
        assert_eq!(u32::from_ne_bytes(events[1][20..24].try_into().unwrap()), 0);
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
