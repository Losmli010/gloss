//! 应用回放的选择性证明（Kani）：被证对象是闭环层的应用与回放两个入口本体
//! （公开导出的应用面——净变更装配与倒序回放），函数零输入输出、零外部函数
//! 接口、零锁、零浮点、零异步。性质：任意短文本与不超过三条已证不相交的候
//! 选，装配出的净变更倒序回放还原终稿，终稿与回放产物逐位一致；域界：文本
//! 长度、候选条数、替换长度与字符字母表设界以压解界代价，界内取值任意；坐
//! 标界使跨度不越原文，越界拒绝路径归单元测试。域界与取舍见本文件对应的
//! 记录。

use gloss_plumb::core::edit::{DisjointEdits, Edit};
use gloss_plumb::engine::apply::{apply, replay};

const MAX_EDITS: usize = 3;
const TEXT_CAP: usize = 3;
const REPLACE_CAP: usize = 1;
const ALPHABET: u8 = 4;

#[kani::proof]
#[kani::unwind(8)]
fn replay_of_proven_disjoint_edits_restores_the_final_text() {
    let raw_len: usize = kani::any();
    kani::assume(raw_len <= TEXT_CAP);
    let mut original: Vec<char> = Vec::with_capacity(TEXT_CAP);
    for _ in 0..TEXT_CAP {
        if original.len() < raw_len {
            let raw: u8 = kani::any();
            kani::assume(raw < ALPHABET);
            original.push((b'a' + raw) as char);
        }
    }

    let raw_count: usize = kani::any();
    kani::assume(raw_count <= MAX_EDITS);
    let mut edits: Vec<Edit> = Vec::with_capacity(MAX_EDITS);
    let mut spans: Vec<gloss_plumb::core::span::Span> = Vec::with_capacity(MAX_EDITS);
    for _ in 0..MAX_EDITS {
        if edits.len() >= raw_count {
            continue;
        }
        let start: usize = kani::any();
        let len: usize = kani::any();
        kani::assume(start <= TEXT_CAP);
        kani::assume(len >= 1 && len <= TEXT_CAP);
        kani::assume(start + len <= raw_len);
        if let Ok(span) = gloss_plumb::core::span::Span::new(start, start + len) {
            let raw_rep: usize = kani::any();
            kani::assume(raw_rep <= REPLACE_CAP);
            let mut replacement: Vec<char> = Vec::with_capacity(REPLACE_CAP);
            for _ in 0..REPLACE_CAP {
                if replacement.len() < raw_rep {
                    let raw: u8 = kani::any();
                    kani::assume(raw < ALPHABET);
                    replacement.push((b'a' + raw) as char);
                }
            }
            let disjoint = spans.iter().all(|kept| !kept.intersects(&span));
            kani::assume(disjoint);
            if let Ok(edit) = Edit::new(span, replacement) {
                edits.push(edit);
                spans.push(span);
            }
        }
    }

    let Ok(proven) = DisjointEdits::try_new(edits) else {
        kani::assert(false, "assumed-disjoint candidates must assemble");
        return;
    };
    let Ok(application) = apply(&original, &proven) else {
        kani::assert(false, "in-bounds disjoint edits must apply");
        return;
    };
    kani::assert(
        application.changes().len() == proven.edits().len(),
        "every edit becomes exactly one net change",
    );
    let replayed = replay(&original, application.changes());
    match replayed {
        Ok(text) => {
            kani::assert(
                text == application.text(),
                "reverse replay of the net changes restores the final text",
            );
        }
        Err(_) => {
            kani::assert(false, "in-bounds net changes must replay");
        }
    }
}
