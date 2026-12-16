//! 第一层（L1）集成测试：任务状态机的动作序列穷举与不变量判据。动作词汇
//! 14 个由驱动器翻译成对状态机（TaskStateMachine）的真实调用；广度优先按
//! 状态键去重全枚举到深度 8，陈旧代与陈旧探测编号以扰动显式施加。判据只
//! 读公共观察面（状态、浮层视图、代数、探测编号、随行图像、令牌取消旗标
//! 与重试出口），不读实现内部字段。

use std::collections::HashMap;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use gloss_app::channel::AcquireCommand;
use gloss_app::machine::{
    AppState, ErrorAction, FailureCause, FailureOutcome, Generation, InputOutcome, OverlayView,
    ProbeId, ProbeSource, RunRequest, TaskStateMachine,
};
use gloss_core::config::Config;
use gloss_core::guard::SceneFacts;
use gloss_core::model::{GlossError, Locale};
use gloss_core::task::{OutcomeStructured, TaskInput, TaskKind, TaskOutcome};
use tokio_util::sync::CancellationToken;

const DEPTH: usize = 8;
const DEGRADED_DEPTH: usize = 6;
const STATE_LIMIT: usize = 1_000_000;
const SECONDS_LIMIT: u64 = 180;
const WALK_DEPTH: usize = 20;
const WALK_SEED: u64 = 0x5EED_2026_1204_0001;
const DELTA: &str = "δ";
const SOURCE_TEXT: &str = "正文";
const PNG: &[u8] = b"png-bytes";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stale {
    Before,
    Current,
    After,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ProbeError {
    Silent,
    Card,
    Retryable,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Action {
    Probe(ProbeSource),
    Commit { stale: bool },
    CommitFailed { stale: bool, error: ProbeError },
    Confirm,
    ConfirmAgain,
    Chunk { stale: Stale },
    Classified { stale: Stale },
    Repairing { stale: Stale },
    Done { stale: Stale, degraded: bool },
    Failed { stale: Stale, retryable: bool },
    CachedSettle { degraded: bool },
    Hide,
    Retry,
    FailTransport { stale: Stale },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum StepOutcome {
    Nothing,
    Minted,
    Bool(bool),
    Input(InputOutcome),
    Failure(FailureOutcome),
    Dispatched,
    NoDispatch,
}

#[derive(Default)]
struct Books {
    last_issued: u64,
    probe_source: Option<ProbeSource>,
    tokens: Vec<(CancellationToken, bool)>,
    last_handout: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum CauseKey {
    EngineNetwork,
    SelectionUnavailable,
    SelectionEmpty,
    AccessibilityDenied,
    ImageTooLarge,
    Transport,
    Other,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum ViewKey {
    None,
    Pending {
        image: bool,
    },
    Streaming {
        source_empty: bool,
        raw: String,
        classified: bool,
        repairing: Option<gloss_core::engine::RepairPhase>,
    },
    Outcome {
        source_empty: bool,
        degraded: bool,
    },
    Failed {
        cause: CauseKey,
        action: Option<u8>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct StateKey {
    issued: u64,
    generation: u64,
    probe: Option<u64>,
    probe_image: Option<bool>,
    view: ViewKey,
    image: bool,
    request: bool,
    live: usize,
}

struct Obs {
    state: AppState,
    view: Option<OverlayView>,
    generation: u64,
    live: usize,
    issued: u64,
    last_handout: Option<String>,
    retry_yield: bool,
    retry_input: Option<String>,
}

struct Node {
    parent: Option<usize>,
    action: Option<Action>,
    depth: usize,
    obs: Obs,
}

struct Edge {
    from: usize,
    to: usize,
    action: Action,
    id: u64,
    outcome: StepOutcome,
}

struct World {
    nodes: Vec<Node>,
    edges: Vec<Edge>,
    stop_loss: bool,
}

struct Step<'a> {
    pre: &'a Obs,
    post: &'a Obs,
    action: &'a Action,
    outcome: StepOutcome,
    id: u64,
    same: bool,
}

type Verdict = Result<(), String>;

fn source_text(input: &TaskInput) -> String {
    match input {
        TaskInput::Text { text } => text.clone(),
        TaskInput::Image { .. } => String::new(),
    }
}

fn text_input() -> TaskInput {
    TaskInput::Text {
        text: SOURCE_TEXT.to_owned(),
    }
}

fn image_input() -> TaskInput {
    TaskInput::Image {
        png: Arc::from(PNG),
    }
}

fn outcome_of(degraded: bool) -> TaskOutcome {
    if degraded {
        TaskOutcome {
            kind: TaskKind::ExplainCode,
            note: String::new(),
            structured: OutcomeStructured::Code {
                examples: Vec::new(),
                code_language: None,
            },
            degraded: true,
            lang_violations: Vec::new(),
        }
    } else {
        TaskOutcome {
            kind: TaskKind::TranslateWord,
            note: "产物".into(),
            structured: OutcomeStructured::Plain {
                examples: Vec::new(),
            },
            degraded: false,
            lang_violations: Vec::new(),
        }
    }
}

fn error_of(error: ProbeError) -> GlossError {
    match error {
        ProbeError::Silent => GlossError::SelectionEmpty,
        ProbeError::Card => GlossError::AccessibilityDenied,
        ProbeError::Retryable => GlossError::EngineNetwork,
    }
}

fn commit_input(books: &Books) -> TaskInput {
    match books.probe_source {
        Some(ProbeSource::PasteboardImage) => image_input(),
        _ => text_input(),
    }
}

fn resolve_probe_id(machine: &TaskStateMachine, books: &Books, stale: bool) -> u64 {
    let default = machine
        .probe_id()
        .map(ProbeId::wire)
        .unwrap_or(books.last_issued);
    if stale { default - 1 } else { default }
}

fn resolve_generation(machine: &TaskStateMachine, stale: Stale) -> Generation {
    let wire = machine.generation().wire();
    match stale {
        Stale::Before => Generation::from_wire(wire - 1),
        Stale::Current => Generation::from_wire(wire),
        Stale::After => Generation::from_wire(wire + 1),
    }
}

fn probe_action_id(machine: &TaskStateMachine, books: &Books, action: &Action) -> u64 {
    match action {
        Action::Commit { stale } | Action::CommitFailed { stale, .. } => {
            resolve_probe_id(machine, books, *stale)
        }
        _ => 0,
    }
}

fn command_generation(command: &AcquireCommand) -> u64 {
    match command {
        AcquireCommand::AcquireText { generation }
        | AcquireCommand::AcquireClipboardImage { generation } => *generation,
    }
}

fn command_source(command: &AcquireCommand) -> ProbeSource {
    match command {
        AcquireCommand::AcquireText { .. } => ProbeSource::Selection,
        AcquireCommand::AcquireClipboardImage { .. } => ProbeSource::PasteboardImage,
    }
}

fn live_tokens(books: &Books) -> usize {
    books
        .tokens
        .iter()
        .filter(|(token, settled)| !*settled && !token.is_cancelled())
        .count()
}

fn mark_settled(books: &mut Books) {
    if let Some(slot) = books
        .tokens
        .iter_mut()
        .rev()
        .find(|(token, settled)| !*settled && !token.is_cancelled())
    {
        slot.1 = true;
    }
}

fn record_handout(books: &mut Books, request: &RunRequest) {
    books.tokens.push((request.cancel.clone(), false));
    books.last_handout = Some(source_text(&request.input));
}

fn apply_probe(
    machine: &mut TaskStateMachine,
    books: &mut Books,
    source: ProbeSource,
) -> StepOutcome {
    let command = machine.begin_probe(
        source,
        &Config::default(),
        Locale::Zh,
        &SceneFacts::default(),
    );
    match command {
        Some(command) => {
            books.last_issued = command_generation(&command);
            books.probe_source = Some(command_source(&command));
            StepOutcome::Minted
        }
        None => StepOutcome::Nothing,
    }
}

fn apply_commit(machine: &mut TaskStateMachine, books: &mut Books, stale: bool) -> StepOutcome {
    let id = resolve_probe_id(machine, books, stale);
    StepOutcome::Input(machine.commit_probe(ProbeId::from_wire(id), commit_input(books)))
}

fn apply_commit_failed(
    machine: &mut TaskStateMachine,
    books: &mut Books,
    stale: bool,
    error: ProbeError,
) -> StepOutcome {
    let id = resolve_probe_id(machine, books, stale);
    StepOutcome::Failure(machine.commit_probe_failed(ProbeId::from_wire(id), &error_of(error)))
}

fn apply_confirm(machine: &mut TaskStateMachine, books: &mut Books) -> StepOutcome {
    match machine.confirm_pending() {
        Some(request) => {
            record_handout(books, &request);
            StepOutcome::Dispatched
        }
        None => StepOutcome::NoDispatch,
    }
}

fn apply_retry(machine: &mut TaskStateMachine, books: &mut Books) -> StepOutcome {
    match machine.retry() {
        Some(request) => {
            record_handout(books, &request);
            StepOutcome::Dispatched
        }
        None => StepOutcome::NoDispatch,
    }
}

fn apply_done(
    machine: &mut TaskStateMachine,
    books: &mut Books,
    generation: Generation,
    degraded: bool,
) -> StepOutcome {
    let accepted = machine.accept_done(generation, outcome_of(degraded));
    if accepted {
        mark_settled(books);
    }
    StepOutcome::Bool(accepted)
}

fn apply_failed(
    machine: &mut TaskStateMachine,
    books: &mut Books,
    generation: Generation,
    retryable: bool,
) -> StepOutcome {
    let error = if retryable {
        GlossError::EngineNetwork
    } else {
        GlossError::SelectionUnavailable
    };
    let outcome = machine.accept_failed(generation, &error);
    if outcome == FailureOutcome::Shown {
        mark_settled(books);
    }
    StepOutcome::Failure(outcome)
}

fn apply_fail_transport(
    machine: &mut TaskStateMachine,
    books: &mut Books,
    generation: Generation,
) -> StepOutcome {
    machine.fail_transport(generation);
    if matches!(
        machine.overlay_view(),
        Some(OverlayView::Failed {
            cause: FailureCause::TransportChannel,
            ..
        })
    ) {
        mark_settled(books);
    }
    StepOutcome::Nothing
}

fn apply(machine: &mut TaskStateMachine, books: &mut Books, action: &Action) -> StepOutcome {
    match action {
        Action::Probe(source) => apply_probe(machine, books, *source),
        Action::Commit { stale } => apply_commit(machine, books, *stale),
        Action::CommitFailed { stale, error } => {
            apply_commit_failed(machine, books, *stale, *error)
        }
        Action::Confirm | Action::ConfirmAgain => apply_confirm(machine, books),
        Action::Retry => apply_retry(machine, books),
        Action::Chunk { stale } => StepOutcome::Bool(
            machine.accept_chunk(resolve_generation(machine, *stale), DELTA.to_owned()),
        ),
        Action::Classified { stale } => StepOutcome::Bool(
            machine.accept_classified(resolve_generation(machine, *stale), TaskKind::TranslateWord),
        ),
        Action::Repairing { stale } => {
            StepOutcome::Bool(machine.accept_repairing(resolve_generation(machine, *stale)))
        }
        Action::Done { stale, degraded } => apply_done(
            machine,
            books,
            resolve_generation(machine, *stale),
            *degraded,
        ),
        Action::Failed { stale, retryable } => apply_failed(
            machine,
            books,
            resolve_generation(machine, *stale),
            *retryable,
        ),
        Action::CachedSettle { degraded } => {
            StepOutcome::Bool(machine.settle_cached(outcome_of(*degraded)))
        }
        Action::Hide => {
            machine.hide_overlay();
            StepOutcome::Nothing
        }
        Action::FailTransport { stale } => {
            apply_fail_transport(machine, books, resolve_generation(machine, *stale))
        }
    }
}

fn stale_variants(generation: u64) -> Vec<Stale> {
    let mut variants = vec![Stale::Current, Stale::After];
    if generation >= 1 {
        variants.insert(0, Stale::Before);
    }
    variants
}

fn candidate_actions(machine: &TaskStateMachine, books: &Books) -> Vec<Action> {
    let mut actions = vec![
        Action::Probe(ProbeSource::Selection),
        Action::Probe(ProbeSource::PasteboardImage),
    ];
    let default = machine
        .probe_id()
        .map(ProbeId::wire)
        .unwrap_or(books.last_issued);
    push_probe_actions(&mut actions, default);
    actions.push(Action::Confirm);
    actions.push(Action::ConfirmAgain);
    let generation = machine.generation().wire();
    for stale in stale_variants(generation) {
        actions.push(Action::Chunk { stale });
        actions.push(Action::Classified { stale });
        actions.push(Action::Repairing { stale });
    }
    for stale in stale_variants(generation) {
        for degraded in [false, true] {
            actions.push(Action::Done { stale, degraded });
        }
        for retryable in [false, true] {
            actions.push(Action::Failed { stale, retryable });
        }
    }
    actions.push(Action::CachedSettle { degraded: false });
    actions.push(Action::CachedSettle { degraded: true });
    actions.push(Action::Hide);
    actions.push(Action::Retry);
    for stale in stale_variants(generation) {
        actions.push(Action::FailTransport { stale });
    }
    actions
}

fn push_probe_actions(actions: &mut Vec<Action>, default: u64) {
    if default < 1 {
        return;
    }
    actions.push(Action::Commit { stale: false });
    actions.push(Action::CommitFailed {
        stale: false,
        error: ProbeError::Silent,
    });
    actions.push(Action::CommitFailed {
        stale: false,
        error: ProbeError::Card,
    });
    actions.push(Action::CommitFailed {
        stale: false,
        error: ProbeError::Retryable,
    });
    if default >= 2 {
        actions.push(Action::Commit { stale: true });
        actions.push(Action::CommitFailed {
            stale: true,
            error: ProbeError::Silent,
        });
        actions.push(Action::CommitFailed {
            stale: true,
            error: ProbeError::Retryable,
        });
    }
}

fn drive(sequence: &[Action]) -> (TaskStateMachine, Books) {
    let mut machine = TaskStateMachine::new();
    let mut books = Books::default();
    for action in sequence {
        let _outcome = apply(&mut machine, &mut books, action);
        if machine.probe_id().is_none() {
            books.probe_source = None;
        }
    }
    (machine, books)
}

fn replay(nodes: &[Node], at: usize) -> (TaskStateMachine, Books) {
    let mut chain: Vec<Action> = Vec::new();
    let mut cursor = at;
    while let Some(node) = nodes.get(cursor) {
        match (node.parent, &node.action) {
            (Some(parent), Some(action)) => {
                chain.push(action.clone());
                cursor = parent;
            }
            _ => break,
        }
    }
    chain.reverse();
    drive(&chain)
}

fn cause_key(cause: &FailureCause) -> CauseKey {
    match cause {
        FailureCause::Task(GlossError::EngineNetwork) => CauseKey::EngineNetwork,
        FailureCause::Task(GlossError::SelectionUnavailable) => CauseKey::SelectionUnavailable,
        FailureCause::Task(GlossError::SelectionEmpty) => CauseKey::SelectionEmpty,
        FailureCause::Task(GlossError::AccessibilityDenied) => CauseKey::AccessibilityDenied,
        FailureCause::Task(GlossError::ImageTooLarge) => CauseKey::ImageTooLarge,
        FailureCause::TransportChannel => CauseKey::Transport,
        _ => CauseKey::Other,
    }
}

fn action_key(action: Option<ErrorAction>) -> Option<u8> {
    match action {
        None => None,
        Some(ErrorAction::Retry) => Some(0),
        Some(ErrorAction::OpenSettings) => Some(1),
    }
}

fn request_held(view: &Option<OverlayView>) -> bool {
    match view {
        Some(OverlayView::Failed {
            action: Some(ErrorAction::Retry),
            ..
        }) => true,
        Some(OverlayView::Outcome { outcome, .. }) => outcome.degraded,
        _ => false,
    }
}

fn view_key(view: &Option<OverlayView>) -> ViewKey {
    match view {
        None => ViewKey::None,
        Some(OverlayView::Pending { input, .. }) => ViewKey::Pending {
            image: matches!(input, TaskInput::Image { .. }),
        },
        Some(OverlayView::Streaming {
            source,
            raw,
            classified,
            repairing,
        }) => ViewKey::Streaming {
            source_empty: source.is_empty(),
            raw: raw.clone(),
            classified: classified.is_some(),
            repairing: *repairing,
        },
        Some(OverlayView::Outcome { source, outcome }) => ViewKey::Outcome {
            source_empty: source.is_empty(),
            degraded: outcome.degraded,
        },
        Some(OverlayView::Failed { cause, action }) => ViewKey::Failed {
            cause: cause_key(cause),
            action: action_key(*action),
        },
    }
}

fn key_of(machine: &TaskStateMachine, books: &Books) -> StateKey {
    let view = machine.overlay_view().cloned();
    StateKey {
        issued: books.last_issued,
        generation: machine.generation().wire(),
        probe: machine.probe_id().map(ProbeId::wire),
        probe_image: books
            .probe_source
            .map(|source| source == ProbeSource::PasteboardImage),
        view: view_key(&view),
        image: machine.attached_image().is_some(),
        request: request_held(&view),
        live: live_tokens(books),
    }
}

fn capture(machine: &mut TaskStateMachine, books: &Books) -> Obs {
    let mut obs = Obs {
        state: machine.state(),
        view: machine.overlay_view().cloned(),
        generation: machine.generation().wire(),
        live: live_tokens(books),
        issued: books.last_issued,
        last_handout: books.last_handout.clone(),
        retry_yield: false,
        retry_input: None,
    };
    if let Some(request) = machine.retry() {
        obs.retry_yield = true;
        obs.retry_input = Some(source_text(&request.input));
    }
    obs
}

#[allow(clippy::indexing_slicing)]
fn explore(depth: usize) -> World {
    let started = Instant::now();
    let (mut machine, books) = (TaskStateMachine::new(), Books::default());
    let root_key = key_of(&machine, &books);
    let root_obs = capture(&mut machine, &books);
    let mut world = World {
        nodes: vec![Node {
            parent: None,
            action: None,
            depth: 0,
            obs: root_obs,
        }],
        edges: Vec::new(),
        stop_loss: false,
    };
    let mut index: HashMap<StateKey, usize> = HashMap::new();
    index.insert(root_key, 0);
    let mut cursor = 0;
    while cursor < world.nodes.len() && !world.stop_loss {
        if world.nodes[cursor].depth >= depth {
            cursor += 1;
            continue;
        }
        expand(&mut world, &mut index, cursor);
        if world.nodes.len() > STATE_LIMIT || started.elapsed() > Duration::from_secs(SECONDS_LIMIT)
        {
            world.stop_loss = true;
        }
        cursor += 1;
    }
    world
}

#[allow(clippy::indexing_slicing)]
fn expand(world: &mut World, index: &mut HashMap<StateKey, usize>, from: usize) {
    let depth = world.nodes[from].depth + 1;
    let (anchor, anchor_books) = replay(&world.nodes, from);
    for action in candidate_actions(&anchor, &anchor_books) {
        let (mut machine, mut books) = replay(&world.nodes, from);
        let id = probe_action_id(&machine, &books, &action);
        let outcome = apply(&mut machine, &mut books, &action);
        if machine.probe_id().is_none() {
            books.probe_source = None;
        }
        let key = key_of(&machine, &books);
        let to = match index.get(&key) {
            Some(&found) => found,
            None => {
                let obs = capture(&mut machine, &books);
                let at = world.nodes.len();
                world.nodes.push(Node {
                    parent: Some(from),
                    action: Some(action.clone()),
                    depth,
                    obs,
                });
                index.insert(key, at);
                at
            }
        };
        world.edges.push(Edge {
            from,
            to,
            action,
            id,
            outcome,
        });
    }
}

fn world() -> &'static World {
    static WORLD: OnceLock<World> = OnceLock::new();
    WORLD.get_or_init(|| {
        let mut world = explore(DEPTH);
        if world.stop_loss {
            world = explore(DEGRADED_DEPTH);
        }
        world
    })
}

impl World {
    #[allow(clippy::indexing_slicing)]
    fn step<'a>(&'a self, edge: &'a Edge) -> Step<'a> {
        Step {
            pre: &self.nodes[edge.from].obs,
            post: &self.nodes[edge.to].obs,
            action: &edge.action,
            outcome: edge.outcome,
            id: edge.id,
            same: edge.from == edge.to,
        }
    }

    fn chain(&self, from: usize, extra: Option<&Action>) -> Vec<Action> {
        let mut chain: Vec<Action> = Vec::new();
        let mut cursor = from;
        while let Some(node) = self.nodes.get(cursor) {
            match (node.parent, &node.action) {
                (Some(parent), Some(action)) => {
                    chain.push(action.clone());
                    cursor = parent;
                }
                _ => break,
            }
        }
        chain.reverse();
        if let Some(action) = extra {
            chain.push(action.clone());
        }
        chain
    }
}

fn stale_call(action: &Action) -> bool {
    match action {
        Action::Commit { stale } | Action::CommitFailed { stale, .. } => *stale,
        Action::Chunk { stale }
        | Action::Classified { stale }
        | Action::Repairing { stale }
        | Action::Done { stale, .. }
        | Action::Failed { stale, .. }
        | Action::FailTransport { stale } => !matches!(stale, Stale::Current),
        _ => false,
    }
}

fn stale_call_refused(action: &Action, outcome: StepOutcome) -> bool {
    match action {
        Action::Chunk { .. }
        | Action::Classified { .. }
        | Action::Repairing { .. }
        | Action::Done { .. } => outcome == StepOutcome::Bool(false),
        Action::Failed { .. } => outcome == StepOutcome::Failure(FailureOutcome::Ignored),
        Action::Commit { .. } => outcome == StepOutcome::Input(InputOutcome::Ignored),
        Action::CommitFailed { .. } => outcome == StepOutcome::Failure(FailureOutcome::Ignored),
        Action::FailTransport { .. } => true,
        _ => false,
    }
}

fn settled_view(view: &Option<OverlayView>) -> bool {
    matches!(
        view,
        Some(OverlayView::Outcome { .. }) | Some(OverlayView::Failed { .. })
    )
}

fn judge_generation(step: &Step) -> Verdict {
    if let Action::Commit { .. } = step.action
        && step.outcome == StepOutcome::Input(InputOutcome::Pending)
    {
        if step.post.generation != step.id {
            return Err(format!(
                "the landed commit of probe {} left the generation at {}",
                step.id, step.post.generation
            ));
        }
        if step.post.generation <= step.pre.generation {
            return Err(format!(
                "the commit did not strictly advance the generation: {} to {}",
                step.pre.generation, step.post.generation
            ));
        }
        return Ok(());
    }
    if step.post.generation != step.pre.generation {
        return Err(format!(
            "the generation moved from {} to {} without a landed commit",
            step.pre.generation, step.post.generation
        ));
    }
    if matches!(step.action, Action::Probe(_))
        && step.outcome == StepOutcome::Minted
        && step.post.issued != step.pre.issued + 1
    {
        return Err("a minted probe id reused or skipped a number".to_string());
    }
    Ok(())
}

fn judge_isolation(step: &Step) -> Verdict {
    if !stale_call(step.action) {
        return Ok(());
    }
    if !step.same {
        return Err(format!(
            "a stale call moved the projection: {:?} to {:?}",
            step.pre.state, step.post.state
        ));
    }
    if !stale_call_refused(step.action, step.outcome) {
        return Err("a stale call reported acceptance".to_string());
    }
    Ok(())
}

fn judge_absorption(step: &Step) -> Verdict {
    if !settled_view(&step.pre.view) {
        return Ok(());
    }
    let current = matches!(
        step.action,
        Action::Chunk {
            stale: Stale::Current
        } | Action::Classified {
            stale: Stale::Current
        } | Action::Repairing {
            stale: Stale::Current
        } | Action::Done {
            stale: Stale::Current,
            ..
        } | Action::Failed {
            stale: Stale::Current,
            ..
        }
    );
    if !current {
        return Ok(());
    }
    let absorbed = match step.outcome {
        StepOutcome::Bool(accepted) => !accepted,
        StepOutcome::Failure(FailureOutcome::Ignored) => true,
        _ => false,
    };
    if !absorbed {
        return Err("a settled generation accepted a further product".to_string());
    }
    if !step.same {
        return Err("an absorbed call still moved the projection".to_string());
    }
    Ok(())
}

fn judge_retry_pairing(obs: &Obs) -> Verdict {
    match &obs.view {
        Some(OverlayView::Failed {
            action: Some(ErrorAction::Retry),
            ..
        }) => {
            if !obs.retry_yield {
                return Err("the retry card lost its request: retry() returned None".to_string());
            }
            if obs.retry_input.as_deref() != obs.last_handout.as_deref() {
                return Err(
                    "the retry card is bound to another request than the last dispatch".to_string(),
                );
            }
        }
        Some(OverlayView::Failed { action: None, .. }) => {
            if obs.retry_yield {
                return Err("a card without a retry exit still handed out a request".to_string());
            }
        }
        Some(OverlayView::Outcome { source, outcome }) if outcome.degraded => {
            if !obs.retry_yield {
                return Err("the degraded outcome lost its request copy".to_string());
            }
            if obs.retry_input.as_deref() != Some(source.as_str()) {
                return Err("the degraded outcome's retry is bound to another input".to_string());
            }
        }
        _ => {}
    }
    Ok(())
}

fn judge_token_hygiene(step: &Step) -> Verdict {
    if step.post.live > 1 {
        return Err(format!(
            "{} in-flight tokens survived one step",
            step.post.live
        ));
    }
    let superseding = matches!(step.action, Action::Hide)
        || matches!(step.action, Action::Commit { .. })
            && step.outcome == StepOutcome::Input(InputOutcome::Pending);
    if superseding && step.pre.state == AppState::Translating && step.post.live != 0 {
        return Err(
            "leaving Translating by hide or commit kept an in-flight token alive".to_string(),
        );
    }
    Ok(())
}

fn judge_visibility(step: &Step) -> Verdict {
    if matches!(step.pre.state, AppState::Show | AppState::Error)
        && step.post.state == AppState::Idle
        && !matches!(step.action, Action::Hide)
    {
        return Err("Show/Error fell back to Idle without hide".to_string());
    }
    Ok(())
}

fn judge_everything(step: &Step) -> Verdict {
    judge_generation(step)?;
    judge_isolation(step)?;
    judge_absorption(step)?;
    judge_retry_pairing(step.post)?;
    judge_token_hygiene(step)?;
    judge_visibility(step)?;
    Ok(())
}

fn action_source(action: &Action) -> String {
    match action {
        Action::Probe(source) => format!("Action::Probe(ProbeSource::{source:?})"),
        Action::Commit { stale } => format!("Action::Commit {{ stale: {stale} }}"),
        Action::CommitFailed { stale, error } => {
            format!("Action::CommitFailed {{ stale: {stale}, error: ProbeError::{error:?} }}")
        }
        Action::Confirm => "Action::Confirm".to_string(),
        Action::ConfirmAgain => "Action::ConfirmAgain".to_string(),
        Action::Chunk { stale } => format!("Action::Chunk {{ stale: Stale::{stale:?} }}"),
        Action::Classified { stale } => {
            format!("Action::Classified {{ stale: Stale::{stale:?} }}")
        }
        Action::Repairing { stale } => {
            format!("Action::Repairing {{ stale: Stale::{stale:?} }}")
        }
        Action::Done { stale, degraded } => {
            format!("Action::Done {{ stale: Stale::{stale:?}, degraded: {degraded} }}")
        }
        Action::Failed { stale, retryable } => {
            format!("Action::Failed {{ stale: Stale::{stale:?}, retryable: {retryable} }}")
        }
        Action::CachedSettle { degraded } => {
            format!("Action::CachedSettle {{ degraded: {degraded} }}")
        }
        Action::Hide => "Action::Hide".to_string(),
        Action::Retry => "Action::Retry".to_string(),
        Action::FailTransport { stale } => {
            format!("Action::FailTransport {{ stale: Stale::{stale:?} }}")
        }
    }
}

#[allow(clippy::panic, clippy::print_stdout)]
fn reject(sequence: &[Action], message: &str) {
    println!("invariant violated: {message}");
    println!("replay:");
    println!("    let mut machine = TaskStateMachine::new();");
    println!("    let mut books = Books::default();");
    for action in sequence {
        println!(
            "    drive(&mut machine, &mut books, {});",
            action_source(action)
        );
    }
    panic!("{message}");
}

#[allow(clippy::print_stdout)]
fn summarize(world: &World, name: &str) {
    println!(
        "{name}: {} states, {} transitions, stop_loss={}",
        world.nodes.len(),
        world.edges.len(),
        world.stop_loss
    );
}

#[allow(clippy::indexing_slicing)]
fn walk_sequence() -> Vec<Action> {
    let (mut machine, mut books) = (TaskStateMachine::new(), Books::default());
    let mut sequence = Vec::new();
    let mut seed = WALK_SEED;
    for _ in 0..WALK_DEPTH {
        let options = candidate_actions(&machine, &books);
        seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let action = options[((seed >> 33) as usize) % options.len()].clone();
        let _outcome = apply(&mut machine, &mut books, &action);
        if machine.probe_id().is_none() {
            books.probe_source = None;
        }
        sequence.push(action);
    }
    sequence
}

#[allow(clippy::indexing_slicing)]
fn walk_step(sequence: &[Action], at: usize) -> (Obs, Obs, StepOutcome, u64, bool) {
    let (mut machine, books) = drive(&sequence[..at]);
    let pre_key = key_of(&machine, &books);
    let pre = capture(&mut machine, &books);
    let (mut machine, mut books) = drive(&sequence[..at]);
    let id = probe_action_id(&machine, &books, &sequence[at]);
    let outcome = apply(&mut machine, &mut books, &sequence[at]);
    if machine.probe_id().is_none() {
        books.probe_source = None;
    }
    let same = key_of(&machine, &books) == pre_key;
    let post = capture(&mut machine, &books);
    (pre, post, outcome, id, same)
}

#[test]
fn every_action_sequence_keeps_the_generation_monotonic() {
    let world = world();
    for edge in &world.edges {
        let step = world.step(edge);
        if let Err(message) = judge_generation(&step) {
            reject(&world.chain(edge.from, Some(&edge.action)), &message);
        }
    }
    summarize(world, "generation monotonic");
}

#[test]
fn stale_calls_leave_every_observable_untouched() {
    let world = world();
    for edge in &world.edges {
        let step = world.step(edge);
        if let Err(message) = judge_isolation(&step) {
            reject(&world.chain(edge.from, Some(&edge.action)), &message);
        }
    }
    summarize(world, "stale isolation");
}

#[test]
fn a_settled_generation_absorbs_every_further_product() {
    let world = world();
    for edge in &world.edges {
        let step = world.step(edge);
        if let Err(message) = judge_absorption(&step) {
            reject(&world.chain(edge.from, Some(&edge.action)), &message);
        }
    }
    summarize(world, "terminal absorption");
}

#[test]
fn retry_pairs_exactly_with_the_surviving_request() {
    let world = world();
    for (at, node) in world.nodes.iter().enumerate() {
        if let Err(message) = judge_retry_pairing(&node.obs) {
            reject(&world.chain(at, None), &message);
        }
    }
    summarize(world, "retry pairing");
}

#[test]
fn any_sequence_keeps_at_most_one_inflight_token_alive() {
    let world = world();
    for edge in &world.edges {
        let step = world.step(edge);
        if let Err(message) = judge_token_hygiene(&step) {
            reject(&world.chain(edge.from, Some(&edge.action)), &message);
        }
    }
    summarize(world, "token hygiene");
}

#[test]
fn show_and_error_cards_never_fall_back_to_idle_without_hide() {
    let world = world();
    for edge in &world.edges {
        let step = world.step(edge);
        if let Err(message) = judge_visibility(&step) {
            reject(&world.chain(edge.from, Some(&edge.action)), &message);
        }
    }
    summarize(world, "visibility monotonic");
}

#[test]
fn a_fixed_seed_walk_of_twenty_steps_stays_within_every_criterion() {
    let sequence = walk_sequence();
    for at in 0..sequence.len() {
        let (pre, post, outcome, id, same) = walk_step(&sequence, at);
        let step = Step {
            pre: &pre,
            post: &post,
            action: &sequence[at],
            outcome,
            id,
            same,
        };
        if let Err(message) = judge_everything(&step) {
            reject(&sequence[..=at], &message);
        }
    }
    println!(
        "fixed-seed walk: {} steps within every criterion",
        sequence.len()
    );
}
