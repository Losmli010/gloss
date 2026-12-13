//! 命令行（plumb）入口：语言规范引擎的唯一输入输出落点。三个子命令共用同一
//! 份编译期嵌入的规范包——审计子命令（check）逐行审计，一行进一行出，按输
//! 入行的身份回配，退出码只区分跑完与否，发现与否都是数据；用例子命令
//! （test）逐条运行规则自带用例，用例失败是包缺陷，退出非零让脚本可感知；
//! 指纹子命令（fingerprint）打印包指纹。退出码契约：零是跑完，六十四是用法
//! 错（旗标、档案号、输入行与外部区域的形态问题），二是内部错或嵌入包装载
//! 失败（装载链的类型化错误原样转述，带文件与字段）。输出经标准输出的显式
//! 锁写入，不取日志宏——本包零日志纪律在命令行侧同样成立；判例正文与选区
//! 内容不进任何错误消息，错误只带治理标识。

mod check;
mod fingerprint;
mod protocol;
mod runner;

use std::io;
use std::process::ExitCode;

use gloss_plumb::engine::Engine;
use gloss_plumb::pack::{self, CompiledPack};

pub enum Failure {
    Usage(String),
    Internal(String),
}

const USAGE: &str = "用法：plumb check --profile <档案号>  逐行审计（输入行进，发现行出）\n      plumb test                运行规则自带用例\n      plumb fingerprint         打印包指纹\n退出码：0 跑完（发现与否都是数据）；64 用法错；2 内部错或嵌入包损坏";

fn main() -> ExitCode {
    match run() {
        Ok(code) => ExitCode::from(code),
        Err(Failure::Usage(message)) => {
            report(USAGE);
            report(&message);
            ExitCode::from(64)
        }
        Err(Failure::Internal(message)) => {
            report(&message);
            ExitCode::from(2)
        }
    }
}

fn run() -> Result<u8, Failure> {
    let mut args = std::env::args().skip(1);
    let command = args.next();
    match command.as_deref() {
        Some("check") => {
            let (_, engine) = loaded()?;
            check::run(&mut args, &engine).map(|()| 0u8)
        }
        Some("test") => {
            let (_, engine) = loaded()?;
            runner::run(&engine)
        }
        Some("fingerprint") => {
            let (pack, _) = loaded()?;
            fingerprint::run(pack).map(|()| 0u8)
        }
        Some("--help") | Some("-h") | Some("help") => {
            report(USAGE);
            Ok(0)
        }
        _ => Err(Failure::Usage(match command {
            Some(name) => format!("未知子命令：{name}"),
            None => "缺少子命令".to_owned(),
        })),
    }
}

fn loaded() -> Result<(&'static CompiledPack, Engine<'static>), Failure> {
    let pack =
        pack::embedded().map_err(|error| Failure::Internal(format!("嵌入包装载失败：{error}")))?;
    let engine = Engine::new(pack.rules(), pack.profiles(), pack.sheets());
    Ok((pack, engine))
}

fn report(message: &str) {
    let mut stderr = io::stderr().lock();
    drop(io::Write::write_fmt(
        &mut stderr,
        format_args!("{message}\n"),
    ));
}
