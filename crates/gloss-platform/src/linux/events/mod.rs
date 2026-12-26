//! 平台事件线程：系统事件源的唯一宿主，以节拍循环抽干各源。
//!
//! 取材命令（通道2）与系统事件在同一线程顺序消费，天然串行无锁。本宿主没有
//! 可挂定时器的运行循环或消息泵，睡眠本身就是节拍：睡满节拍周期后调一次节拍
//! 抽干，返回退出即结束循环。命令抽干、事件源轮询与恐慌屏障全部来自事件线程
//! 骨架（event_thread），本模块只留节拍循环宿主；命令延迟上限与另两个平台
//! 同为一个节拍周期。

use std::thread;
use std::time::Duration;

use crossbeam_channel::Receiver;

use crate::event_thread::{TICK_MS, TickOutcome, tick};

pub use crate::event_thread::{EventSink, EventSource, EventSources, EventThread};

pub mod mouse;

#[allow(dead_code)]
pub(crate) fn run_loop<C, E, P, F>(
    commands: Receiver<C>,
    sink: EventSink<E, P>,
    on_command: F,
    sources: EventSources<P>,
) where
    F: FnMut(C, &EventSink<E, P>),
{
    let mut state = (commands, sink, on_command, sources);
    loop {
        thread::sleep(Duration::from_millis(u64::from(TICK_MS)));
        let (commands, sink, on_command, sources) = &mut state;
        if let TickOutcome::Exit = tick(commands, sink, on_command, sources) {
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::run_loop;
    use crate::event_thread::test_support::{
        Harness, TestCommand, channel_source, echo, no_sources, panic_on_zero_command,
        panicking_then_self_healing_source,
    };

    #[test]
    fn loop_commands_are_consumed_in_order_then_thread_exits() {
        let (harness, plat_rx, thread) = Harness::spawn(run_loop, echo, no_sources());
        drop(plat_rx);

        for i in 0..16 {
            harness.cmd_tx.send(TestCommand(i)).unwrap();
        }
        for i in 0..16 {
            assert_eq!(
                harness.ev_rx.recv().unwrap().0,
                i,
                "commands must be consumed in order"
            );
        }
        drop(harness.cmd_tx);
        thread.join();
        assert!(harness.ev_rx.try_recv().is_err(), "no events after exit");
    }

    #[test]
    fn loop_late_commands_are_still_consumed() {
        let (harness, plat_rx, thread) = Harness::spawn(run_loop, echo, no_sources());
        drop(plat_rx);

        harness.cmd_tx.send(TestCommand(1)).unwrap();
        assert_eq!(harness.ev_rx.recv().unwrap().0, 1);

        std::thread::sleep(Duration::from_millis(60));
        harness.cmd_tx.send(TestCommand(2)).unwrap();
        assert_eq!(harness.ev_rx.recv().unwrap().0, 2);

        harness.shutdown(thread);
    }

    #[test]
    fn loop_sources_are_polled_and_forwarded() {
        let (src_tx, sources) = channel_source();
        let (harness, plat_rx, thread) = Harness::spawn(run_loop, echo, sources);
        src_tx.send(()).unwrap();
        src_tx.send(()).unwrap();
        assert_eq!(plat_rx.recv().unwrap(), ());
        assert_eq!(plat_rx.recv().unwrap(), ());

        harness.cmd_tx.send(TestCommand(7)).unwrap();
        assert_eq!(harness.ev_rx.recv().unwrap().0, 7);

        harness.shutdown(thread);
    }

    #[test]
    fn loop_panicking_handler_does_not_kill_thread() {
        let (harness, plat_rx, thread) =
            Harness::spawn(run_loop, panic_on_zero_command, no_sources());
        drop(plat_rx);
        harness.cmd_tx.send(TestCommand(0)).unwrap();
        harness.cmd_tx.send(TestCommand(1)).unwrap();
        assert_eq!(
            harness.ev_rx.recv().unwrap().0,
            1,
            "thread must survive the panic"
        );
        harness.shutdown(thread);
    }

    #[test]
    fn loop_panicking_source_does_not_kill_thread() {
        let (ok_tx, sources) = panicking_then_self_healing_source();
        let (harness, plat_rx, thread) = Harness::spawn(run_loop, echo, sources);
        std::thread::sleep(Duration::from_millis(60));
        ok_tx.send(()).unwrap();
        assert_eq!(
            plat_rx.recv().unwrap(),
            (),
            "source must recover after panic"
        );

        harness.shutdown(thread);
    }
}
