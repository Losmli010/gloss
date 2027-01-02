//! 选区宿主的传输面：哨兵占归属与应答、归属查询、选区转换与直读。
//!
//! 宿主状态与归属账本住父模块，本模块只写协议往返：哨兵占归属以同步校验
//! 收尾；应答面只服务注入轮的哨兵窗口（毫秒级），不追求完整选区属主的协
//! 议面——超面目标按属主拒答（应答通知的属性置空）。选区转换请求按选区
//! 原子参数化（剪贴板的有图判定与图片直读、主选区的文本直读共用一条转换
//! 通道），单次直传应答只读一份，超单次回复上限与大块传输（INCR）不留。
//! 主选区直读只认统一码文本目标（UTF8_STRING）：复合文本（COMPOUND_TEXT）
//! 等其余文本目标不做转码，应答形态不符或字节不是有效的统一码转换格式
//! （UTF-8）都按交付不出处理，兜底链还有注入一段。应答认领按选区原子核
//! 对——超预算的迟到应答（属性原子两选区共用）会被下一次转换错认，错配
//! 通知不认领、继续等预算；属主拒绝（属性置空）即刻交付不出，不拖满预算。
//! 中段直读挂在空选区让渡的每轮重读上，属主在位而不应答时该轮吃满读等待
//! 预算——最差情形落在误划失败路径的时延上，有界且罕见（无属主时服务器
//! 即刻回失败通知，不走满预算）。字段与私有助手都取自父模块（子模块可见
//! 父模块私有项），方法对测试模块开放到宿主目录一层。

use std::time::{Duration, Instant};

use gloss_core::log::{debug, thread};
use gloss_core::model::GlossError;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{
    AtomEnum, ConnectionExt as XprotoExt, EventMask, GetPropertyReply, PropMode,
    SELECTION_NOTIFY_EVENT, SelectionNotifyEvent, SelectionRequestEvent,
};
use x11rb::x11_utils::Serialize;

use crate::common::composite::READ_WAIT_BUDGET;
use crate::common::image::MAX_SELECTION_BYTES;

pub(super) const TARGETS_ATOM: &str = "TARGETS";
pub(super) const PNG_TARGET: &str = "image/png";
pub(super) const INCR_TARGET: &str = "INCR";
pub(super) const PROPERTY_ATOM: &str = "GLOSS_CLIPBOARD_PROP";

const NOTIFY_PACING: Duration = Duration::from_millis(5);

const PROPERTY_REPLY_UNITS: u32 = (MAX_SELECTION_BYTES / 4) as u32;

use super::{CURRENT_TIME, SelectionHost, x11_error};

impl SelectionHost {
    pub(super) fn claim_with_sentinel(&mut self, text: &str) -> Result<(), GlossError> {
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

    pub(super) fn owner(&mut self) -> Result<u32, GlossError> {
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

    pub(super) fn clipboard_held(&mut self) -> Result<bool, GlossError> {
        let held_by_us = self.owner()? == self.window;
        Ok(held_by_us && self.sentinel.is_some())
    }

    pub(super) fn clipboard_owner_present(&mut self) -> Result<bool, GlossError> {
        Ok(self.owner()? != x11rb::NONE)
    }

    pub(super) fn serve_sentinel(&mut self, request: SelectionRequestEvent) {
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

    pub(super) fn clipboard_has_image(&mut self) -> bool {
        let targets = match self.request_selection(
            self.atoms.clipboard,
            self.atoms.targets,
            READ_WAIT_BUDGET,
        ) {
            Ok(Some(reply))
                if reply.type_ == u32::from(AtomEnum::ATOM) && reply.bytes_after == 0 =>
            {
                reply
            }
            _ => return false,
        };
        atom_list(&targets.value).contains(&self.atoms.png)
    }

    pub(super) fn read_clipboard_png(
        &mut self,
        budget: Duration,
    ) -> Result<Option<Vec<u8>>, GlossError> {
        let Some(reply) = self.request_selection(self.atoms.clipboard, self.atoms.png, budget)?
        else {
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

    pub(super) fn read_primary_text(
        &mut self,
        budget: Duration,
    ) -> Result<Option<String>, GlossError> {
        let Some(reply) =
            self.request_selection(self.atoms.primary, self.atoms.utf8_string, budget)?
        else {
            return Ok(None);
        };
        if reply.type_ != self.atoms.utf8_string || reply.bytes_after != 0 {
            debug!(
                thread = thread::EVENT,
                "primary selection text beyond the direct utf-8 shape, no text"
            );
            return Ok(None);
        }
        Ok(String::from_utf8(reply.value)
            .ok()
            .filter(|text| !text.is_empty()))
    }

    pub(super) fn request_selection(
        &mut self,
        selection: u32,
        target: u32,
        budget: Duration,
    ) -> Result<Option<GetPropertyReply>, GlossError> {
        self.pending_notify = None;
        let (requestor, property) = (self.window, self.atoms.property);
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
                if notify.selection != selection {
                    continue;
                }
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

fn atom_list(bytes: &[u8]) -> Vec<u32> {
    bytes
        .chunks_exact(4)
        .filter_map(|chunk| chunk.try_into().ok())
        .map(u32::from_ne_bytes)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::atom_list;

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
