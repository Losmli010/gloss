//! 剪贴板图片取材读取器的平台绑定：把共享归一化形状（平台中立共享层）
//! 绑定到系统（Linux）原语。
//!
//! 共享形状（预算判定、降采样、便携式网络图形（PNG）编码与“竞态→交付
//! 不出→解码”三路）住平台中立共享层（common）；本模块只提供计数读数、
//! 交付与映射两个原语——计数读数取修复扩展（XFixes）归属通知的累计数，
//! 交付经选区传输直取图片目标（image/png）的字节（属主拒绝、目标缺席与
//! 等待超时判交付不出；大块传输（INCR）与超单次回复上限判图片不可用），
//! 映射固定为便携式网络图形（PNG）解码格式，载荷经零拷贝借用视图直通解
//! 码。1 观察与 2 取材之间剪贴板可能被覆
//! 盖：读取器比对累计数现值——不一致即竞态，共享层静默丢弃。
//!
//! 日志红线：图像只记字节数与像素尺寸，内容与字节永不落日志、不落盘、
//! 不进错误消息。

use std::borrow::Cow;
use std::sync::Arc;

use gloss_core::model::GlossError;
use gloss_core::ports::ClipboardImageReader;

pub use crate::common::image::SystemImageReader;

use crate::common::image::DeliveredFlavor;
use crate::linux::x11::selection;

impl ClipboardImageReader for SystemImageReader {
    fn read(&mut self) -> Result<Option<Arc<[u8]>>, GlossError> {
        self.read_with(
            super::clipboard_change_count,
            selection::shared_read_png,
            |bytes| {
                Ok(DeliveredFlavor {
                    flavor_len: bytes.len(),
                    format: image::ImageFormat::Png,
                    payload: Cow::Borrowed(bytes),
                })
            },
        )
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::AtomicBool;

    use gloss_core::model::GlossError;
    use gloss_core::ports::{ClipboardImageReader as _, ClipboardWatcher as _};

    use super::super::ClipboardWatchSource;
    use super::*;
    use crate::linux::x11::selection::tests_harness::{encoded_png_2x2, install_connected_host};

    #[test]
    fn the_observed_board_is_delivered_through_the_shared_pipeline() {
        let installed = install_connected_host();
        let mut watch = ClipboardWatchSource::new(Arc::new(AtomicBool::new(true)));
        let png = encoded_png_2x2();
        installed
            .server
            .stage_targets(&[installed.server.png_atom()]);
        installed.server.stage_png(&png);
        installed.server.claim(0x3333);
        let events = watch.poll();
        assert_eq!(events.len(), 1, "the image write must be observed once");
        let mut reader = SystemImageReader::new(watch.observer());
        let delivered = reader
            .read()
            .expect("read must succeed")
            .expect("the observed image must still be on the board");
        let decoded = image::load_from_memory(&delivered).expect("valid png");
        assert_eq!((decoded.width(), decoded.height()), (2, 2));
    }

    #[test]
    fn a_board_that_moved_on_after_the_observation_is_dropped_as_a_race() {
        let installed = install_connected_host();
        let mut watch = ClipboardWatchSource::new(Arc::new(AtomicBool::new(true)));
        installed
            .server
            .stage_targets(&[installed.server.png_atom()]);
        installed.server.stage_png(&encoded_png_2x2());
        installed.server.claim(0x4444);
        assert_eq!(watch.poll().len(), 1, "the first copy is observed");
        installed.server.claim(0x5555);
        let mut reader = SystemImageReader::new(watch.observer());
        assert_eq!(
            reader.read().expect("read"),
            None,
            "a re-copied board must not deliver the stale observation"
        );
    }

    #[test]
    fn an_incr_board_fails_the_read_as_unavailable() {
        let installed = install_connected_host();
        let mut watch = ClipboardWatchSource::new(Arc::new(AtomicBool::new(true)));
        installed
            .server
            .stage_targets(&[installed.server.png_atom()]);
        installed.server.stage_incr_png();
        installed.server.claim(0x6666);
        assert_eq!(watch.poll().len(), 1, "the image claim is observed");
        let mut reader = SystemImageReader::new(watch.observer());
        let err = reader.read().expect_err("incr transfer is unavailable");
        assert_eq!(err, GlossError::ImageUnavailable);
    }
}
