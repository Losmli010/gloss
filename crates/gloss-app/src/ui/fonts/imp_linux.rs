//! 系统字体发现（系统（Linux））：字体数据库（fontdb）扫描与族名查询。
//!
//! 字体数据库（fontdb）进程内扫描一次系统字体目录（含极简配置解析的重定向
//! 目录），按候选家族名逐个查询常规面，文件路径与面序号直接由数据库交回，
//! 字节一次性读进界面库（egui），集合文件不需要单面解析。家族字体与字节
//! 背衬的类型与文件装载在共享背衬模块（backing）：字节背衬以内存映射优先、
//! 整包拷贝兜底，两种形态只由发现器构造。查找失败只降级不阻塞启动：候选
//! 全落空时交回“无发现”，命名字体族由父模块的既有降级路径兜到内置字形，
//! 与平台发现器族的约定一致。

#[cfg(test)]
pub(super) const DISCOVERY_PRESENT: bool = true;

use std::sync::OnceLock;

use fontdb::{Database, Family, Query, Source, Stretch, Style, Weight};
use gloss_core::log::{debug, info, thread, warn};

use super::FONT_NAME;
use super::backing::{FamilyFont, load_backing};

static DATABASE: OnceLock<Database> = OnceLock::new();

pub(super) fn load_cjk(families: &[&str]) -> Option<FamilyFont> {
    load_family(families).inspect(|font| {
        info!(
            thread = thread::FONTS,
            font = FONT_NAME,
            bytes = font.bytes.len(),
            face = font.index,
            "located system CJK font"
        );
    })
}

pub(super) fn load_family(families: &[&str]) -> Option<FamilyFont> {
    for family in families {
        let Some(face) = regular_face(family) else {
            debug!(thread = thread::FONTS, family, "font family not matched");
            continue;
        };
        let Source::File(path) = &face.source else {
            debug!(
                thread = thread::FONTS,
                family, "matched face has no file path"
            );
            continue;
        };
        let bytes = match load_backing(path) {
            Ok(bytes) => bytes,
            Err(err) => {
                warn!(
                    thread = thread::FONTS,
                    family,
                    error = err,
                    path = %path.display(),
                    "failed to load matched font file"
                );
                continue;
            }
        };
        return Some(FamilyFont {
            bytes,
            index: face.index,
        });
    }
    debug!(
        thread = thread::FONTS,
        ?families,
        "exhausted font family candidates"
    );
    None
}

fn regular_face(family: &str) -> Option<&'static fontdb::FaceInfo> {
    let query = Query {
        families: &[Family::Name(family)],
        weight: Weight::NORMAL,
        stretch: Stretch::Normal,
        style: Style::Normal,
    };
    database().query(&query).and_then(|id| database().face(id))
}

fn database() -> &'static Database {
    DATABASE.get_or_init(|| {
        let mut database = Database::new();
        database.load_system_fonts();
        database
    })
}
