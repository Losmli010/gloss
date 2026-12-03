# machine.rs 测试记录

> 按符号锚定（不写行号，防漂移）。改到相关测试时同步更新本文件。
> 测试代码禁止注释（AGENTS.md“注释纪律”节），测试的验收意图与辅助契约记录在此。

## 测试行为速览（BDD）

已统一迁往 docs/tests/bdd.md（git 追踪，以测试代码为唯一事实源）；本文件只留缘由与形态说明。

## 辅助

- plain_outcome / text_input：构造产物与输入的夹具助手。
- trigger(machine, config)：按出厂系统语言与“干净场景”触发一次，隐去
  `trigger` 那两个与用例无关的入参（Locale 与 `SceneFacts`），让各用例只
  显式表达自己关心什么。
- committed(outcome) / confirmed(request)：把提交段与确认段的返回收成人话
  （2026-10-27 起 `dispatched` 辅助随 `InputOutcome::Dispatch` 变体删除）——
  期望待确认卡却拿到别的变体时，断言失败信息直接打印那条 `InputOutcome`，
  不必再去猜“左右不是一个枚举”。
- commit_confirmed(...)：提交并确认一步到位的快捷链（覆盖大多数“合法产物
  照常下发”的用例前置）；专测确认语义的用例拆开走 `committed` +
  `confirmed`，好在中途断言待确认态。
- blocked_by_app()：一份“前台应用在拦截名单内”的场景事实。单独抽出来是
  因为它在多处用到（划词被场景闸门拦下的两条路径），且前台应用的身份字段
  必须和内建名单里真的有一条对得上——写错就把测试变成永远放行。

## 待确认卡家族（2026-10-27，发送前确认方案）

- `commit_lands_the_pending_card_and_confirm_dispatches_the_task`：三段式
  的主干钉子——提交落卡（无令牌、通道三零流量、视图持冻结输入）与确认
  下发（新令牌、回流式视图、代数不动）在一次往返里两头断言；尾部追加
  “已消费的卡拒收重复确认”。
- `confirm_pending_is_refused_outside_the_pending_card`：守卫用空白机器、
  流式中、产物卡上三种非待确认形态逐个证伪，不依赖单一路径。
- `a_new_commit_supersedes_the_pending_card_and_confirm_acts_on_the_current_card`：
  确认恒作用于屏上当前卡——守卫读视图而非按卡记身份，测试钉的正是这个
  事实源选择：新卡接管后确认下发的是新卡，同一张卡只可确认一次。

## 缓存命中免确认家族（2026-11-04）

- `a_cache_hit_settles_the_pending_card_straight_to_the_outcome`：缓存直落
  主干钉子——待确认卡被产物卡整卡替换（原文与缓存产物同卡）、无令牌无
  重试出口、代数不动、已定格的卡拒收第二次定格；状态直达 `Show`，确认
  环节整段缺席。
- `a_cached_degraded_hit_keeps_the_request_copy_for_retry`：语言降级产物
  与 `accept_done` 同口径——请求副本保留，重试原样重发并走普通下发路径
  （重发后的缓存回放归后台桥，不在本层断言）。
- `cached_settle_only_accepts_the_pending_card`：守卫形态钉子，兼钉实现
  红线——“先判形后 take”。曾版本直接 `take` 再判，把流式会话整卡吞掉
  导致后续 `accept_done` 失聪；此测试正是那条 bug 的回归钉。
- `a_cached_pasteboard_hit_settles_with_the_image_retained`：图像缓存命中
  同路直落——经位原文恒空串（“经”是图本身）、`attached_image` 以 Arc
  零拷贝随行进产物卡。

## fixed_kinds_arrive_classified_while_the_auto_sentinel_waits

- 2026-10-02 锁定 `classified` 初始化语义（T3 根因修复）：热键固定 kind
  创建流式视图时即 `Some(kind)`（曾恒写 None，热键代码解释全程按宋体
  渲染的衬线闪现根因）；划词走向 Auto 哨兵，创建时 `None`、
  `accept_classified` 到达后精化（采纳条件由
  `classified_kind_updates_the_streaming_chip_only_once_current` 另行
  锁定）。语言断言顺带覆盖 `code_lang` 的内容探测兜底（`fn main`→rust，
  无 hint）。

## code_language_prefers_the_hint_and_rides_into_the_outcome

- 2026-10-02 锁定语言通路的两级来源与随行语义：`InputHint::CodeLanguage`
  归一化后优先于内容探测（py→python），`accept_done` 把 `code_lang` 与
  source 一并携带进 Outcome——完成态角标沿用流式判定，不因正文到达重探。

## 降级产物与重试守卫（契约校验步骤 3 评审，2026-10-11）

- `a_degraded_done_keeps_the_request_and_retry_redispatches_it`：retry()
  有副作用（取走请求原件并转移状态），断言“请求副本被保留”不能先探测再
  取用——测试体里一次 `retry()` 取走并直接断言重发形状（同代数、同
  input+options、新令牌、回流式视图），保留语义由“取得到”本身证明。
  同测试后半段用第二次探测提交正常产物：正常产物落 Show 即清
  active_request，`retry()` 返回 None——两种 Show（可重试的降级卡 / 不可
  重试的正常卡）在同一测试内对照。

## 变体登记（轻量形式化方法 P0，2026-12-03）

- `every_error_variant_maps_to_its_registered_action`：错误→动作映射表的
  逐变体登记钉。全部十四个 `GlossError` 变体各起一台空白机器，经
  探测→提交→确认→`accept_failed` 走到 `land_error`，断言失败卡的
  `FailureCause::Task` 原样携带该变体、`action` 与登记值逐项相等，并按
  登记值对照重试出口：登记 Retry 的变体 `retry()` 必取到请求原件（INV-4
  “Retry ⇒ 请求存在”的逐变体正面），登记 None/OpenSettings 的变体
  `retry()` 必为 None（请求副本被清，不剩死按钮）。统一走推理路径而非
  探测失败路径，是因为划词探测的静默名单会把两个取材变体截在
  `land_error` 之前、且探测失败时刻请求副本恒空，Retry 映射在该路径上
  不可观察。
- 与 `error_actions_follow_the_mapping_table` 的分工：后者钉“代表性变体
  经完整失败流程的出口形状”（用户点按钮得到什么），本用例钉“每一个变体
  的登记值本身”（改错任一映射 → 红）。编译期的另一半在
  `error_action` 的显式枚举：新增变体不写映射即 E0004（缘由与注入实证见
  machine_comment.md 的 P0 节）。
