//! 构建脚本：枚举规范包目录（规则、事实表、档案与代理定义四类落点）生成嵌
//! 入清单，清单随源码编译进嵌入面——包目录是唯一事实源，目录里增删文件重
//! 跑构建即更新，没有第二份要维护的清单。目录缺席即对应类为空（规则与事实
//! 表随迁入批次落位），标准登记表不在嵌入面（那是维护工件，不是引擎数据）。
//! 落点与扩展名相称：配置格式（TOML）三类之外，代理定义落点收标记语言
//! （Markdown）——定义的行文是散文数据，不是引擎解析的配置。脚本失败经标
//! 准错误退出非零：此刻应用进程尚不存在，日志出口未装配。
//!
//! 清单按路径字典序排列后逐份写死进生成文件：路径与内容都进清单，指纹对
//! 原文计，内容或落点一变指纹即变；变更监视挂在包目录整树上，目录内增删
//! 文件即重跑。

use std::fs;
use std::path::Path;

const KINDS: [&str; 4] = ["rules", "facts", "profiles", "agents"];

fn main() {
    let manifest_dir = std::env::var("CARGO_MANIFEST_DIR")
        .unwrap_or_else(|error| fail(&format!("manifest dir is missing: {error}")));
    let pack = Path::new(&manifest_dir).join("pack");
    println!("cargo:rerun-if-changed={}", display(&pack));
    let mut files = Vec::new();
    for kind in KINDS {
        collect(&pack, &pack.join(kind), kind, &mut files);
    }
    files.sort();
    let out_dir = std::env::var("OUT_DIR")
        .unwrap_or_else(|error| fail(&format!("out dir is missing: {error}")));
    let generated = Path::new(&out_dir).join("pack_manifest.rs");
    fs::write(&generated, render(&files))
        .unwrap_or_else(|error| fail(&format!("cannot write the pack manifest: {error}")));
}

fn collect(pack: &Path, dir: &Path, kind: &str, files: &mut Vec<(String, String)>) {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(_) => return,
    };
    let extension = if kind == "agents" { "md" } else { "toml" };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect(pack, &path, kind, files);
            continue;
        }
        if path.extension().and_then(|ext| ext.to_str()) != Some(extension) {
            continue;
        }
        let relative = match path.strip_prefix(pack) {
            Ok(relative) => relative,
            Err(_) => continue,
        };
        let text = match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) => fail(&format!("cannot read {}: {error}", display(&path))),
        };
        files.push((manifest_path(relative), text));
    }
}

fn manifest_path(relative: &Path) -> String {
    relative
        .components()
        .map(|component| component.as_os_str().to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join("/")
}

fn render(files: &[(String, String)]) -> String {
    let mut out = String::from("// 构建脚本生成的嵌入清单：包目录是唯一事实源，本文件不改手。\n");
    out.push_str("static PACK_MANIFEST: &[(&str, &str)] = &[\n");
    for (path, _) in files {
        out.push_str("    (");
        out.push_str(&quoted(path));
        out.push_str(", include_str!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/pack/\", ");
        out.push_str(&quoted(path));
        out.push_str("))),\n");
    }
    out.push_str("];\n");
    out
}

fn quoted(raw: &str) -> String {
    let mut out = String::from("\"");
    for ch in raw.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            _ => out.push(ch),
        }
    }
    out.push('"');
    out
}

fn display(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

#[allow(
    clippy::print_stderr,
    reason = "构建脚本的失败消息只能经标准错误呈现：此刻应用进程尚不存在，日志出口未装配"
)]
fn fail(message: &str) -> ! {
    eprintln!("pack manifest generation failed: {message}");
    std::process::exit(101);
}
