//! 状态机的状态词汇表：稳定态、浮层视图、失败语义、在途探测的载荷类型，
//! 以及代数与探测编号两个私有铸造的编号类型。决策逻辑归状态机本体与策略
//! 模块，这里只有数据形状。

use tokio_util::sync::CancellationToken;

use gloss_core::engine::RepairPhase;
use gloss_core::guard::SensitiveKind;
use gloss_core::model::GlossError;
use gloss_core::task::{TaskInput, TaskKind, TaskOptions, TaskOutcome};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorAction {
    Retry,
    OpenSettings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AppState {
    #[default]
    Idle,
    PendingConfirm,
    Translating,
    Show,
    Error,
}

#[derive(Debug, Clone, PartialEq)]
pub enum OverlayView {
    Pending {
        input: TaskInput,
        options: TaskOptions,
    },
    Streaming {
        source: String,
        raw: String,
        classified: Option<TaskKind>,
        repairing: Option<RepairPhase>,
    },
    Outcome {
        source: String,
        outcome: TaskOutcome,
    },
    Failed {
        cause: FailureCause,
        action: Option<ErrorAction>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub enum FailureCause {
    Task(GlossError),
    TransportChannel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Generation(u64);

impl Generation {
    pub(super) const fn first() -> Self {
        Self(0)
    }

    pub const fn wire(self) -> u64 {
        self.0
    }

    pub fn from_wire(raw: u64) -> Self {
        Self(raw)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProbeId(u64);

impl ProbeId {
    pub(super) fn mint(counter: u64) -> Self {
        Self(counter)
    }

    pub(super) fn promote(self) -> Generation {
        Generation(self.0)
    }

    pub const fn wire(self) -> u64 {
        self.0
    }

    pub fn from_wire(raw: u64) -> Self {
        Self(raw)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputOutcome {
    Pending,
    Blocked(SensitiveKind),
    Ignored,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FailureOutcome {
    Shown,
    SilentlyDropped,
    Ignored,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RunRequest {
    pub generation: Generation,
    pub input: TaskInput,
    pub options: TaskOptions,
    pub cancel: CancellationToken,
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct PendingOptions(pub(super) TaskOptions);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProbeSource {
    Selection,
    PasteboardImage,
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct ProbeTask {
    pub(super) id: ProbeId,
    pub(super) pending: PendingOptions,
    pub(super) source: ProbeSource,
}
