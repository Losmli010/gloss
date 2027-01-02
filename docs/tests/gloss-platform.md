# 测试行为清单（`gloss-platform`）

本文件登记平台适配层（`gloss-platform`）的测试行为；总纲、人工测试与发版人工步骤见 `bdd.md`。

## 单元测试

### `crates/gloss-platform/src/bootstrap/mod.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| drop_joins_the_event_thread_once_command_senders_are_released | 释放通道二发送端后释放装配句柄即汇合完成 | 给定已拉起事件线程的装配句柄且命令产物已回传（线程在消费），当释放通道二的发送端再释放装配句柄，则句柄释放就地汇合完成、事件线程退出且不再回传事件（退出只等发送端释放，不等其它持有方） | 2026-11-17 |

### `crates/gloss-platform/src/common/clipboard_watch.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| advance_with_an_image_fires_once_and_records_the_change | 有图前进恰好发一次并记下观察 | 给定基线 7 的武装哨兵，当计数读数前进到 8 且判定存在图像，则产出一个观察事件、观察记录更新为 8；同读数的下一轮不重发也不复查图像存在性 | 2026-11-14 |
| text_advance_is_consumed_without_firing_or_rechecking | 文本前进消费基线不触发不复查 | 给定基线 7 的武装哨兵，当计数读数前进到 8 而判定无图像，则无观察事件、图像存在性恰查一次、观察记录不更新；同读数下一轮不再复查 | 2026-11-14 |
| queries_are_throttled_within_the_interval | 节流窗口内不查询 | 给定武装哨兵，当节奏点轮询后再在窗口内（100 毫秒小于 250 毫秒）轮询，则计数读数不被查询；到 250 毫秒节奏点才查下一轮 | 2026-11-14 |
| a_disabled_switch_never_queries_and_drops_the_baseline | 开关关零查询且基线作废 | 给定开关关的哨兵，当轮询，则计数读数与图像存在性都不被查询；重开后当轮只重记基线（关闭期间的旧内容不触发），新的前进照常触发 | 2026-11-14 |
| an_unarmed_source_arms_without_firing | 未武装只记基线不触发 | 给定未武装（基线缺失）的哨兵，当首轮轮询，则只记基线无观察事件；下一次前进照常触发 | 2026-11-14 |
| a_failed_count_query_stays_quiet_and_recovers | 读数失败静默且可恢复 | 给定武装哨兵，当计数读数返回空，则本轮静默；下一轮读数正常则照常触发 | 2026-11-14 |
| an_acquire_round_latch_outlives_the_command_and_swallows_the_round | 取材轮次闩锁按计数归因吞掉自身写盘并重记基线 | 给定武装哨兵（基线 7）且置位带计数归因的闩锁（前置 7、自报写盘 1），当轮询读到计数 8，则消费闩锁、图像存在性不被查询、无观察事件且基线就地重记到 8（自身写盘不触发）；下一次前进到 9 且有图照常触发恰一次 | 2026-11-14 |
| a_foreign_write_inside_the_round_fires_after_the_round | 轮次内外来写入不吞照常触发 | 给定武装哨兵（基线 7）且置位自报写盘 0 的闩锁（前置 7），当轮询读到计数 8 且判定有图（轮次内用户的真实复制，如截图工具拖拽既触发划词探测又写入图片），则放行走前进判定并产出观察事件、观察记录更新为 8（用户复制不被误吞） | 2026-11-14 |
| a_foreign_write_beyond_our_own_writes_fires | 超出自身写盘数的变化触发 | 给定武装哨兵（基线 7）且置位自报写盘 1 的闩锁（前置 7），当轮询读到计数 9 且判定有图（注入复制之外还有一次外来复制），则产出观察事件（9 减 7 等于 2 超出自身写盘 1） | 2026-11-14 |
| a_second_round_merges_into_the_pending_latch | 连续两轮写盘合并归因不误判外来 | 给定武装哨兵（基线 7）先后置位两轮闩锁（前置 7 写 2 与前置 9 写 2），当后一轮置位时合并为前置 7 写 4（不覆盖前一轮），轮询读到计数 11 则两轮自身写盘全部归因、吞掉并重记基线到 11、图像存在性不被查询 | 2026-11-14 |
| a_round_latch_on_an_unarmed_source_falls_back_to_the_round_pre_count | 未武装哨兵消费闩锁以轮次前置计数兜底 | 给定未武装（基线缺失）的哨兵与置位闩锁（前置 7、写 1），当轮询读到 8 则按前置计数兜底归因吞掉并武装基线到 8；换自报写盘 0 的闩锁读到 9（外来），则放行落入前进判定、当轮只武装基线到 9 不触发不查图像存在性 | 2026-11-14 |
| an_unreadable_count_at_the_round_latch_stays_quiet_and_rearms | 轮次消费遇读数失败保守吞掉并重记 | 给定武装哨兵且置位闩锁，当消费轮询时计数读数返回空，则静默、基线作废；随后的首轮只重记基线不触发，再下一次前进照常触发 | 2026-11-14 |
| a_text_round_restoring_an_image_board_must_not_refire_it | 划词恢复写回旧图不得再触发图片任务 | 给定武装哨兵已观察过一次图片复制（基线 8），当划词兜底轮次置位闩锁（前置 8、自报写盘 1：恢复写回）且计数前进到 9，则消费闩锁按计数归因吞掉、无观察事件、基线重记到 9；同读数不复查图像存在性，新的图片复制照常触发恰一次 | 2026-11-14 |
| a_restore_self_reporting_full_jumps_is_swallowed | 恢复写盘按真实跳变数自报即被吞 | 给定武装哨兵（基线 7）与按跳变口径置位的闩锁（前置 7、自报 5：取材 1 加清板 1 加放回 3），当轮询读到计数 12 且判定有图（板上正是被恢复的图），则闩锁按计数归因吞掉、无观察事件、基线重记到 12（恢复写盘不得被当成用户复制） | 2026-11-14 |
| a_restore_underreporting_jumps_fires_a_spurious_observation | 恢复写盘少报跳变即伪触发（反向钉子） | 给定武装哨兵（基线 7）与少报的闩锁（前置 7、自报 2），当轮询读到计数 12 且判定有图，则差额判为外来写入并产出观察事件（钉住写盘归因必须按真实跳变数自报：少报会让恢复的图伪装成用户复制） | 2026-11-14 |
| observer_mismatch_flags_the_race | 观察记录比对判竞态 | 给定观察记录，当现值与记录一致则匹配；记录更新后旧值不匹配、新值匹配（记录与现值之间被覆盖即竞态） | 2026-11-14 |
| a_stale_image_copy_is_suppressed_and_rebaselined_without_a_refire | 早于最近划词的图片复制吞掉并重记基线 | 给定武装哨兵（基线 7）与新鲜度门判旧（计数前进到 8 且判定有图、闭包判复制早于最近一次划词），当轮询，则无观察事件且基线就地重记到 8；同读数下一轮门开也不重发 | 2027-01-01 |
| a_fresh_image_copy_fires_when_the_freshness_gate_stays_open | 新鲜度门开照常触发恰一次 | 给定武装哨兵（基线 7）与门判不旧，当计数前进到 8 且判定有图，则产出观察事件、观察记录更新为 8 | 2027-01-01 |

### `crates/gloss-platform/src/common/fallback.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| a_confirmed_write_reads_back_and_restores_with_full_attribution | 确认写入读回后恢复并全额归因 | 给定替身板面（预计数 7、快照可保全、代数首调给基线后前进、注入成功、读回恒返回选中文本）与零确认窗，当 `read_with` 一轮，则产物为读回文本、注入恰 1 次、`finish` 按快照恢复且轮次归因为注入 1 加恢复 1 | 2026-11-17 |
| restore_writes_feed_the_round_attribution | 恢复写盘数计入轮次归因 | 给定恢复替身自报写盘 2 的成功轮，当 `finish` 收口，则轮次归因为注入 1 加恢复 2 | 2026-11-17 |
| an_unconfirmed_write_reinjects_once_and_skips_restore | 未确认写入重注入一轮且不恢复 | 给定代数恒不前进的替身与零确认窗，当 `read_with` 一轮，则注入恰 2 次（首发加重注入）、不进读回轮询、按获取失败上抛、失败轮不恢复且归因记零 | 2026-11-17 |
| an_empty_read_back_after_confirmation_stays_unrestored | 确认后读回为空不恢复 | 给定代数前进但读回恒为空的替身与零确认窗，当 `read_with` 一轮，则读回轮询一轮后按获取失败上抛、不恢复且归因记零（注入副产物按外来放行） | 2026-11-17 |
| a_board_changed_after_read_skips_restore_but_keeps_the_acquisition | 读回后现值被改跳过恢复但保留产物 | 给定读回成功后现值变为他人拷贝的替身与零确认窗，当 `read_with` 一轮，则产物照常上抛、恢复跳过且归因只计注入 | 2026-11-17 |
| a_declined_snapshot_stays_idle_without_injecting | 快照放弃轮空转不注入 | 给定快照整轮放弃的替身，当 `read_with` 一轮，则注入与监视都不触碰、空收尾无恢复也无归因 | 2026-11-17 |
| dropping_a_settle_without_finish_restores_the_snapshot | 未收口的收尾按快照恢复 | 给定成功轮的收尾不经 `finish` 直接丢弃，当收尾析构（Drop）展开，则按快照恢复原剪贴板且不进写盘归因 | 2026-11-17 |
| an_unavailable_monitor_declines_without_injecting | 监视不可用放弃不注入 | 给定监视基线建立失败的替身与零确认窗，当 `read_with` 一轮，则不注入、按失败轮收口（不恢复、归因记零） | 2026-11-17 |
| an_unconfirmed_round_stays_unrestored_without_a_claim | 未确认轮默认不恢复 | 给定监视读数恒不前进与零确认窗的替身板面，当 `read_with` 一轮并直接收口，则上抛读取不可用、不恢复且归因记零（共享流程的失败轮口径不变） | 2027-01-01 |
| a_claimed_board_promotes_the_unconfirmed_round_to_a_restore | 占板未确认轮改判为恢复轮 | 给定同一未确认轮的收尾，当经 `restore_if` 以持板为真改判后收口，则按快照恢复一次且恢复写盘计入本轮归因（归因记一） | 2027-01-01 |
| restore_if_never_downgrades_a_planned_restore | 改判只升不降 | 给定复制已确认且现值仍为自身读回的成功轮，当以持板为假改判后收口，则仍按快照恢复（成功轮的现值守卫不被覆盖） | 2027-01-01 |
| a_failed_injection_skips_restore_with_zero_attribution | 注入失败不重注入且不恢复 | 给定注入即失败的替身与零确认窗，当 `read_with` 一轮，则注入恰 1 次（失败即弃）、失败轮不恢复且归因记零 | 2026-11-17 |
| change_is_detected_when_generation_bumps | 写入确认按代数探测 | 给定基线代数 0 与第 3 轮才变化的探针，当 `wait_for_write`，则返回确认读数 1 且恰好轮询 3 次。沿革：随共享层上移合并两侧镜像（系统（Windows）侧原名以序列号前缀区分）；2026-11-21 起返回确认读数供注入跳变实测取差 | 2026-11-21 |
| timeout_returns_empty_without_hanging | 超时返回不悬挂 | 给定探针恒不变化，当到截止时间，则返回空读数且 2 秒内返回。沿革：2026-11-17 随共享层上移合并两侧镜像（系统（Windows）侧原名以序列号前缀区分）；2026-11-21 返回形态由否改空读数，随名更新 | 2026-11-21 |
| unavailable_probe_keeps_polling_until_deadline | 探针不可用轮询到期限 | 给定探针恒为空，当到截止时间，则返回空读数、不提前放弃也不永久等。沿革：同上合并 | 2026-11-21 |
| a_multi_jump_copy_is_attributed_with_its_real_jumps | 多跳注入复制按真实跳变归因 | 给定替身板面（预计数 7、监视首调基线 7、确认读数 9、读回定稿读数 10——注入引发的清板加多风格各记一跳）与零确认窗，当 `read_with` 一轮，则产物为读回文本、轮次归因为实测注入跳变 3 加恢复 1（钉住注入复制不得写死单跳：系统（Windows）上少报会让恢复回板的图被判成用户复制、伪触发图片任务） | 2026-11-21 |
| a_failed_final_reading_falls_back_to_the_confirmed_reading | 定稿读数缺席回落确认读数 | 给定监视定稿读数缺席（返回空）而确认读数在场的替身板面，当 `read_with` 一轮，则注入跳变按确认读数与基线之差计（2），轮次归因为注入 2 加恢复 1，不低于单跳 | 2026-11-21 |
| a_late_write_before_the_restore_is_attributed_to_the_round | 恢复前落地的补写计入本轮归因 | 给定监视阶梯读数（基线 7、确认 9、读回 10、恢复入口 11——读回后恢复前又落一跳）的替身板面，当 `read_with` 一轮成功并收口，则注入跳变按恢复入口读数计（4），轮次归因为注入 4 加恢复 1（钉住取点必须在恢复开始前：真机复现的目标应用分段落座会让读回口径少报一跳、恢复回板的图被哨兵判成用户复制） | 2026-11-21 |
| a_skipped_restore_keeps_the_readback_measurement | 恢复跳过只计读回跳变 | 给定读回后板上内容被他人改写（恢复跳过）且恢复入口读数远大于读回读数（30）的替身板面，当 `read_with` 一轮并收口，则归因只计读回实测跳变（3）、监视恰被调用 3 次（跳过恢复时不取定稿读数，外来内容留给哨兵放行） | 2026-11-21 |
| retry_stops_at_the_first_success | 恢复重试首次成功即止 | 给定第 1 次即成功的单次恢复与 3 次上限，当 `restore_with_retry`，则只调 1 次、成功返回、写盘数记 1 且环节重置为成功形态 | 2026-11-17 |
| retry_counts_the_writes_of_every_attempt_until_success | 恢复重试累加各次尝试的实际写盘数 | 给定依次“写 1 失败、写 0 失败、写 1 成功”的单次恢复与 3 次上限，当 `restore_with_retry`，则调满 3 次、成功返回且写盘数记 2 | 2026-11-17 |
| exhausted_retries_carry_the_last_attempt_stage_status_and_total_writes | 恢复耗尽保留末次环节状态码与总写盘数 | 给定两次皆失败的单次恢复（首次环节记 5 写 1、末次环节记 42 写 0），当 `restore_with_retry`，则失败返回、写盘数记 1、环节与状态码取末次 | 2026-11-17 |
| a_failed_round_still_attributes_the_writes_its_injection_caused | 失败轮同样归因注入引发的写盘 | 给定共享哨兵（基线 6）与失败轮（注入后确认超时、确认基线 7、收尾前监视读数 9、恢复自报 1），当失败轮收尾并消费闩锁，则归因为实测二跳加恢复一、板上恢复图不作为外来复制触发、基线越过本轮且同读数不重发 | 2027-01-01 |

### `crates/gloss-platform/src/common/composite.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| fallback_is_lazy_on_main_success | 主路成功兜底不求值 | 给定成功的主路读与计数兜底闭包（无闸门形态），当 `combine`，则采纳主路产物且兜底闭包不被求值 | 2026-11-14 |
| without_a_gate_empty_selection_settles_then_falls_back | 无闸门空选区让渡跑满再落兜底 | 给定持续空选区的主读、零让渡策略与缺省激活闸门，当 `combine`，则主读按节奏表跑满（恰 4 读）后兜底恰一次并采纳 | 2026-11-14 |
| without_a_gate_a_settled_reread_adopts_the_late_selection | 无闸门迟到选区被让渡补读采纳 | 给定首次空、二次有值的主读与缺省激活闸门，当 `combine`，则恰 2 读采纳迟到选区且不落兜底 | 2026-11-14 |
| without_a_gate_an_unavailable_main_falls_back_directly | 无闸门主路不可用直接落兜底 | 给定读取不可用的主读与缺省激活闸门，当 `combine` 两例（兜底成与败），则成例采纳兜底产物、败例如实上抛 | 2026-11-14 |
| without_a_gate_denied_is_just_another_failure | 无闸门权限拒绝照常落兜底 | 给定 `AccessibilityDenied` 的主读与兜底两例（成与败），当 `combine`，则照常落兜底——成例采纳兜底产物、败例如实上抛（无闸门形态没有权限语义，拒绝不短路） | 2026-11-14 |
| without_a_gate_the_wait_budget_ends_the_settling_straight_to_the_fallback | 无闸门等待预算耗尽缩短让渡段 | 给定持续空选区的主读与已耗尽的等待预算，当 `combine`，则恰 1 读即落兜底并采纳（无闸门直落兜底，不转闸门） | 2026-11-14 |
| permission_denied_skips_fallback | 权限拒绝跳过兜底 | 给定 `AccessibilityDenied` 的主路与带激活闸门形态，当 `combine`，则原样上抛且不兜底、不问激活闸门 | 2026-11-14 |
| empty_selection_settles_then_falls_back_to_the_clipboard | 空选区让渡跑满过闸门后落兜底 | 给定持续 `SelectionEmpty` 的主读、零让渡策略与拒绝唤醒的激活闭包，当 `combine`，则补读至节奏表耗尽（恰 4 读）、激活问一次落空后才落一次剪贴板兜底并采纳其结果（确认写入把关，陈旧剪贴板不得冒充本次选区） | 2026-11-14 |
| empty_then_ready_main_read_adopts_the_late_selection | 补读等到迟到的选区 | 给定首次空、二次有值的主读与拒绝唤醒的激活闭包，当 `combine`，则采纳第二次读到的选区且不兜底 | 2026-11-14 |
| unavailable_main_consults_the_gate_once_then_falls_back | 主路不可用过激活闸门后落兜底 | 给定 `SelectionUnavailable` 的主读，当 `combine` 两例（肯定与拒绝唤醒），则激活恰被问一次、落空后落到兜底结果；兜底也失败则以兜底错误收口 | 2026-11-14 |
| success_and_denial_never_consult_the_gate | 激活闸门只在主路让步后被问及 | 给定主路成功与 `AccessibilityDenied` 两种读取，当 `combine`，则激活闭包一次都不被求值（成功直接采纳、拒绝原样上抛） | 2026-11-14 |
| a_declined_wake_goes_straight_to_the_clipboard | 激活落空直接落兜底 | 给定持续 `SelectionEmpty` 的主读、零让渡策略与拒绝唤醒的激活闭包，当 `combine`，则让渡节奏表跑满、激活问一次即落兜底并采纳 | 2026-11-14 |
| a_fresh_wake_re_reads_and_adopts_the_late_selection | 刚激活的树补读即采纳 | 给定首次空、二次有值的主读与肯定唤醒的激活闭包，当 `combine`，则激活后第一次补读就采纳迟到的选区且不落兜底 | 2026-11-14 |
| a_woken_tree_that_stays_silent_falls_back_after_the_budget | 激活预算跑满仍空落兜底 | 给定持续 `SelectionEmpty` 的主读、零让渡与零激活等待、肯定唤醒的激活闭包，当 `combine`，则让渡预算与激活预算各自跑满（恰 10 读）才落兜底 | 2026-11-14 |
| a_woken_tree_that_errors_does_not_burn_the_activation_budget | 激活后读到硬错不烧预算 | 给定 `SelectionUnavailable` 的主读与肯定唤醒的激活闭包，当 `combine`，则激活后只补读一次即落兜底（读不到不等建树） | 2026-11-14 |
| a_woken_tree_that_loses_permission_propagates_the_denial | 激活补读中权限缺失原样上抛 | 给定让渡预算跑满仍空、激活补读时 `AccessibilityDenied` 的主读与肯定唤醒的激活闭包，当 `combine`，则让渡环跑满进入激活补读后拒绝原样上抛且不落兜底（注入会被系统静默忽略，兜底白等） | 2026-11-14 |
| activation_budget_is_bounded_and_positive | 激活预算有界且为正 | 给定预算内、末次与超界的尝试序号，当 `activation_delay`，则预算内返回正的等待时长、预算用尽（含 `usize::MAX`）返回 `None` | 2026-11-14 |
| a_rescued_host_skips_the_settle_schedule | 唤醒常客宿主跳过让渡环 | 给定首次空、二次有值的主读、唤醒常客判定为真与肯定唤醒的激活闭包，当 `combine`，则首次空读直接进激活补读（恰 2 读）并采纳补读产物，让渡节奏表未跑 | 2026-11-14 |
| a_rescued_host_with_a_declined_wake_falls_back_without_settling | 唤醒常客宿主唤醒落空不跑让渡环 | 给定持续空选区的主读、唤醒常客判定为真与拒绝唤醒的激活闭包，当 `combine`，则跳过让渡节奏表（恰 1 读）直接落兜底并采纳（常客跳让渡与唤醒裁决两个事实互不遮蔽） | 2026-11-14 |
| the_wait_budget_ends_the_settling_early | 等待预算耗尽让渡段转激活闸门 | 给定首次空、二次有值的主读与已耗尽的等待预算，当 `combine`，则让渡环在首次等待前即止、直接进激活补读采纳（恰 2 读，不落兜底） | 2026-11-14 |
| the_wait_budget_ends_the_activation_re_reads | 等待预算耗尽激活段落兜底 | 给定持续 `SelectionEmpty` 的主读、零等待策略、肯定唤醒的激活闭包与已耗尽的等待预算，当 `combine`，则激活后首次补读即止落兜底并采纳 | 2026-11-14 |
| settle_schedule_is_bounded_and_positive | 让渡节奏表有界且为正 | 给定节奏表内的尝试序号，当 `settle_delay`，则逐位返回正的几何让渡时长；表耗尽（含 `usize::MAX`）返回 `None` | 2026-11-14 |
| acquired_text_is_trimmed_at_the_boundary | 取材入口修剪两端空白 | 给定两端带空白的选中文本，当 `normalize`，则返回修剪后的文本；本无空白的文本原样放行 | 2026-11-14 |
| acquired_text_keeps_interior_whitespace_verbatim | 入口修剪只动两端不动内部 | 给定内部含换行、制表、空格的选中文本，当 `normalize`，则内部空白逐字保留、只去两端 | 2026-11-14 |
| pure_whitespace_selection_maps_to_selection_empty | 纯空白选区按空选区收口 | 给定纯空白（空格、换行、制表、全角空格）与空串的读取产物，当 `normalize`，则一律 `SelectionEmpty`（误滑走既有静默丢弃语义） | 2026-11-14 |
| the_fallback_rounds_settle_rides_out_for_a_later_finish | 兜底轮收尾随产物移交 | 给定读取不可用的主读与带恢复计划旗标的兜底，当读取入口装配（`acquire`），则兜底产物随读取结果带出且恢复旗标只在调用方收口（`TextSettle::finish`）时置位——恢复不挡在产物交付前 | 2026-11-14 |
| a_failed_fallback_round_still_hands_back_its_settle | 兜底失败轮仍移交收尾 | 给定读取不可用、兜底也报不可用但带恢复计划旗标，当读取入口装配，则失败如实上抛且旗标随收口置位（失败轮的恢复写盘不丢） | 2026-11-14 |
| a_main_only_read_carries_an_idle_settle | 仅主路产物不带恢复计划 | 给定成功的主路读（兜底闭包到场即恐慌），当读取入口装配，则采纳主路产物且收口空跑（装配入口不合成恢复计划） | 2026-11-14 |
| the_read_entry_normalizes_the_combined_outcome | 读取入口归一化组合产物 | 给定两端带空白与纯空白两例的主路产物，当读取入口装配，则前者修剪两端交付、后者按空选区语义上抛（兜底闭包到场即恐慌——归一化在装配入口一处收口） | 2026-11-14 |
| the_rescued_flag_reaches_the_gate_through_the_read_entry | 唤醒常客旗标经读取入口进闸门 | 给定首次空、二次有值的主读、唤醒常客判定为真与肯定唤醒闭包，当读取入口装配，则恰 2 读采纳补读产物、激活恰问一次（常客跳让渡的判定在装配入口传入共享判定） | 2026-11-14 |

### `crates/gloss-platform/src/common/gesture.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| drag_release_emits_selection | 拖拽释放判定划词手势 | 给定按下→时长与位移双达标→释放序列，当驱动 `GestureDetector`，则判定一次划词手势 | 2026-11-14 |
| flick_shorter_than_the_minimum_press_is_filtered | 快甩被最短按压时长滤除 | 给定按压仅 10 毫秒但位移充足的事件对，当驱动，则不产出手势 | 2026-11-14 |
| press_duration_is_observed_at_the_boundary | 按压时长在边界被遵守 | 给定比下限短 1 纳秒（系统（macOS）粒度）、短 1 毫秒（系统（Windows）粒度）与恰好等于下限（150 毫秒）的三对事件，当驱动，则前两者滤除、恰好达标判定 | 2026-11-14 |
| plain_click_and_jitter_do_not_trigger | 原地点击与抖动不触发 | 给定原地点击与阈值内抖动，当驱动，则不产出手势 | 2026-11-14 |
| displacement_comes_from_the_events_themselves | 位移取自事件自身坐标 | 给定长距离拖拽，当算位移，则取按下、释放事件自身坐标（释放位置即位移来源） | 2026-11-14 |
| state_resets_after_each_gesture | 每轮手势后状态重置 | 给定连续两轮完整手势，当驱动，则每轮后状态机重置、第二轮照常判定 | 2026-11-14 |
| stray_events_are_ignored | 杂散事件静默忽略 | 给定无按下的释放、双按下等杂散序列，当驱动，则静默忽略、后续手势照常 | 2026-11-14 |
| poll_drains_channel_through_state_machine | `poll` 抽干通道过状态机 | 给定事件通道，当 `poll`，则抽干并经状态机计数（第二次 `poll` 为 0） | 2026-11-14 |
| a_failed_creation_leaves_the_source_absent_and_the_flag_cold | 创建失败源缺席且不置运行中标志 | 给定创建相即回报失败的替身监听闭包，当 `spawn_listening` 同步握手返回，则手势源缺席、降级标志保持为假（启动失败不经运行中标志表达） | 2026-11-14 |
| events_beyond_the_queue_capacity_are_dropped_without_blocking | 队列满丢弃且汇点不阻塞 | 给定创建相在回报前一次性投递超出队列容量（256 格）的完整手势事件对，当轮询，则容量内的手势照常判定、溢出对被丢弃且汇点不阻塞（投递先于同步握手完成，无时序竞态） | 2026-11-14 |
| a_judged_drag_release_stamps_the_clock_slot_and_a_click_does_not | 判定达标的拖选释放把按压与释放毫秒时刻写进最近拖选时刻槽 | 给定事件通道与经轮询驱动的达标拖选释放，当轮询，则槽记按压与释放两个时刻的毫秒数；随后的原地点击轮询不产出手势也不移动两槽 | 2027-01-02 |
| the_primary_coverage_predicate_adopts_changes_since_the_press | 主选区覆盖门判变更是否落在本次手势覆盖窗 | 给定按压槽缺席、变化时刻缺席、按压同刻、按压之后、双击间隔余量内、余量之外与时钟回绕边界各形态，当覆盖门判定，则依次为采纳（缺席不设门三态）、采纳、采纳、采纳、采纳、判陈旧与按回绕判出界 | 2027-01-02 |
| the_observation_gate_compounds_the_two_clocks | 哨兵观察门合成两支时钟判定 | 给定两槽缺席、变化早于手势窗、晚于释放、与释放同刻及拖选进行中各形态，当观察门判定，则依次为放行、判陈旧、新鲜、放行（等值让火）与判陈旧（释放门优先） | 2027-01-02 |
| the_freshness_predicate_compares_same_clock_timestamps_with_wrap | 新鲜度谓词按同钟回绕规则比先后 | 给定拖选槽缺席、与变化时刻同刻、晚于与早于变化时刻、以及时钟回绕边界各形态，当谓词判定，则依次为不设门、不判旧、判旧、不判旧与判旧 | 2027-01-01 |

### `crates/gloss-platform/src/common/image.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| flavor_budget_rejects_bytes_over_the_limit | 交付字节上限先于头解析 | 给定恰好上限与超一字节的输入，当判预算与解码，则边界内通过、超限整体报 `ImageTooLarge`（头解析从未发生） | 2026-11-14 |
| header_dimensions_are_bounded_before_the_decode | 像素面积在整图解码前判 | 给定位图（PNG）编码后把头块尺寸补丁为宽 4097 高 4096（并重算头块校验和）的输入，当 `decode_to_png`，则 `ImageTooLarge`（整图解码从未发生——发生了会报解码失败） | 2026-11-14 |
| a_truncated_flavor_decodes_to_a_read_failure | 交付截断按读取失败 | 给定头块之后截断的位图（PNG），当 `decode_to_png`，则头可读、解码失败映射 `ImageUnavailable`（读取失败变体，指引重新复制） | 2026-11-14 |
| pixel_budget_rejects_area_over_the_limit | 像素面积上限边界 | 给定恰好宽高各 4096 像素与超一像素（宽 4097 高 4096）两种面积，当判预算，则前者在内、后者拒收 | 2026-11-14 |
| a_mismatched_rgba_buffer_is_a_read_failure | 透明像素（RGBA）缓冲与尺寸不符按读取失败 | 给定声明宽高各 2 像素但缓冲 3 字节的输入，当 `encode_png`，则报 `ImageUnavailable`（不 `panic`、不产残缺图） | 2026-11-14 |
| pixel_budget_is_checked_before_the_buffer | 面积检查先于缓冲检查 | 给定面积在预算内但缓冲为空的输入，当 `encode_png`，则按 `ImageUnavailable` 处理（面积超限的输入不会走到缓冲检查） | 2026-11-14 |
| a_covered_board_is_dropped_without_touching_the_content | 观察比对先于内容读取 | 给定记录值 7 而现值读到 8 的注入读数，当 `read_with`，则竞态静默丢弃（`Ok(None)`）且交付闭包从未被调——内容读取才触发授权或开板（一份锁两平台） | 2026-11-14 |
| an_undeliverable_flavor_is_dropped_quietly | 板交付不出数据按静默丢弃 | 给定记录值与现值一致但交付闭包缺数据的注入读数，当 `read_with`，则 `Ok(None)`（`warn` 留痕供 `just logs --level warn` 排查；系统（macOS）成因授权被拒、系统（Windows）成因板被短时占有或查询失败） | 2026-11-14 |
| an_over_limit_flavor_fails_with_the_size_error | 超限交付按尺寸错误上抛 | 给定记录值与现值一致但交付闭包报 `ImageTooLarge` 的注入读数，当 `read_with`，则原样上抛 `ImageTooLarge`（锁页与拷贝未发生） | 2026-11-14 |
| an_unobservable_board_is_a_read_failure | 板不可观察按读取失败 | 给定计数读不到的注入读数，当 `read_with`，则 `Err(ImageUnavailable)` 且不调交付闭包 | 2026-11-14 |
| a_matching_board_still_decodes_to_png | 观察一致照常取材解码 | 给定记录值与现值一致、交付为真实位图（PNG）字节的注入读数，当 `read_with`，则产出可解码回宽高各 2 像素的位图（PNG） | 2026-11-14 |
| byte_budget_rejects_length_over_the_limit | 位图（PNG）字节上限整体拒收 | 给定恰好上限与超一字节两种长度，当判预算，则前者在内、后者拒收，上限 20 兆二进制字节（MiB） | 2026-11-14 |
| downscaled_dims_preserve_aspect_and_the_cap | 降采样目标尺寸保比例收边 | 给定上限内与超限（正方、横长、竖长、极窄）的尺寸，当 `downscaled_dims`，则上限内返回 `None` 原样编码，超限按比例缩到最长边 1536、至少保留 1 像素 | 2026-11-14 |
| oversized_products_are_downscaled_to_the_side_cap | 超长边产物降采样出图 | 给定宽 2100 高 1000 的位图（PNG）交付，当 `decode_to_png`，则产出宽 1536 高 731 的可解码位图（PNG）（保比例收进上限，不拒收） | 2026-11-14 |

### `crates/gloss-platform/src/common/locale.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| locale_maps_language_names_to_locales | 语言名映射界面语言档位 | 给定 `zh-Hans-CN`、`zh_CN`、大写变体、`en-US`、`ja-JP` 与空值，当映射，则 `zh` 前缀（大小写不敏感）归中文档位、其余（含读不到语言名）归英文档位 | 2026-11-14 |

### `crates/gloss-platform/src/common/menu_labels.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| labels_follow_their_language_per_locale | 菜单词条守语言规范 | 给定中英两份菜单词条表与按档位查取，当逐条读，则中文表含汉字、英文表无汉字且两表词条均非空 | 2026-11-14 |

### `crates/gloss-platform/src/common/secret.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| missing_entry_reads_as_none | 缺条目读为 `None` | 给定先删除预清的条目，当 `get`，则 `None` 而非错误。沿革：随密钥存取语义骨架上提自两侧平台半边合并（钥匙串侧 2026-09-19、凭据侧 2026-11-10），载体由真系统存储换替身底层读写删，断言不变 | 2026-11-21 |
| delete_missing_entry_is_ok | 删除缺条目幂等成功 | 给定不存在的条目，当 `delete`，则幂等成功。沿革：随密钥存取语义骨架上提自两侧平台半边合并（钥匙串侧 2026-09-19、凭据侧 2026-11-10），载体由真系统存储换替身底层读写删，断言不变 | 2026-11-21 |
| cached_reads_stay_consistent_with_writes | 缓存读写一致 | 给定写后读与删除后读，当经克隆共享缓存，则写后读新值、删除后克隆读 `None`（缓存直填，不触底层写入）。沿革：随密钥存取语义骨架上提自两侧平台半边合并（钥匙串侧 2026-09-19、凭据侧 2026-11-10），载体由真系统存储换替身底层读写删，断言不变 | 2026-11-21 |
| a_failed_underlying_read_stays_uncached_and_reports | 底层读失败如实上抛且不落缓存 | 给定恒失败的替身底层读写删，当 `get`，则报配置错误形态且缓存不落失败答案（失败读不顶数） | 2026-11-21 |
| settle_keeps_the_first_answer_for_a_key | 落定以先落者为准不覆盖既有条目 | 给定共享缓存与同一键的两次落定（先 `sk-first` 后 `sk-second`），当第二次 `settle`，则两次都读回先落值（并发写删胜出的让渡语义） | 2026-11-21 |

### `crates/gloss-platform/src/common/storage.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| save_then_load_round_trips_every_field | 全字段配置存取往返 | 给定全字段差异样例配置，当 `save`→`load`，则逐字段相等 | 2026-11-14 |
| load_generates_default_when_file_missing | 缺文件生成默认配置 | 给定缺文件目录，当 `load`，则返回出厂默认且落盘文件可再解析 | 2026-11-14 |
| load_creates_missing_directories | 缺目录自动创建 | 给定连父级都缺的目录，当 `load` 落盘，则目录被创建 | 2026-11-14 |
| composite_delegates_document_methods | 组合存储委托文档半边 | 给定 `CompositeConfigStore`，当 `save`→`load`，则完整委托文档半边、逐字段一致 | 2026-11-14 |
| composite_forwards_secret_methods_to_the_store | 组合存储转发密钥端口 | 给定内存桩密钥存储，当经组合体 `SecretStore` 的 `set_secret/secret/delete_secret`，则读回写入值、删除后 `None` | 2026-11-14 |
| persisted_document_stores_no_secret_material | 落盘文档不含密钥本体 | 给定 `save` 写出的配置文档（TOML），当检查内容，则含 `keychain_id` 但不含密钥本体 | 2026-11-14 |
| default_store_targets_standard_config_dir | 默认存储落在标准目录 | 给定默认构造与真实用户目录，当定位，则路径为 `gloss/config.toml`（`BaseDirs` 缺失时跳过） | 2026-11-14 |
| load_rejects_corrupt_file_and_quarantines_it | 损坏配置隔离降级 | 给定损坏配置，当 `load`，则报 `Config` 错、错误文本不转述内容、原文件字节原样挪入唯一 `.bak` | 2026-11-14 |
| legacy_document_gets_factory_endpoint_and_provider | 老配置回填出厂端点 | 给定老配置（空 `provider` 数组），当 `load`，则回填出厂端点与出厂 `provider`、模型 | 2026-11-14 |
| load_recovers_after_quarantine | 隔离后自愈 | 给定损坏文件已被隔离，当再次 `load`，则自愈落一份出厂默认 | 2026-11-14 |
| concurrent_saves_keep_the_document_parseable | 并发保存文件可解析 | 给定 4 线程各并发 `save` 20 次，当结束后 `load`，则文件完整可解析（主题为某一完整版本） | 2026-11-14 |
| error_line_reports_the_offending_line | 错误行号指向真实出错行 | 给定解析错误与 `span`，当报告，则行号落在真实出错行；`span` 缺失返回 `None` | 2026-11-14 |
| default_cache_ttl_matches_core_cache_semantics | 默认（TTL）与 `core` 语义一致 | 给定默认（TTL）字段，当与 `cache` 语义对照，则恰为 1 小时 | 2026-11-14 |

### `crates/gloss-platform/src/event_thread.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| tick_drains_commands_before_polling_sources | `tick` 内命令先全部抽干后才轮询事件源 | 给定两条已排队命令与一个记录调用顺序的事件源，当 `tick` 一轮，则两条命令先按序消费、事件源轮询恰在其后一次（取材轮次闩锁依赖的 `tick` 内顺序不变量） | 2026-11-07 |
| sink_send_tolerates_closed_receivers | `sink` 容忍关闭的接收端 | 给定接收端已关闭的 `sink`，当发送，则返回 `false` 不 `panic` | 2026-11-07 |
| successful_send_wakes_main_thread | 发送成功唤醒主线程 | 给定主线程在事件循环等待，当发送成功，则唤醒回调被触发；发送失败不唤醒 | 2026-11-07 |

### `crates/gloss-platform/src/linux/clipboard/image.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| the_observed_board_is_delivered_through_the_shared_pipeline | 观察到的板上图片经共享归一化管线解出像素 | 给定内存流宿主上共享哨兵已观察到的一次图片复制，假显示服务预置两像素见方的便携式网络图形（PNG），当共享读取器读一次，则读到的字节经共享管线解码为两像素见方的红绿蓝透明像素 | 2026-12-26 |
| a_board_that_moved_on_after_the_observation_is_dropped_as_a_race | 观察后再来一次复制即竞态读空不交旧图 | 给定共享哨兵在累计数前进前已记录观察而假显示服务随后再次占归属（计数现值前进），当共享读取器读一次，则返回空读取（计数现值与观察记录不一致即竞态） | 2026-12-26 |
| an_incr_board_fails_the_read_as_unavailable | 大块传输交付判图片不可用 | 给定共享哨兵已观察到图片复制而目标交付被假显示服务编排为大块传输（INCR）应答，当共享读取器读一次，则上抛图片不可用错误形态 | 2026-12-26 |

### `crates/gloss-platform/src/linux/clipboard/watch.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| an_image_copy_fires_once_and_stays_quiet_without_a_change | 一次图片复制恰发一次观察 | 给定构造即武装的共享哨兵，内存流宿主上假显示服务预置含图片目标的目标清单并占归属，当轮询，则产出恰一个观察事件且随后无变化时不重发 | 2026-12-26 |
| a_text_write_is_consumed_without_firing | 无图清单的归属变化不触发 | 给定构造即武装的共享哨兵，假显示服务预置纯文本目标清单并占归属，当轮询，则无观察事件（计数前进被有图判定消费） | 2026-12-26 |
| alternating_text_and_image_copies_fire_exactly_once_per_image_copy | 交替复制下每次图片复制恰观察一次 | 给定构造即武装的共享哨兵与假显示服务，当文本与图片复制连续交替（图片复制、纯文本复制、图片复制、兜底轮自报写盘一次、轮外真实图片复制），则每次图片复制恰产出一个观察事件且同读数轮询不重发、纯文本复制只前进计数不触发也不再重看类型、本应用兜底轮的自写被取材轮次闩锁吞掉且基线前移、轮次外的真实复制照常触发 | 2026-12-29 |
| an_image_copy_older_than_the_last_drag_stays_suppressed | 早于最近划词的复制静默吞掉、晚于的照常触发 | 给定构造即武装的共享哨兵、假显示服务可控时间戳与拖选槽置 500 毫秒，当时间戳 400 的图片复制后轮询，则无观察事件且基线前移（不重发）；再以时间戳 600 的图片复制后轮询，则恰产出一个观察事件 | 2027-01-01 |
| without_a_drag_record_or_a_change_clock_the_gate_stays_open | 无拖选记录不设门；回绕与相等时间戳的口径 | 给定最近变化时刻 400 与拖选槽缺席，当判新鲜度，则不设门；拖选 600 时判旧；比较函数按时间戳回绕规则比先后、相等不判旧 | 2027-01-01 |

### `crates/gloss-platform/src/linux/dbus/a11y.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| notice_copy_speaks_the_system_language_per_locale | 通知词条按系统语言取档 | 给定中英两档系统语言，当取一次性通知词条，则中文档标题与正文含汉字、英文档不含，且两档标题与正文均非空 | 2026-12-28 |
| a_missing_session_bus_degrades_and_leaves_a_trace | 会话总线缺席降级留痕 | 给定缺构造器的开关动作，当执行，则结果为降级且日志留不动开关的警告痕 | 2026-12-28 |
| a_dead_session_bus_degrades_and_leaves_a_trace | 死总线降级留痕 | 给定死对端内存流构造器的开关动作，当执行，则结果为降级且日志留不动开关的警告痕 | 2026-12-28 |
| a_disabled_switch_flips_and_notifies_in_the_system_language | 关态开关翻转并按语言通知 | 给定进程内假总线服务上预置关态的状态接口与在场的通知服务，当开关动作执行，则开关属性置真、通知恰达一条且标题与正文取当档词条 | 2026-12-28 |
| an_already_enabled_switch_stays_quiet_and_sends_no_notice | 开态开关静默不通知 | 给定预置开态的假状态服务，当开关动作执行，则结果为已开启且日志留静默观察痕、通知为零 | 2026-12-28 |
| a_failed_notice_delivery_does_not_undo_the_flip | 通知投递失败不回滚翻转 | 给定恒拒的假通知服务，当开关动作执行，则翻转仍成立且日志留投递失败警告痕 | 2026-12-28 |
| the_screen_reader_flag_is_never_touched_during_the_flip | 屏幕阅读器标志恒不被触碰 | 给定把屏幕阅读器标志声明为可写并计数写调用的假状态服务，当翻转发生，则该标志的写调用计数为零 | 2026-12-28 |

### `crates/gloss-platform/src/linux/dbus/atspi.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| children_fall_back_to_per_index_queries_without_batch_support | 无批量取子按索引兜底且错误答复不冒充完整子清单 | 给定只挂按索引取子接口的假无障碍服务（越界应答报错），当取子，则逐索引取齐两个子节点后以错误上抛（恰三次索引查询，与其他失败区分、不静默截断） | 2026-12-28 |
| the_index_fallback_charges_each_child_query_and_stops_at_a_closed_gate | 按索引兜底逐子计费且关闸即止 | 给定带三个子节点的旧式假无障碍服务与只放行两次的计费门，当取子，则恰两次索引查询后上抛读取不可用（单节点不用一次计费放大出未计费调用） | 2026-12-28 |
| a_null_child_reference_ends_the_per_index_enumeration | 越界空引用收束索引枚举 | 给定只挂按索引取子接口的假无障碍服务（越界应答空引用），当取子，则取齐全部子节点后以空引用收束（旧式适配器方言） | 2026-12-28 |
| the_batch_reply_drops_null_references_and_keeps_children_in_order | 批量答复剔除空引用保序 | 给定批量答复夹带空引用的假无障碍服务，当取子，则空引用不计子、其余子节点按答复次序取齐 | 2026-12-28 |
| the_selection_event_shape_matches_the_measured_broadcast | 选区事件形状对齐实测广播 | 给定先行实测锁定的事件名、信号接口与信号名三常量，当核对，则登记字符串是选区变更事件、广播走对象事件接口的选区变更信号 | 2026-12-29 |
| the_subscription_registers_once_at_the_registry | 订阅在登记处恰登记一次 | 给定带计数登记接口的假树，当建立选区事件订阅，则登记调用恰一次（订阅只需登记一次加一条匹配规则，先行实测口径） | 2026-12-29 |
| a_broadcast_selection_change_decodes_to_the_source_reference | 广播选区事件解码出来源引用 | 给定带发送方连接名与来源路径的进程内广播信号，当订阅侧取下一条，则解码出连接名加对象路径的来源引用 | 2026-12-29 |
| a_signal_without_a_source_connection_is_ignored | 无发送方信号按忽略处理 | 给定缺发送方的进程内广播信号，当订阅侧取下一条，则按忽略处理、不解码出来源 | 2026-12-29 |

### `crates/gloss-platform/src/linux/events/mod.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| loop_commands_are_consumed_in_order_then_thread_exits | 节拍循环按序消费后线程干净退出 | 给定真实节拍线程与十六命令，当消费完后断开命令通道，则事件按序回传、线程退出且退出后无事件 | 2026-12-25 |
| loop_late_commands_are_still_consumed | 迟来命令仍被消费 | 给定节拍线程在先批命令消费完后的新命令，当跨节拍（60 毫秒大于节拍周期 33 毫秒）再发一条，则新命令照常消费回传 | 2026-12-25 |
| loop_sources_are_polled_and_forwarded | 事件源轮询并转发 | 给定产出两事件的事件源，当节拍轮询，则两事件转发到平台通道且命令回传不受影响 | 2026-12-25 |
| loop_panicking_handler_does_not_kill_thread | 命令处理器恐慌不杀线程 | 给定首命令即恐慌的处理器，当连发两命令，则线程存活且第二条事件照常回传 | 2026-12-25 |
| loop_panicking_source_does_not_kill_thread | 事件源恐慌不杀线程 | 给定首拍即恐慌后自愈的事件源，当下拍产出事件，则线程存活且事件照常转发 | 2026-12-25 |

### `crates/gloss-platform/src/linux/events/mouse.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| an_unsupported_profile_hands_back_an_absent_source_with_the_degraded_flag_set | 档位外交回缺席并置降级标志 | 给定档位不支持的会话画像，当内部分派装配触发源，则手势源交回空、降级标志置真（消费方走既有降级缝，不出假实现） | 2026-12-27 |
| the_wayland_profile_wraps_the_pause_provider_and_polls_through | Wayland 档包装选区停顿提供方并透传轮询 | 给定注入的选区停顿提供方与置真的降级标志，当内部分派装配触发源并轮询一次，则停顿源被分派包装承载、降级标志原样透传且空队列轮询产出零锚点（X11 档分支的提供方行为住输入底座的内存流测试） | 2026-12-29 |

### `crates/gloss-platform/src/linux/events/selection.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| the_same_source_keeps_only_the_latest_arrival | 同源洪峰只留最后一次到达 | 给定同源连发的停顿事件，当注入判定器并在静默窗口内重复到达，则挂起槽位只留最后一次时刻、窗口满后恰触发一次且槽位消费不再重发 | 2026-12-29 |
| independent_sources_pause_and_fire_in_arrival_order | 异源停顿互不干扰且按到达序触发 | 给定两个不同来源错时到达的停顿事件，当按合成时刻两次问询到期，则先静默的来源先触发、后静默的随后触发且各自只触发一次 | 2026-12-29 |
| poll_returns_anchors_for_due_sources_only | 轮询只为到期来源产出锚点 | 给定注入锚点闭包与合成时刻的轮询侧判定，当经端口轮询三轮，则只有停顿满静默窗口的来源产出锚点、未到期来源保留到下轮、抽干的队列不再产出 | 2026-12-29 |
| a_connection_matching_the_own_process_resolves_as_own | 自身连接按进程号判自身 | 给定解析到本进程进程号的连接名，当来源判定解析，则该连接判为自身（监听线程据此记槽不触发） | 2026-12-30 |
| the_process_id_lookup_is_cached_per_connection | 进程号查询按连接名缓存 | 给定计数解析闭包与同连接名的两次判定，当两次来源判定解析，则解析闭包恰调用一次（查询按连接名缓存，不逐事件付费） | 2026-12-30 |
| an_unresolvable_connection_is_treated_as_foreign | 查不到进程号的连接按外部处理 | 给定解析不出进程号的连接名，当来源判定解析，则进程号为空且视作外部来源放行（绝不把查不到误判成本进程） | 2026-12-30 |
| a_due_pause_fires_the_control_rect_anchor | 停顿触发取控件矩形右下角 | 给定假树上带选区与控件外接矩形的来源，当停顿触发一次，则锚点取控件矩形右下角且取选区数、取选区、取文本、取矩形恰各一次 | 2026-12-29 |
| a_folded_click_is_filtered_by_the_selection_trio | 折叠点击被选区三连查询滤掉 | 给定假树上起止相等的来源，当停顿触发一次，则不触发且取文本与取矩形的调用恰为零（起止相等先滤） | 2026-12-29 |
| a_zero_selection_reports_no_trigger | 零选区不触发 | 给定假树上选中清单为零的来源，当停顿触发一次，则不触发且只付取选区数一次调用 | 2026-12-29 |
| an_over_ceiling_range_never_queries_the_text | 超限跨度不取文本 | 给定假树上偏移跨度超出共享选区字节上限的来源，当停顿触发一次，则不触发且取文本调用恰为零 | 2026-12-29 |
| an_empty_text_selection_does_not_fire | 空文本选区不触发 | 给定假树上选区为空串的来源，当停顿触发一次，则不触发且不取控件矩形（退化选区） | 2026-12-29 |
| a_missing_control_rect_leaves_a_trace_and_no_trigger | 矩形取不到留痕且不触发 | 给定假树上无控件外接矩形的来源，当停顿触发一次，则不触发且留一条锚点不可用的警告日志（方案 5.3 第 4 步的缝） | 2026-12-29 |
| a_broadcast_selection_change_reaches_the_queue_with_its_source | 广播选区事件携来源进队列 | 给定进程内假树按实测信号形状广播的选区事件，当订阅端到端驱动，则监听线程把连接名与对象路径封成停顿事件送进队列（载荷不带选区起止） | 2026-12-29 |
| the_own_process_is_dropped_at_receipt_and_cached_per_connection | 自身事件收取即弃且查询按连接缓存 | 给定进程号映射含本进程与外部连接的假树与两次同连接加一次外部连接广播，当订阅端到端驱动，则两次自身事件都收取即弃（外部连接事件随后入队即证明前两条按序消费完毕）、进程号查询恰两次且自身连接恰一次（缓存后重复事件不付费） | 2026-12-29 |
| a_selection_event_records_its_source_app_for_the_scene_probe | 选区事件把来源应用记给场景探针 | 给定进程号映射含外部连接的假树与注入的场景记录闭包，当广播一条选区事件，则监听线程把连接名解析出的进程号连同自身标记喂给记录入口（进程名解析住场景探针侧） | 2026-12-30 |
| an_own_connection_event_records_self_but_never_reaches_the_queue | 自身连接事件记槽不触发 | 给定进程号映射为本进程的假树与注入的场景记录闭包，当广播一条自身连接事件，则记录闭包收到进程号加自身为真、触发队列保持为空（记槽与触发过滤互不影响） | 2026-12-30 |
| an_unresolvable_source_records_no_pid_for_the_scene_probe | 查不到进程号的来源按空记录 | 给定进程号映射为空的假树与注入的场景记录闭包，当广播一条选区事件，则记录闭包收到空进程号与自身为假（探针侧按无来源覆盖共享槽） | 2026-12-30 |
| a_signal_without_a_source_connection_never_reaches_the_queue | 无发送方信号不进队列 | 给定无发送方与带发送方两条按序广播的选区事件，当订阅端到端驱动，则只有带发送方的一条以来源封包进队列 | 2026-12-29 |
| a_dead_a11y_bus_leaves_the_source_absent_with_a_cold_flag | 死总线交回缺席且降级标志保持冷 | 给定死对端内存流的订阅构造器，当装配选区停顿提供方，则手势源交回空、降级标志不置真（启动失败与运行中失效语义随脚手架）且留警告痕 | 2026-12-29 |

### `crates/gloss-platform/src/linux/instance.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| a_dead_or_missing_session_bus_degrades_to_primary | 会话总线不可用降级主实例且不持连接 | 给定死对端内存流构造器与缺构造器两态，当 `claim_on`，则一律判主实例且不持会话连接（降级路径起得来、不协调，失败上抛与误判副实例都被拦下） | 2026-12-26 |
| non_queued_replies_decide_the_role | 不排队占名答复映射角色 | 给定不排队占名的四种答复（取到主属主、已是属主、名已被占、排队中），当答复映射，则前两者判主实例、后两者判副实例（宁可多退一次，不并存） | 2026-12-26 |
| a_registered_handler_runs_on_activation | 登记的激活回调在激活分发时执行 | 给定留空位后登记的回调槽，当激活方法被调用，则登记的回调恰执行一次（激活服务形状：认领时挂对象、登记时填回调，不经总线的分发半边） | 2026-12-26 |
| instance_roles_round_trip_on_real_session_bus | 真总线主副角色与激活回程 | 给定真会话总线上先后认领的两守卫（带测试后缀总线名），当首者登记回调、次者请求现身，则角色呈主副两态且首者回调被触发——需会话总线在场的开发机或人工清单执行（带 `--ignored` 标记，不进持续集成） | 2026-12-26 |

### `crates/gloss-platform/src/linux/locale.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| lc_messages_overrides_lang | 消息语言标记压过基础语言标记 | 给定消息语言标记 `zh_CN.UTF-8` 与基础语言标记 `en_US.UTF-8` 两路取值，当 `preferred_language`，则取消息语言标记剥后缀的 `zh_CN`，档位映射落中文档位 | 2026-12-26 |
| lang_applies_when_lc_messages_is_missing | 基础语言标记兜底 | 给定消息语言标记缺席而基础语言标记在场 `zh_CN.UTF-8`，当 `preferred_language`，则取基础语言标记剥后缀的 `zh_CN` | 2026-12-26 |
| lc_all_overrides_both_other_sources | 整体覆盖标记压过其余两路 | 给定整体覆盖标记 `ja_JP.UTF-8`、消息语言标记 `zh_CN` 与基础语言标记 `en_US` 三路取值，当 `preferred_language`，则取整体覆盖标记剥后缀的 `ja_JP` | 2026-12-26 |
| empty_values_are_treated_as_unset | 空串按缺席处理 | 给定含空串的取值组，当 `preferred_language`，则空串一路被跳过落到下一路、三路全空返回缺席 | 2026-12-26 |
| encoding_and_modifier_suffixes_are_stripped | 编码与修饰后缀剥除 | 给定带编码后缀 `zh_CN.UTF-8` 与修饰后缀 `zh_CN@pinyin` 的取值，当 `preferred_language`，则各取语言标识 `zh_CN` | 2026-12-26 |
| bare_language_codes_pass_through_unmapped | 裸语言代码原样通过 | 给定裸语言代码 `zh` 一路在场，当 `preferred_language`，则原样返回不剥不改 | 2026-12-26 |
| missing_or_non_language_names_fall_to_the_english_locale | 非语言标识与全缺回落英文档位 | 给定非语言标识 `C` 与 `POSIX`、三路全缺两组入参，当映射进共享层档位映射，则一律落英文档位 | 2026-12-26 |

### `crates/gloss-platform/src/linux/scene.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| proc_image_name_survives_full_path_extraction | 可执行文件路径取末段去扩展名 | 给定正斜杠整路径、深层整路径、裸名、多点文件名与尾分隔符路径五例，当 `image_name`，则依次取到文件名与去扩展名进程名、尾分隔符返回空 | 2026-12-26 |
| scene_probe_facts_have_secure_input_off_and_optional_front_app | 探针快照安全输入恒关且前台应用可缺席 | 当读一次场景事实，则安全输入态恒为假，报告出的前台应用（如在场）至少带一个可用标识 | 2026-12-26 |
| unsupported_sessions_report_no_front_app | 档位外交回空事实 | 给定档位不支持的会话画像，当读一次前台应用，则返回空事实（不出假查询） | 2026-12-30 |
| wayland_front_app_follows_the_recorded_source | Wayland 档前台应用随最近一次记录的来源 | 给定共享槽的记录入口与 Wayland 档分派，当先读一次、再记入本进程进程号、随后记入空进程号各读一次，则初始为空事实、记入后前台应用带自身标记与可执行文件名、清空后回到空事实（监听线程写槽、探针只读） | 2026-12-30 |
| the_recorded_process_maps_to_both_identities_and_self_flag | 记录的进程名映射两路标识并携带自身标记 | 给定记录的进程名与自身标记，当映射为前台应用，则套标识填可执行文件名、名称填去扩展名进程名、自身标记原样携带（语义与 X11 档一致） | 2026-12-30 |
| a_cleared_slot_reports_no_front_app | 无记录映射空事实 | 给定空槽，当映射为前台应用，则返回空事实（无来源不伪造应用） | 2026-12-30 |
| the_slot_keeps_only_the_latest_source | 共享槽只留最近一次来源 | 给定空槽与两次记录，当逐次记录后读最近来源，则初始为空、首次记录生效、再次记录整体替换（含自身标记） | 2026-12-30 |
| an_unresolvable_source_clears_the_slot | 解析不出的来源清空共享槽 | 给定已记录来源的槽，当记录一条空进程名，则最近来源变回空（不沿用上一次的应用名冒充本次来源） | 2026-12-30 |
| the_own_process_image_resolves_by_pid | 进程号解析进程名 | 给定本进程进程号、空进程号与无进程表条目的进程号三例，当解析进程名，则本进程解出非空名、其余返回空 | 2026-12-30 |

### `crates/gloss-platform/src/linux/selection/atspi.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| a_selected_range_is_read_from_the_focused_element | 焦点元素的选中范围如实读出 | 给定假树上活动应用进程号对上表且焦点元素带选中范围，当读取一次，则产物为所选文本且进程号查询恰一次 | 2026-12-28 |
| a_repeated_read_validates_the_last_hit_with_a_single_state_query | 命中引用复用只付一次状态查询 | 给定首读命中的读取器与同一假树，当再读一次，则产物同为所选文本、状态查询恰增一、遍历取子与进程号查询零增长、文本三连调用恰增三 | 2026-12-28 |
| a_collapsed_range_reports_selection_empty | 折叠范围按空选区语义上抛 | 给定焦点元素的选中起止相等，当读取一次，则上抛空选区错误（组合通道走让渡补读） | 2026-12-28 |
| a_focused_element_without_selections_reports_selection_empty | 无选中清单按空选区语义上抛 | 给定焦点元素应答选中清单为零，当读取一次，则上抛空选区错误（折叠点击的真实状态，先行实测口径） | 2026-12-28 |
| a_selection_over_the_byte_ceiling_is_withheld_without_a_text_query | 超限选区不取不存 | 给定焦点元素报出超出共享选区字节上限的偏移跨度，当读取一次，则上抛读取不可用且取文本调用恰为零 | 2026-12-28 |
| an_absent_active_window_answers_unavailable_without_bus_traffic | 活动窗口缺席不发起总线调用 | 给定活动窗口进程号缺席，当读取一次，则上抛读取不可用且假树调用计数为零 | 2026-12-28 |
| an_active_window_without_an_application_reports_unavailable | 活动应用对不上如实上抛 | 给定总线假树无应用与活动窗口进程号匹配，当读取一次，则上抛读取不可用 | 2026-12-28 |
| a_denied_process_lookup_leaves_the_application_unmatched | 进程号被拒按对不上处理 | 给定总线守护进程假服务对活动应用的总线名拒绝应答进程号，当读取一次，则上抛读取不可用（标签不足场景落兜底，对应人工项） | 2026-12-28 |
| a_tree_without_a_focused_element_reports_unavailable | 树内无焦点如实上抛 | 给定假树全树无焦点状态，当读取一次，则上抛读取不可用 | 2026-12-28 |
| a_focused_element_without_the_text_interface_reports_unavailable | 焦点无文本接口归一读取不可用 | 给定焦点元素只挂可访问接口不挂文本接口，当读取一次，则上抛读取不可用且总线调用在计数（失败来自接口缺席而非跳过读取） | 2026-12-28 |
| a_failing_branch_is_skipped_and_the_traversal_still_finds_the_focus | 失败子枝出局不弃全树 | 给定假树上一子枝取子必败（旧式接口应答错误）而另一子枝含焦点选区，当读取一次，则产物为所选文本且失败枝经按索引兜底后出局（枝级容错不弃全树遍历） | 2026-12-28 |
| the_cached_hit_never_pays_for_the_active_window_lookup | 命中快路不付活动窗口查询 | 给定首读命中的读取器与同一假树，当二读以计数闭包取活动进程号，则产物同为所选文本且进程号闭包恰触发一次（命中校验不触 X11 连接） | 2026-12-28 |
| the_connect_deadline_stays_within_the_read_wall_and_the_fixed_cap | 建立期限并入读墙钟与固定上限 | 给定新构造的遍历预算，当取连接建立的截止时刻，则不越过读墙钟与固定上限两者（地址解析、会话询问与建连共享同一截止时刻，总读取时长不越共享读等待预算） | 2026-12-28 |
| a_stale_hit_is_dropped_and_the_read_still_relocates_the_focus | 命中引用失效即作废并重走遍历 | 给定首读命中后焦点易主的另一假树，当再读，则上抛读取不可用、回到原假树再读则重新取到文本且遍历调用增长（作废生效） | 2026-12-28 |
| the_traversal_stops_at_the_call_budget | 调用次数预算裁住定位 | 给定单次调用的自定预算实例，当读取一次，则上抛读取不可用且总线调用恰一（预算末次调用后即止） | 2026-12-28 |
| an_expired_budget_answers_without_any_calls | 过期预算零调用作答 | 给定墙钟已过的自定预算实例，当读取一次，则上抛读取不可用且假树调用计数为零（计时断言不进测试，过期即时点可判） | 2026-12-28 |
| the_read_window_plus_one_call_stays_within_the_shared_read_budget | 墙钟口径落在共享读等待预算内 | 给定遍历墙钟窗口与单次调用时限两常量，当求和，则不越过共享读等待预算且两半均为正（最坏读取一次满时限调用仍在线内） | 2026-12-28 |

### `crates/gloss-platform/src/linux/selection/clipboard.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| snapshot_keeps_readable_text_verbatim（clipboard） | 可读文本快照原样保全 | 给定可读文本的板面读取结果，当快照判定，则保全为文本快照 | 2026-12-28 |
| a_textless_board_is_preserved_as_png_bytes | 无文本板面保图片目标字节 | 给定无文本与预置图片目标（image/png）字节的假显示服务，当快照判定，则保全为图片快照（原字节） | 2026-12-28 |
| an_empty_board_is_preserved_as_empty | 空板按空板保全 | 给定无文本且无人占归属的假显示服务，当快照判定，则保全为空板快照（恢复轮清板，空板不再是兜底的放弃理由） | 2027-01-01 |
| a_board_with_nothing_preservable_declines_the_round | 有主而无文本无图弃轮 | 给定无文本、他人占归属且目标清单无图片目标的假显示服务，当快照判定，则交回空（有主内容保全不了就不注入） | 2027-01-01 |
| an_unqueryable_owner_is_not_assumed_empty | 属主判不出不冒充空板 | 给定图片目标缺席的读取结果，当属主查询分别交回缺席、在场与（图片在手时）不被咨询三种形态，则属主缺席与在场都交回空、图片在手时不问属主直接保全图片 | 2027-01-01 |
| a_failed_image_read_declines_without_consulting_the_owner | 图片读失败不问属主 | 给定图片读取失败的结果与一问即恐慌的属主闭包，当保全判定，则交回空且属主闭包不被调用 | 2027-01-01 |
| a_failed_text_read_declines_the_round | 文本读失败弃轮 | 给定内容缺席之外形态的板面读取失败，当快照判定，则交回空（板面状态不明不注入） | 2026-12-28 |
| an_oversize_or_unavailable_image_declines_the_round | 图片超限判弃轮 | 给定无文本且图片目标超单次回复上限的假显示服务，当快照判定，则交回空（超限内容不保全） | 2026-12-28 |
| an_undecodable_snapshot_declines_the_restore | 不可解码快照还原失败 | 给定不可解码的图片快照字节，当还原一次，则还原失败轮无写盘数 | 2026-12-28 |
| a_sentinel_readback_declines_the_round | 读回哨兵占位串按未复制拒轮 | 给定读回等于哨兵占位串、读回真实选区与失败轮三种结果，当读回防线判定，则占位串轮上抛读取不可用（外部组件抢注边界）、其余原样通过 | 2026-12-28 |
| the_x11_tier_gate_never_consults_the_active_window_answer | X11 档档位闸门不消费活动窗口答复 | 给定会话档判 X11 档与活动窗口在场、缺席与查询失败三种查询结果，当注入档位闸门判定，则一律放行且查询结果不参与判定（X11 档所有窗口都是 X11 窗口） | 2026-12-30 |
| the_wayland_tier_injects_only_over_an_active_x11_window | Wayland 档只对活动 X11 窗口注入 | 给定会话档判 Wayland 档与活动窗口在场与缺席两种查询结果，当注入档位闸门判定，则在场放行、缺席上抛平台未支持——原生 Wayland 窗口持焦点时活动窗口属性取零（实测记录 S3（d）），注入到不了目标就不注入 | 2026-12-30 |
| an_unresolvable_active_window_surfaces_the_query_failure | 活动窗口查询失败原样上抛 | 给定会话档判 Wayland 档与查询失败的查询结果，当注入档位闸门判定，则原样上抛查询失败（焦点判不了不冒充原生窗口） | 2026-12-30 |
| the_unsupported_tier_declines_the_injection | 档位外不注入 | 给定会话档判不支持的档位，当注入档位闸门判定，则上抛平台未支持 | 2026-12-30 |
| a_terminal_front_app_declines_the_injection_before_any_keyboard | 终类前台应用先行拒绝注入 | 给定会话档与终类前台（gnome-terminal-server），连同其大小写不同写法与 Wayland 档变体，当注入档位闸门判定，则上抛平台未支持——终类把复制键序当中断信号，不占归属不触键盘 | 2027-01-01 |
| a_non_terminal_front_app_keeps_the_injection | 名单外前台照常注入 | 给定名单外进程名前台（firefox）与形似终类但不在名单的名字，当注入档位闸门判定，则放行——保守名单不误伤 | 2027-01-01 |
| an_unresolvable_front_app_does_not_block_the_injection | 前台解析不出不拦截 | 给定前台进程名缺席，当注入档位闸门判定，则放行（读不到事实不升级成拦截） | 2027-01-01 |

### `crates/gloss-platform/src/linux/selection/primary.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| a_fresh_primary_selection_is_adopted | 按压之后的主选区变更被直读采纳 | 给定手势按压槽为 400 且假显示服务以时间戳 500 占主选区归属并预置文本，当直读，则返回预置文本（本次手势的选区） | 2027-01-02 |
| a_primary_selection_older_than_the_gesture_declines_as_empty | 手势之前的陈旧主选区按空选区改道 | 给定按压槽为 2000 且主选区变更停在与 500，当直读，则上抛空选区（陈旧文本不采纳，链路落注入兜底） | 2027-01-02 |
| without_a_press_record_or_a_change_clock_the_gate_stays_open | 缺席事实不设覆盖门 | 给定无按压槽记录或无归属变化时刻而主选区有文本，当直读，则照常采纳（读不到事实不设门） | 2027-01-02 |
| an_absent_or_unreadable_answer_maps_to_the_chain_semantics | 缺席应答与断链各按链路语义上抛 | 给定无属主无应答与连接断裂两态，当各直读一次，则依次上抛空选区与读取不可用 | 2027-01-02 |

### `crates/gloss-platform/src/linux/session.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| an_x11_session_type_maps_to_the_x11_tier | X11 会话类型恒判 X11 档 | 给定会话类型取 X11 的判定入参，当 `detect`，则无论显示服务在场均判 X11 档（档位只由会话类型决定） | 2026-12-25 |
| an_unset_session_type_with_a_display_maps_to_the_x11_tier | 未声明会话类型而有显示服务判 X11 档 | 给定会话类型未设置且显示服务在场的判定入参，当 `detect`，则判 X11 档 | 2026-12-25 |
| a_wayland_session_type_with_a_display_maps_to_the_wayland_tier | Wayland 会话类型加显示服务判 Wayland 档 | 给定会话类型取 Wayland 且显示服务在场的判定入参，当 `detect`，则判 Wayland 档 | 2026-12-25 |
| a_wayland_session_type_without_a_display_is_unsupported | Wayland 会话类型而显示服务缺席判不支持 | 给定会话类型取 Wayland 且显示服务缺席的判定入参，当 `detect`，则判不支持 | 2026-12-25 |
| unrecognized_session_kinds_fall_to_unsupported | 其余形态判不支持 | 给定未声明会话类型且无显示服务、未知会话类型（`tty`）与空串三种判定入参，当 `detect`，则一律判不支持 | 2026-12-25 |

### `crates/gloss-platform/src/linux/shortcut.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| entry_text_carries_type_name_exec_icon_and_wm_class | 桌面项正文五行齐备 | 给定可执行文件路径与图标值，当 `entry_text`，则正文以桌面项头起，类型行、名行、目标行、图标行与窗口类标识行五行依序在场，名行取打包名 `Gloss`，目标行取整体引用的路径，窗口类标识行取类名常量 | 2026-12-26 |
| exec_paths_are_quoted_whole_and_escape_the_four_escapable_characters | 目标路径整体双引号包裹并转义四个可转义字符 | 给定普通路径与含空白、撇号、与号、括号、双引号、反斜杠、美元符、反引号八例保留字符路径，当 `quoted`，则一律整体双引号包裹，且双引号、反斜杠、美元符与反引号四字符反斜杠转义、其余保留字符字面保留 | 2026-12-26 |
| icon_value_falls_back_to_the_theme_name_when_the_png_is_missing | 图标缺席退主题图标名 | 给定同目录位图（PNG）缺席与在场两态，当 `icon_value`，则缺席取主题图标名、在场取位图绝对路径 | 2026-12-26 |
| write_entry_creates_the_file_then_stays_quiet_and_follows_moves | 入口幂等三态：首写、同文静默、换文跟随 | 给定临时目录中的应用入口路径，当依次首写、同文重写与换文重写，则首写落盘、同文重写静默且内容不变、换文重写跟随新文，且目录无临时文件残留 | 2026-12-26 |

### `crates/gloss-platform/src/linux/storage/secret.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| entry_attributes_carry_service_account_and_schema | 条目属性三路齐备 | 给定测试服务名与键名，当 `entry_attributes`，则属性含服务名、账户名与通用模式标记三路且恰三路（检索键与写入键同源） | 2026-12-26 |
| decode_round_trips_utf8_and_rejects_other_bytes_without_echoing_them | 解码回环且错误文本不回显字节 | 给定合法编码字节与非法字节两例，当 `decode`，则前者原样回环，后者上抛配置错误形态且错误文本不含原始字节（密钥红线） | 2026-12-26 |
| secret_round_trip_on_real_service | 真库密钥往返 | 给定测试服务名与测试键的真实密钥服务（Secret Service），当前置删除、读空、写、读回、覆盖写、读回新值、删除、读空八步，则步步如实——需会话总线在场的开发机或人工清单执行（带 `--ignored` 标记，不进持续集成） | 2026-12-26 |

### `crates/gloss-platform/src/linux/x11/input.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| translation_carries_only_left_button_presses_and_releases | 原始事件翻译只认左键按下与释放 | 给定左键与非左键（明细二）的原始按钮按下与释放事件，当翻译，则左键两事件换算出按压动作与服务器时长、非左键一律不进手势通道 | 2026-12-27 |
| subscription_registers_raw_button_events_for_all_master_devices | 订阅登记全主设备的原始按钮事件 | 给定内存双工流上的假显示服务（输入扩展在场），当装配订阅并以同步校验收尾，则登记请求落在根窗口、设备标识取全部主设备、掩码恰含原始按下与释放两事件 | 2026-12-27 |
| an_absent_input_extension_fails_creation | 输入扩展缺席创建失败 | 给定输入扩展缺席的假显示服务，当装配订阅，则同步交回协议失败（共享脚手架据此打建立失败日志并交回空手势源） | 2026-12-27 |
| an_injected_drag_release_yields_the_selection_gesture | 注入拖选释放产出选择手势 | 给定经共享监听装配入口组装的订阅源与逐次给出坐标的指针应答队列，当注入左键原始按下与释放，则产出恰一个手势且锚点取释放时的指针查询值、手势判定状态机零改动复用 | 2026-12-27 |
| non_left_button_events_never_trigger | 非左键事件不触发 | 给定注入右键（明细二）原始按下与释放的订阅源，当轮询，则无手势产出 | 2026-12-27 |
| a_dropped_connection_sets_the_degraded_flag | 连接断开置降级标志 | 给定装配成功的订阅源，当假显示服务断开连接，则宿主相退出且降级标志异步置真 | 2026-12-27 |

### `crates/gloss-platform/src/linux/x11/mod.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| first_u32_reads_the_leading_four_bytes_in_native_order | 四字节取值按本机字节序取首值 | 给定本机字节序编码的无符号三十二位整数及其双份拼接字节，当 `first_u32`，则各取到首份整数值 | 2026-12-26 |
| absent_or_misshapen_values_read_as_absent | 空与残值读作缺席 | 给定空字节与三字节残值，当 `first_u32`，则一律返回缺席（探针按无事实放行的输入面） | 2026-12-26 |
| the_active_window_reads_the_root_property_value | 活动窗口读根窗口属性值 | 给定内存双工流上预置活动窗口属性的假显示服务，当活动窗口查询，则读回预置窗口号 | 2026-12-30 |
| a_zero_active_window_reads_as_absent | 零值活动窗口读作缺席 | 给定预置零值活动窗口属性的假显示服务，当活动窗口查询，则交回缺席——原生 Wayland 窗口持焦点时属性取零（实测记录 S3（d）），零值同缺席 | 2026-12-30 |
| an_absent_active_window_property_reads_as_absent | 属性缺席读作缺席 | 给定活动窗口属性缺席的假显示服务，当活动窗口查询，则交回缺席 | 2026-12-30 |

### `crates/gloss-platform/src/linux/x11/selection/mod.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| assembly_completes_the_handshake_and_resolves_the_selection_atoms | 内存流握手装配成功且原子对齐 | 给定套接字对内存双工流上的假显示服务，当装配选区宿主并以假服务预置含图片目标的目标清单做一次有图判定与一次归属累计读数，则判定为真且累计读数为零（握手、原子登记与窗口装配全部成立） | 2026-12-26 |
| every_ownership_claim_advances_the_cumulative_count | 每次占归属恰计一条 | 给定装配好的选区宿主，当假显示服务同窗口连续两次占归属再放弃归属，则累计读数依次为二与三（同窗口重复占归属与放弃归属各计一条，对应实测记录 S8） | 2026-12-26 |
| our_own_sentinel_claim_stays_ledger_neutral_and_lands_on_the_server | 自身占归属账目中性且到达服务器 | 给定装配好的选区宿主，当哨兵占归属，则累计读数不变且服务器收到宿主窗口占剪贴板归属的请求（账目口径：自身占归属不计数，协议面确实占上） | 2026-12-28 |
| clipboard_held_is_true_only_while_the_sentinel_still_owns_the_board | 持板判定跟随现属主与哨兵在位 | 给定装配好的选区宿主，当先无占归属、哨兵占归属、他人占归属、再占归属后放弃归属，则持板判定依次为假、真、假、假（归属离开自己或板被放弃都不算持板） | 2027-01-01 |
| clipboard_owner_present_follows_the_live_selection_owner | 有主判定跟随现属主 | 给定装配好的选区宿主，当无人占归属、他人占归属再放弃归属，则有主判定依次为假、真、假（空板与有主板的判据） | 2027-01-01 |
| the_sentinel_answers_a_targets_request_with_the_text_targets | 哨兵应答目标清单 | 给定哨兵在位的选区宿主与注入的目标清单取用，当宿主消费事件，则请求者属性收到文本两目标的目标清单且应答通知带原属性 | 2026-12-28 |
| the_sentinel_answers_text_requests_with_the_sentinel_bytes | 哨兵应答文本取用 | 给定哨兵在位的选区宿主与注入的文本目标取用，当宿主消费事件，则请求者属性收到哨兵字节 | 2026-12-28 |
| unknown_targets_and_a_lost_ownership_refuse_without_writes | 未知目标与归属旁落拒答 | 给定哨兵在位时取未知目标、归属旁落后再取文本两步，当宿主消费事件，则两步都无属性写入且应答通知属性置空 | 2026-12-28 |
| has_image_follows_the_targets_list_membership | 有图判定跟随目标清单成员 | 给定假显示服务预置含图片目标、不含图片目标与拒绝应答三种清单形态，当各做一次有图判定，则依次为真、假与假 | 2026-12-26 |
| targets_beyond_one_reply_are_not_an_image | 清单超单次回复上限判无图 | 给定假显示服务预置带剩余字节数的目标清单，当有图判定，则为假（清单不完整不作图像依据） | 2026-12-26 |
| a_png_round_trip_returns_the_preset_bytes | 图片目标往返取回预置字节 | 给定假显示服务预置两像素见方的便携式网络图形（PNG）字节，当按共享读等待预算读一次图片目标，则返回预置的原字节 | 2026-12-26 |
| an_incr_reply_is_judged_unavailable | 大块传输（INCR）应答判图片不可用 | 给定假显示服务把图片目标应答编排为大块传输（INCR），当读一次图片目标，则上抛图片不可用错误形态（不做分块续传） | 2026-12-26 |
| a_property_beyond_one_reply_is_judged_unavailable | 超单次回复上限的属性判图片不可用 | 给定假显示服务把图片目标应答编排为带剩余字节数的截断属性，当读一次图片目标，则上抛图片不可用错误形态 | 2026-12-26 |
| a_refused_or_empty_target_delivers_nothing | 属主拒绝与空属性判交付不出 | 给定假显示服务对图片目标拒绝应答与预置空属性两态，当各读一次图片目标，则一律返回空读取（共享层留警告痕的交付不出路） | 2026-12-26 |
| a_silent_owner_exhausts_the_wait_budget | 无应答属主耗尽等待预算 | 给定假显示服务对图片目标不应答且等待预算取零，当读一次图片目标，则预算即耗尽并返回空读取（等待节奏不进计时断言） | 2026-12-26 |
| the_last_counted_notify_stamps_its_server_timestamp | 计入的归属通知记下服务器时间戳 | 给定装配好的选区宿主，当无占归属、假显示服务以时间戳 700 与 900 先后占归属、再以缺省占归属，则最近变化时刻依次为空、700、900 与装置缺省 | 2027-01-01 |
| a_primary_claim_stamps_its_own_clock_without_touching_the_clipboard_ledger | 主选区占归属只记自己的变化时刻 | 给定装配好的选区宿主，当假显示服务以时间戳 320 占主选区归属、再占剪贴板归属，则主选区变化时刻为 320 且剪贴板累计数依次为零与一、剪贴板变化时刻不受主选区影响 | 2027-01-02 |
| a_primary_utf8_reply_returns_the_text | 主选区直读取回预置文本 | 给定假显示服务预置主选区文本目标的字节，当按共享读等待预算直读一次，则返回预置文本 | 2027-01-02 |
| a_primary_reply_beyond_the_direct_shape_or_not_utf8_delivers_nothing | 超直传形态或编码无效的主选区应答判交付不出 | 给定假显示服务预置截断属性、其余类型应答、无效字节、空文本与拒绝应答五种形态，当各直读一次，则一律交付不出 | 2027-01-02 |
| a_late_reply_from_the_other_selection_is_not_claimed_by_the_next_read | 迟到的跨选区应答不被下一次转换错认 | 给定假显示服务先投递带本宿主属性原子但选区原子为主选区之外的迟到应答、再预置主选区文本，当直读一次，则错配应答被丢弃、真实应答照常认领返回文本 | 2027-01-02 |

### `crates/gloss-platform/src/linux/x11/selection/transfer.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| atom_lists_parse_native_order_words | 清单字节按本机字节序切词 | 给定本机字节序编码的两个词与三字节残值，当解析清单，则前者得两词、后者残词丢弃得空 | 2027-01-02 |

### `crates/gloss-platform/src/linux/x11/test.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| copy_sequence_presses_the_modifier_first_and_releases_it_last | 复制键序先按修饰键后放修饰键 | 给定四步复制键序与各步失败位置，当取逆序补放清单，则失败点之前的按下键按逆序在列（另两个平台的同款口径） | 2026-12-28 |
| injection_runs_the_four_step_sequence_with_the_resolved_keycodes | 注入按解析键码走满四步 | 给定假显示服务预置含控制键与复制文本键的键表，当注入复制快捷键，则伪造事件恰为修饰键按下、复制键按下、复制键释放、修饰键释放 | 2026-12-28 |
| keysym_resolution_scans_every_column_of_the_keymap | 键值解析扫全部列 | 给定假显示服务把复制文本键摆在第二列的键表，当注入复制快捷键，则解析落该键值所在键码（跨组解析） | 2026-12-28 |
| an_unresolvable_c_keysym_declines_before_any_injection | 键值解析不出先行弃注入 | 给定键表不含复制文本键的假显示服务，当注入复制快捷键，则上抛平台未支持且伪造事件为零（未支持布局不触用户键盘） | 2026-12-28 |
| a_failed_injection_step_releases_the_pressed_keys_in_reverse | 单步失败逆序补放 | 给定假显示服务对第二步伪造回坏值错误，当注入复制快捷键，则上抛读取不可用且已按下的修饰键补放释放 | 2026-12-28 |
| keycodes_resolve_from_the_first_matching_keycode_in_map_order | 键码取键表序首个命中 | 给定键值分布在不同键码各列的键表与残列形态，当解析目标键值，则取键表序首个命中的键码、残列与零列宽返回缺席 | 2026-12-28 |
| the_claim_step_runs_after_resolution_and_before_the_first_injection | 归属动作先于键序且在解析后 | 给定假显示服务与记录动作时刻的归属闭包，当注入复制快捷键，则闭包恰调一次且调用时伪造事件计数为零、其后伪造事件满四步 | 2026-12-28 |
| a_failed_claim_skips_the_injection | 归属动作失败即弃键序 | 给定交回失败的归属闭包，当注入复制快捷键，则上抛闭包错误且伪造事件为零 | 2026-12-28 |
| the_gate_runs_before_any_server_traffic_and_the_claim | 注入闸门先于服务器往来与归属动作 | 给定预置键表的假显示服务与记录次序的闸门与归属闭包，当注入复制快捷键，则闸门先于归属动作运行且扩展协商在闸门之后恰一次（地点先于手段） | 2026-12-30 |
| a_declining_gate_declines_before_negotiation_claim_and_injection | 注入闸门拒绝即弃且零副作用 | 给定交回平台未支持的注入闸门与记录归属动作的闭包，当注入复制快捷键，则上抛平台未支持且扩展协商、归属动作与伪造事件三者皆零（闸门拒绝不触用户键盘与剪贴板归属） | 2026-12-30 |

### `crates/gloss-platform/src/macos/appearance/icon.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| install_reports_an_error_off_the_main_thread | 非主线程安装图标报错 | 给定非主线程调用与坏位图（PNG）字节，当 `install`，则不 `panic` 且如实返回 `Err` | 2026-10-30 |

### `crates/gloss-platform/src/macos/clipboard/image.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| png_and_tiff_flavors_decode_to_png | 标记图像（TIFF）与位图（PNG）双风格映射后解码出位图（PNG） | 给定同一宽高各 2 像素的透明像素（RGBA）位图（PNG）与标记图像（TIFF）编码字节，当映射与 `decode_to_png`，则各自产出可解码回宽高各 2 像素的位图（PNG） | 2026-11-14 |

### `crates/gloss-platform/src/macos/events/mod.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| commands_are_consumed_in_order_then_thread_exits | 命令按序消费线程干净退出 | 给定 16 条命令，当事件线程消费，则按序产出、`Sender` `drop` 后线程退出且无多余事件 | 2026-09-19 |
| late_commands_are_still_consumed | 晚到命令仍被消费 | 给定跨定时器周期（60 毫秒）晚到的命令，当消费，则仍被处理 | 2026-09-19 |
| sources_are_polled_and_forwarded | 事件源轮询转发 | 给定事件源每轮抽干，当 `tick`，则产出经 `sink` 送平台通道、命令照常消费 | 2026-09-19 |
| panicking_handler_does_not_kill_thread | 处理器 `panic` 不杀线程 | 给定会 `panic` 的命令处理器，当处理，则 `panic` 被拦截、后续命令照常消费 | 2026-09-19 |
| panicking_source_does_not_kill_thread | 事件源 `panic` 不杀线程 | 给定首轮 `panic` 的事件源，当轮次推进，则线程存活、后续轮次照常抽干 | 2026-09-19 |

### `crates/gloss-platform/src/macos/events/mouse.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| keyboard_events_are_never_subscribed | 键盘事件永不订阅 | 给定生产订阅掩码与 `classify`，当断言，则只有左键按下、抬起两位、键盘、滚轮、`flags` 各位不置（回归护栏） | 2026-09-19 |
| spawn_resolves_synchronously_and_startup_failure_stays_off_the_flag | `tap` 启动同步可知且失败不置运行中标志 | 给定真实 `tap` 启动（结果随测试机授权而异），当 `spawn` 返回，则立即返回且启动失败不经 `degraded` 标志表达（标志只属运行中失效） | 2026-10-06 |

### `crates/gloss-platform/src/macos/instance.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| claim_reports_primary_without_activation_path | 占位守卫恒为主实例且激活面无操作 | 给定恒为主实例的守卫，当认领、登记激活回调并请求现身，则认领恒返回主实例、两调用如实返回成功（占位契约：副实例不存在，真实单实例属显式非目标） | 2026-12-26 |

### `crates/gloss-platform/src/macos/ffi/carbon.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| secure_input_query_links_and_answers_consistently | 安全输入查询可链接且自洽 | 给定真实系统，当连续查询两次安全输入，则两次一致——不断言系统的当前取值（那是环境事实），只要 `Carbon` 框架没链上或符号对不上，链接期就红 | 2026-09-26 |

### `crates/gloss-platform/src/macos/ffi/cf.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| cf_string_round_trips_back_to_utf8 | `CFString` 往返回环 | 给定 `C` 字符串，当构造 `CFString` 再转回（Rust）字符串，则内容逐字一致（含非 `ASCII`） | 2026-09-23 |
| string_from_rejects_non_string_objects | 非 `CFString` 拒绝转换 | 给定 `CFData`，当按字符串转换，则返回 `None`（先验类型） | 2026-09-23 |
| string_from_respects_the_byte_ceiling | 字节上界起作用 | 给定远低于所需的字节上界，当转换，则返回 `None` | 2026-09-23 |
| empty_cf_string_converts_to_empty_rust_string | 空串转换 | 给定空 `CFString`，当转换，则得到空（Rust）字符串而非 `None` | 2026-09-23 |

### `crates/gloss-platform/src/macos/menu.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| menu_install_degrades_off_the_main_thread | 菜单装配离主线程降级 | 给定非主线程测试线程，当调 `install`，则返回 `false` 且不装菜单 | 2026-10-29 |

### `crates/gloss-platform/src/macos/permissions.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| armed_watch_fires_once_then_disarms | 授权落定只产出一次并解除武装 | 给定武装的观察器与先拒后准的授权序列，当按查询间隔 `poll_at`，则落定时恰返回一次 `true`，此后解除武装不再查询 | 2026-10-09 |
| unarmed_watch_never_queries | 未武装观察器不查询 | 给定预检已就绪（未武装）的观察器，当 `poll_at`，则恒 `false` 且授权查询闭包不被调用 | 2026-10-09 |
| queries_are_throttled_to_the_interval | 真实查询按间隔节流 | 给定武装观察器，当以半个间隔与整间隔推进 `poll_at`，则半个间隔跳过查询、整间隔才再次查询 | 2026-10-09 |
| a_poll_exactly_at_the_interval_queries | 恰到间隔的轮询放行查询 | 给定上轮查询后恰过一个完整间隔，当 `poll_at`，则再次执行真实查询 | 2026-10-09 |

### `crates/gloss-platform/src/macos/scene.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| scene_probe_answers_with_a_coherent_snapshot | 场景探针给出一致快照 | 给定真实系统，当读一次场景事实，则若报出前台应用则其身份字段非空（不断言安全输入取值——那是环境事实，任何进程持有它都会变） | 2026-09-26 |

### `crates/gloss-platform/src/macos/selection/accessibility.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| untrusted_maps_to_accessibility_denied | 未授权一律映射拒绝 | 给定未授权进程的取值结果，当 `interpret` 映射，则一律 `AccessibilityDenied` | 2026-09-19 |
| selected_text_passes_through_verbatim | 选中文本原样透传 | 给定读到的选中文本（含纯空白），当映射，则原样透传不裁剪 | 2026-09-19 |
| an_empty_selection_is_empty_but_a_missing_value_stays_unavailable | 空选区与读不到分开建档 | 给定空串与 `None`（超上限、非字符串），当映射，则前者 `SelectionEmpty`（没选东西）、后者 `SelectionUnavailable`（选了但读不动，兜底仍值得一试）；`NoValue` 归前者 | 2026-09-30 |
| api_disabled_after_trusted_check_maps_to_denied | 授权后（API）禁用仍映射拒绝 | 给定授权后 `AX` 报 `APIDisabled`，当映射，则仍是 `AccessibilityDenied` | 2026-09-19 |
| adjacent_error_codes_are_told_apart | 相邻错误码区分 | 给定相邻的负数错误码 25211（`APIDisabled`）与 25212（`NoValue`），当映射，则前者 `Denied`、后者 `SelectionEmpty`（错一位语义就反转） | 2026-09-30 |
| other_ax_errors_map_to_unavailable | 其余 `AX` 错误映射不可用 | 给定负数错误码 25206、25213、25200，当映射，则归 `SelectionUnavailable` | 2026-09-19 |

### `crates/gloss-platform/src/macos/selection/activation.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| chromium_family_frameworks_are_recognized | `Chromium` 家族框架名被识别 | 给定 `Electron/Chrome/Brave/CEF` 形态的框架名，当 `is_chromium_family`，则一律识别为 `Chromium` 宿主 | 2026-10-12 |
| unrelated_frameworks_are_not_chromium | 无关框架不误判 | 给定空目录与 `Mantle/Squirrel/ReactiveObjC` 等第三方框架及缺“空格加 `Framework`”后缀的条目，当 `is_chromium_family`，则一律不判为 `Chromium` 宿主 | 2026-10-12 |
| the_ledger_settles_definitive_verdicts_exactly_once | 确定性结论只记账一次 | 给定默认记账表，当 `settle` 某 `pid` 后再查，则该 `pid` 本会话不再待评估 | 2026-10-12 |
| an_unsettled_pid_stays_pending_for_the_next_gesture | 未记账的 `pid` 保持待评估 | 给定默认记账表与未曾 `settle` 的 `pid`，当反复查询 `is_pending`，则始终待评估（注入瞬时失败不锁门，下一手势自然重试） | 2026-10-12 |
| a_rescued_pid_is_marked_for_rewake | 唤醒常客按 `pid` 记账 | 给定默认记账表，当 `settle` 并 `mark_rescued` 某 `pid`，则该 `pid` 不再待评估且成为唤醒常客（重注入放行），其它 `pid` 不受影响 | 2026-10-16 |

### `crates/gloss-platform/src/macos/selection/clipboard.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| injection_failure_releases_every_pressed_key_in_reverse | 注入失败按已按下键逆序补放 | 给定复制快捷键序列（修饰键按下 → `C` 按下 → `C` 释放 → 修饰键释放），当分别在第 1 至 4 个事件失败，则补放列表依次为空、`[modifier]`、`[C, modifier]`、`[C, modifier]`（逆序；重复 `key-up` 幂等） | 2026-10-17 |

### `crates/gloss-platform/src/macos/storage/keychain.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| racing_first_reads_settle_on_the_cached_value | 并发首读共享同一次未命中 | 给定不存在条目的全新实例（空缓存直逼未命中路径）与 4 线程并发 `get`，当首读竞赛，则全部读到一致结果、不悬挂，且底层读恰好 1 次（测试构建的读计数接缝：首读按 `key` 过闸门串行，授权框阻塞期间并发读者等缓存回填而非各撞一次授权框） | 2026-10-08 |

### `crates/gloss-platform/src/tray/menu.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| tray_icon_asset_decodes_into_the_brand_bitmap | 品牌资产解码为托盘位图 | 给定内嵌品牌 `PNG` 资产，当解码为原始位图，则尺寸为 256×256 且字节面为满 `RGBA` 覆盖 | 2026-11-07 |

### `crates/gloss-platform/src/tray/mod.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| a_failed_session_probe_reads_host_absent | 宿主探针失败按宿主缺席降级 | 给定指向已关闭对端的会话连接建造器与缺席的建造器两种取不到判据的形态，当判托盘宿主在场，则都返回假（判据缺失不出真值） | 2026-12-26 |

### `crates/gloss-platform/src/windows/clipboard/image.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| dib_dibv5_and_png_flavors_decode_to_png | 位图家族与位图（PNG）三风格映射后解码出位图（PNG） | 给定同一宽高各 2 像素的系统（Windows）布局位图（`CF_DIB`、`CF_DIBV5` 共用同一份设备无关位图（DIB）流）与位图（PNG）编码字节，当映射与 `decode_to_png`，则各自产出可解码回宽高各 2 像素的位图（PNG） | 2026-11-14 |
| dib_decode_keeps_row_order_and_channels | 合成文件头解码保行序与通道序 | 给定自下而上存储、蓝绿红透明字节序的两行测试位图（首存储行绿、末存储行蓝），当映射与 `decode_to_png`，则产物首行蓝、次行绿（行序与通道序端到端不翻转） | 2026-11-14 |
| dib_pixel_offset_covers_header_variants | 像素偏移公式覆盖信息头变体 | 给定版本 5（124 字节）、版本 4（108 字节）、基线 40 字节（无调色板）、基线加位域（掩码块随头）、8 位调色板（零色数取位深满额、声明色数优先）各一例，当 `dib_pixel_offset`，则偏移依次为头尺寸、头尺寸、头尺寸、头尺寸加 12、头尺寸加调色板字节 | 2026-11-07 |
| dib_pixel_offset_rejects_malformed_headers | 非法信息头整体拒算 | 给定截断头、核心 12 字节头、调色板字节溢出三例，当 `dib_pixel_offset`，则一律返回空（核心头不在支持面，溢出算术不出错值） | 2026-11-07 |
| dib_a_malformed_flavor_maps_to_a_read_failure | 非法位图家族交付按读取失败 | 给定截断到信息头中段的设备无关位图（DIB）流，当映射，则报 `ImageUnavailable`（位图文件头拒绝合成，读取失败变体随共享管线指引重新复制） | 2026-11-14 |

### `crates/gloss-platform/src/windows/events/mod.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| pump_commands_are_consumed_in_order_then_thread_exits | 泵线程按序消费后退出 | 给定真实泵线程与十六命令，当消费完后断开命令通道，则事件按序回传、线程退出且退出后无事件 | 2026-11-06 |
| pump_late_commands_are_still_consumed | 迟来命令仍被消费 | 给定泵线程在先批命令消费完后的新命令，当跨节拍再发一条，则新命令照常消费回传 | 2026-11-06 |
| pump_sources_are_polled_and_forwarded | 事件源轮询并转发 | 给定产出两事件的事件源，当泵节拍轮询，则两事件转发到平台通道且命令回传不受影响 | 2026-11-06 |
| pump_panicking_handler_does_not_kill_thread | 命令处理器恐慌不杀线程 | 给定首命令即恐慌的处理器，当连发两命令，则线程存活且第二条事件照常回传 | 2026-11-06 |
| pump_panicking_source_does_not_kill_thread | 事件源恐慌不杀线程 | 给定首拍即恐慌后自愈的事件源，当下拍产出事件，则线程存活且事件照常转发 | 2026-11-06 |

### `crates/gloss-platform/src/windows/events/mouse.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| hook_spawn_resolves_synchronously_and_startup_failure_stays_off_the_flag | 建立同步握手且启动失败不复位降级标志 | 当 `MouseSource::spawn`，则同步返回且降级标志为假（真机装真实钩子，随测试进程消亡） | 2026-11-06 |
| hook_mouse_messages_are_the_only_subscription | 订阅面只有左键按下释放 | 给定键盘、移动、右键与未知消息号，当按消息号分类，则仅左键按下释放有分类、其余为空 | 2026-11-06 |

### `crates/gloss-platform/src/windows/instance.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| claim_reports_primary_and_skips_activation_path | 占位守卫恒为主实例且激活面无操作 | 给定恒为主实例的守卫，当认领、登记激活回调并请求现身，则认领恒返回主实例、两调用如实返回成功（占位契约：首版暂不做真实单实例） | 2026-12-26 |

### `crates/gloss-platform/src/windows/ffi/board.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| measured_jumps_prefers_the_paired_reading_and_falls_back_to_the_call_count | 写回跳变按成对读数实测计量 | 给定开板前后序列号读数的六例组合（成对前进、成对持平、成对回退与单侧缺席、双侧缺席）与调用数，当 `measured_jumps`，则成对读数返回实测差（回退饱和为零、可大于调用数——关板合成）、任一读数缺席回落调用数 | 2026-11-21 |

### `crates/gloss-platform/src/windows/ffi/inject.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| copy_sequence_presses_modifier_first_and_releases_it_last | 复制键序修饰键首尾 | 给定 `copy_sequence`，当读四步键序，则修饰键按下、键按下、键释放、修饰键释放依次排列 | 2026-11-06 |
| injection_failure_releases_pressed_keys_in_reverse | 注入失败按已按下键逆序补放 | 给定复制键序，当分别在第 1 至 4 步失败，则补放列表依次为空、修饰键、键与修饰键（逆序，重复的抬起事件幂等） | 2026-11-06 |

### `crates/gloss-platform/src/windows/scene.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| image_name_survives_full_path_extraction | 进程映像名取路径末段去扩展名 | 给定反斜杠、正斜杠、裸名、多点文件名与裸目录五例路径，当 `image_name`，则依次取到映像名与去扩展名进程名、裸目录返回空 | 2026-11-06 |
| front_app_probe_reports_a_usable_identity | 探针快照连贯且安全输入恒关 | 当读一次场景事实，则安全输入态恒为假，报告出的前台应用至少带一个可用标识 | 2026-11-06 |

### `crates/gloss-platform/src/windows/selection/clipboard.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| a_windows_terminal_front_app_declines_the_injection_before_any_keyboard | 终类前台应用先行拒绝注入 | 给定名单内的前台进程名（含拉丁字母大小写不同写法），当终类闸门判定，则上抛平台未支持（控制键序在终类是中断信号，不触键盘） | 2027-01-02 |
| a_non_terminal_windows_front_app_keeps_the_injection | 名单外与进程名缺席不拦截 | 给定名单外进程名与缺席进程名，当终类闸门判定，则放行（读不到事实不升级成拦截） | 2027-01-02 |

### `crates/gloss-platform/src/windows/selection/clipboard/restore.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| sequence_jumps_measures_paired_readings_and_declines_missing_ones | 成对读数才计量缺席即拒绝 | 给定开板前后序列号读数的五例组合（成对前进、成对持平、成对回退与单侧缺席、双侧缺席），当 `sequence_jumps`，则成对读数返回实测差（回退饱和为零）、任一缺席返回空（成功轮空缺按下界两跳计、失败轮记零由调用方裁定） | 2026-11-21 |

### `crates/gloss-platform/src/windows/selection/clipboard/snapshot.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| snapshot_keeps_readable_text_verbatim（snapshot） | 可读文本逐字保全 | 给定可读文本读取结果与任意格式计数，当 `snapshot_decision`，则文本快照逐字保全 | 2026-11-06 |
| snapshot_accepts_a_confirmed_empty_board | 确认空板保全为空板 | 给定无内容读取结果与零格式计数，当 `snapshot_decision`，则空板快照成立（恢复轮清板） | 2026-11-06 |
| snapshot_preserves_read_image_flavors_for_write_back | 图像风格原字节保全供写回 | 给定无内容读取结果与非零格式计数、且图像风格捕获可读，当 `snapshot_decision`，则按捕获的风格原字节保全（图片挂板的兜底轮照常前进） | 2026-11-10 |
| snapshot_declines_a_non_text_board_it_cannot_restore | 保不住的风格全跳过才放弃兜底 | 给定无内容读取结果与非零格式计数、且图像风格一个都捕获不出，当 `snapshot_decision`，则放弃（注入后原内容无法如实写回）。沿革：原判据为非文本板即整体放弃，2026-11-10 随图像风格保全收窄为全跳过才放弃 | 2026-11-10 |
| snapshot_declines_unreadable_board_state | 板状态读不出整体放弃 | 给定无内容读取结果与读不出的格式清单、以及其它文本读取失败两例，当 `snapshot_decision`，则一律放弃兜底 | 2026-11-06 |

### `crates/gloss-platform/src/windows/selection/uia.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| uia_selected_text_passes_through_verbatim | 选区文本逐字采纳 | 给定非空读取结果（含两端空白原文），当 `interpret`，则文本逐字上抛（修剪在组合通道入口） | 2026-11-06 |
| uia_an_empty_selection_is_empty_but_a_missing_value_stays_unavailable | 空串与超限拒取分开报 | 给定空串与空值（超上限）两类结果，当 `interpret`，则空串报空选区（可让渡补读）、空值报读取不可用（落兜底） | 2026-11-06 |
| uia_unsupported_patterns_and_failed_calls_stay_unavailable | 模式缺席与调用失败报不可用 | 给定模式缺席标记码与任意失败码（含零），当 `interpret`，则一律报读取不可用（本平台无权限拒绝语义） | 2026-11-06 |

### `crates/gloss-platform/src/windows/storage/cred.rs`

| 测试名称 | 测试目标 | 测试场景 | 更新时间 |
| --- | --- | --- | --- |
| racing_first_reads_settle_on_one_answer | 并发首读结果一致 | 给定不存在条目的全新实例与 4 线程并发 `get`，当首读竞赛，则全部读到一致结果、不悬挂，缓存随后读保持一致（凭据读取无授权框，读数不做单次收敛） | 2026-11-10 |
