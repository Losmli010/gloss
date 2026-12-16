//! 评测命令行（CLI）入口：迭代实跑、标注落库、基线固化、报告重渲染、
//! 历史重绘与语言门评测六个子命令的参数解析、环境读取与分派。流程装
//! 配（三条流的编排）住在库里，本壳只做参数解析、环境注入与打印——
//! 产物目录与语料工作区环境变量在这里读取，真机凭据环境变量与引擎、
//! 配置的端点装配收口在真机装配模块（库层零环境副作用）。
//!
//! 报告读评测产物目录里按模式命名的 JSON 报告文件并打到标准输出；历史
//! 重绘写回同目录的趋势文件；语言门报告写评测产物目录。本二进制属于
//! 评测工具链，不在应用启动路径上。
//!
//! 日志纪律的豁免面：打印报告与错误就是本命令行的全部产出（无日志
//! 订阅者、无长驻进程），标准输出与标准错误直写在此是有意为之，故
//! 整文件豁免打印类告警（缘由见上）。
#![allow(clippy::print_stdout, clippy::print_stderr)]

mod live;

use std::path::{Path, PathBuf};

use live::{LiveEnv, live_runtime};

const REPORT_DIR: &str = "eval-state";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some((command, args)) = args.split_first() else {
        eprintln!("error: {}", usage());
        std::process::exit(1);
    };
    let outcome = match command.as_str() {
        "iterate" => run_iterate_cli(args),
        "label" => run_label_cli(args),
        "accept" => run_accept_cli(args),
        "report" => run_report_cli(args),
        "history" => run_history_cli(args),
        "gate" => run_gate_cli(args),
        _ => Err(usage().into()),
    };
    if let Err(error) = outcome {
        eprintln!("error: {error}");
        std::process::exit(1);
    }
}

fn usage() -> &'static str {
    "usage: eval <iterate|label|accept|report|history|gate> [options]
  iterate [--no-judge] [--limit N]
                         run the curated set through the production loop, settle
                         contract/quality/regression, write iterate.json,
                         iterate.cases.json, iterate.outputs.jsonl and
                         iterate.html into the eval dir, and append
                         history.jsonl (same key overwrites in place); the
                         judge defaults on, --no-judge skips the extra model
                         call; needs GLOSS_LIVE_BASE_URL / GLOSS_LIVE_MODEL /
                         GLOSS_LIVE_API_KEY (all three, exit 1 when missing);
                         GLOSS_EVAL_DIR overrides the eval dir, GLOSS_EVAL_COMMIT
                         and GLOSS_EVAL_SOURCE ride the report context
  label --import FILE [--dir PATH]
                         merge a view-exported labels document into
                         labels.jsonl (offline); rows must pass the label
                         schema, ids outside the curated set are skipped with a
                         warning
  accept [--dir PATH]    freeze iterate.outputs.jsonl into golden.jsonl
                         (offline); unlabeled rows only warn
  report [--dir PATH]    render the latest iteration report under the eval dir
                         as a Markdown table
  history [--dir PATH]   redraw history.svg from the existing history.jsonl (no
                         evaluation run)
  gate [--judge] [--limit N] [--gold-out | --gold-check | --gold-compare-new]
                         offline language-gate verdicts over the gate dataset (precision/recall)
                         plus the rule-level diff (registered rule sets vs the production gate)
                         and the remedy convergence table (violation → mechanical repair →
                         re-check); --judge additionally samples cases for an LLM second opinion
                         (needs GLOSS_LIVE_* credentials); writes eval-state/gate.md;
                         --gold-out pins the current judge's verdicts for every gate and
                         remedy case plus every sample of the corpus clean/multi/adversarial
                         sets into datasets/lang_gate_golden.jsonl as one row per sample
                         (case id or text digest plus the category set, never the sample
                         text); corpus sets load from PLUMB_WORKSPACE and are skipped with
                         a note when the variable is absent — regeneration without the
                         corpus is refused while corpus rows stay pinned;
                         --gold-check re-runs the same verdicts and compares them against
                         the committed golden (eval groups always, corpus groups only with
                         the corpus present); missing, extra or category-changed rows fail
                         the command;
                         --gold-compare-new runs the migration-era old-versus-new comparison
                         (work package 4.2): the committed golden, pinned by the old judge, is
                         re-judged sample by sample with the production adapter and the
                         category-set differences are checked against the attribution manifest
                         (datasets/lang_gate_diff_attributions.toml); any unattributed bucket
                         or budget drift fails the command and the output carries only sample
                         ids or digests plus category sets; all three gold modes run fully
                         offline and reject --judge/--limit"
}

fn run_iterate_cli(args: &[String]) -> Result<(), String> {
    let mut judge = true;
    let mut limit = None;
    let mut index = 0;
    while let Some(arg) = args.get(index) {
        match arg.as_str() {
            "--no-judge" => judge = false,
            "--limit" => {
                limit = Some(parse_usize(args, index, "--limit")?);
                index += 1;
            }
            other => return Err(format!("unknown option {other:?}\n{}", usage())),
        }
        index += 1;
    }
    let (config, engine) = live_runtime(LiveEnv::from_env()?)?;
    let context = gloss_eval::report::EvalContext {
        commit: env_value("GLOSS_EVAL_COMMIT"),
        source: env_value("GLOSS_EVAL_SOURCE"),
    };
    let dir = report_dir();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|err| format!("tokio runtime: {err}"))?;
    let report = runtime.block_on(gloss_eval::flow::run_iterate(
        engine,
        &config,
        gloss_eval::execute::ExecuteOptions { judge, limit },
        Path::new(&dir),
        context,
    ))?;
    println!("iterate complete: {} case(s) -> {dir}", report.totals.cases);
    print!("{}", report.render_markdown());
    Ok(())
}

fn run_label_cli(args: &[String]) -> Result<(), String> {
    let mut import: Option<PathBuf> = None;
    let mut index = 0;
    while let Some(arg) = args.get(index) {
        match arg.as_str() {
            "--import" => {
                let Some(value) = args.get(index + 1) else {
                    return Err("--import needs a file".into());
                };
                import = Some(PathBuf::from(value));
                index += 1;
            }
            "--dir" => {
                if args.get(index + 1).is_none() {
                    return Err("--dir needs a path".into());
                }
                index += 1;
            }
            other => return Err(format!("unknown option {other:?}\n{}", usage())),
        }
        index += 1;
    }
    let Some(file) = import else {
        return Err(format!("--import is required\n{}", usage()));
    };
    let dir = dir_option(args)?;
    let summary = gloss_eval::flow::import_labels(&dir, &file)?;
    println!(
        "labels merged: {} row(s) -> {}",
        summary.imported,
        dir.join(gloss_eval::flow::LABELS_FILE).display()
    );
    for id in &summary.skipped {
        println!("warning: {id} is not in the curated set, skipped");
    }
    Ok(())
}

fn run_accept_cli(args: &[String]) -> Result<(), String> {
    let dir = dir_option(args)?;
    let summary = gloss_eval::flow::accept(&dir)?;
    println!(
        "golden frozen: {} row(s) -> {}",
        summary.accepted,
        dir.join(gloss_eval::flow::GOLDEN_FILE).display()
    );
    if summary.unlabeled > 0 {
        println!(
            "warning: {} row(s) have no label yet and freeze without a human verdict",
            summary.unlabeled
        );
    }
    Ok(())
}

fn run_report_cli(args: &[String]) -> Result<(), String> {
    let dir = dir_option(args)?;
    let path = dir.join(format!("{}.json", gloss_eval::report::ITERATE_MODE));
    let bytes = match std::fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Err(format!(
                "no renderable report under {} — run eval iterate first",
                dir.display()
            ));
        }
        Err(error) => return Err(format!("{}: {error}", path.display())),
    };
    let report: gloss_eval::EvalReport =
        serde_json::from_slice(&bytes).map_err(|err| format!("{}: {err}", path.display()))?;
    print!("{}", report.render_markdown());
    Ok(())
}

fn run_history_cli(args: &[String]) -> Result<(), String> {
    let dir = dir_option(args)?;
    let path = dir.join(gloss_eval::history::HISTORY_FILE);
    let history = gloss_eval::history::load_history(&path)
        .map_err(|err| format!("{}: {err}", path.display()))?;
    let svg = gloss_eval::trend::render_svg(&history);
    let out = dir.join("history.svg");
    gloss_eval::history::write_atomic(&out, &svg)
        .map_err(|err| format!("write {}: {err}", out.display()))?;
    println!(
        "trend redrawn: {} ({} points)",
        out.display(),
        history.len()
    );
    Ok(())
}

fn run_gate_cli(args: &[String]) -> Result<(), String> {
    let parsed = parse_gate_args(args)?;
    if let Some(flag) = parsed.gold {
        return run_gate_gold(flag);
    }
    let cases = gloss_eval::gate::load_gate_cases(gloss_eval::assets::LANG_GATE_DATASET)
        .map_err(|error| format!("load gate dataset: {error}"))?;
    let mut markdown = gloss_eval::gate::run_gate(&cases).render_markdown();
    markdown.push_str(&gloss_eval::rule_diff::run_rule_diff(&cases).render_markdown());
    let remedy_cases =
        gloss_eval::remedy::load_remedy_cases(gloss_eval::assets::LANG_GATE_REMEDY_DATASET)
            .map_err(|error| format!("load remedy dataset: {error}"))?;
    markdown.push_str(&gloss_eval::remedy::run_remedy(&remedy_cases).render_markdown());
    if parsed.judge {
        let (config, engine) = live_runtime(LiveEnv::from_env()?)?;
        let model = config.snapshot().model.clone();
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|err| format!("tokio runtime: {err}"))?;
        let report = runtime.block_on(gloss_eval::gate::run_gate_judge(
            engine.as_ref(),
            model.as_ref(),
            &cases,
            parsed.limit,
        ));
        markdown.push_str(&report.render_markdown());
    }
    let dir = report_dir();
    let path = Path::new(&dir).join("gate.md");
    gloss_eval::history::write_atomic(&path, &markdown)
        .map_err(|err| format!("write {}: {err}", path.display()))?;
    print!("{markdown}");
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum GateGoldFlag {
    Out,
    Check,
    CompareNew,
}

#[derive(Debug, PartialEq)]
struct GateArgs {
    judge: bool,
    limit: usize,
    gold: Option<GateGoldFlag>,
}

fn parse_gate_args(args: &[String]) -> Result<GateArgs, String> {
    let mut judge = false;
    let mut limit = 8usize;
    let mut limit_set = false;
    let mut gold = None;
    let mut index = 0;
    while let Some(arg) = args.get(index) {
        match arg.as_str() {
            "--judge" => judge = true,
            "--limit" => {
                limit = parse_usize(args, index, "--limit")?;
                limit_set = true;
                index += 1;
            }
            "--gold-out" | "--gold-check" | "--gold-compare-new" => {
                let flag = match arg.as_str() {
                    "--gold-out" => GateGoldFlag::Out,
                    "--gold-check" => GateGoldFlag::Check,
                    _ => GateGoldFlag::CompareNew,
                };
                if gold.replace(flag).is_some() {
                    return Err("gold flags are mutually exclusive".into());
                }
            }
            other => return Err(format!("unknown option {other:?}\n{}", usage())),
        }
        index += 1;
    }
    if gold.is_some() && (judge || limit_set) {
        return Err("gold modes run fully offline: --judge and --limit do not apply".into());
    }
    Ok(GateArgs { judge, limit, gold })
}

const CORPUS_SKIP_NOTE: &str = "corpus sets skipped: PLUMB_WORKSPACE is not set";

fn is_corpus_group(group: &str) -> bool {
    matches!(
        group,
        gloss_eval::gold::GROUP_CORPUS_CLEAN
            | gloss_eval::gold::GROUP_CORPUS_MULTI
            | gloss_eval::gold::GROUP_CORPUS_ADVERSARIAL
    )
}

fn run_gate_gold(flag: GateGoldFlag) -> Result<(), String> {
    let corpus = corpus_workspace_dir()?;
    match flag {
        GateGoldFlag::Out => run_gate_gold_out(corpus.as_deref()),
        GateGoldFlag::Check => run_gate_gold_check(corpus.as_deref()),
        GateGoldFlag::CompareNew => run_gate_gold_compare(corpus.as_deref()),
    }
}

fn run_gate_gold_out(corpus: Option<&Path>) -> Result<(), String> {
    let pinned_corpus_rows =
        gloss_eval::gold::count_corpus_rows(gloss_eval::assets::LANG_GATE_GOLDEN_DATASET)?;
    let Some(corpus) = corpus else {
        if pinned_corpus_rows > 0 {
            return Err(format!(
                "refusing to regenerate the golden without the corpus: \
                 {pinned_corpus_rows} corpus row(s) are pinned and would be dropped; \
                 set PLUMB_WORKSPACE, or remove the pinned corpus rows deliberately"
            ));
        }
        println!("note: {CORPUS_SKIP_NOTE}");
        return regenerate_golden(None);
    };
    regenerate_golden(Some(corpus))
}

fn run_gate_gold_check(corpus: Option<&Path>) -> Result<(), String> {
    let report =
        gloss_eval::gold::check_golden(gloss_eval::assets::LANG_GATE_GOLDEN_DATASET, corpus)?;
    if !report.diff.is_empty() {
        return Err(report.render_mismatch());
    }
    println!(
        "gold check ok: {} row(s) compared across {} group(s)",
        report.compared.values().sum::<usize>(),
        report.compared.len()
    );
    if corpus.is_none() {
        println!(
            "note: {CORPUS_SKIP_NOTE} ({} golden row(s) not compared)",
            report.skipped_rows
        );
    }
    Ok(())
}

fn run_gate_gold_compare(corpus: Option<&Path>) -> Result<(), String> {
    let report = gloss_eval::compare::compare_adapter(
        gloss_eval::assets::LANG_GATE_GOLDEN_DATASET,
        corpus,
        gloss_eval::assets::LANG_GATE_DIFF_ATTRIBUTIONS,
    )?;
    println!("{report}");
    if !report.is_clean() {
        return Err(
            "old-versus-new comparison has unattributed differences or budget drift; \
             attribute them in the divergence ledger and the manifest"
                .into(),
        );
    }
    println!(
        "gold compare-new ok: {} row(s) compared across {} group(s), all \
         differences attributed",
        report.compared.values().sum::<usize>(),
        report.compared.len()
    );
    if corpus.is_none() {
        let skipped = count_uncompared_groups(&report.compared);
        println!(
            "note: {CORPUS_SKIP_NOTE} ({} golden group(s) not compared)",
            skipped
        );
    }
    Ok(())
}

fn count_uncompared_groups(compared: &std::collections::BTreeMap<String, usize>) -> usize {
    compared
        .keys()
        .filter(|group| !is_corpus_group(group))
        .count()
}

fn regenerate_golden(corpus: Option<&Path>) -> Result<(), String> {
    let collection = gloss_eval::gold::collect_golden_rows(corpus)?;
    let path = golden_dataset_path();
    gloss_eval::gold::write_golden(&path, &collection.rows)
        .map_err(|error| format!("write {}: {error}", path.display()))?;
    println!(
        "golden written: {} ({} row(s))",
        path.display(),
        collection.rows.len()
    );
    for (group, count) in &collection.counts {
        println!("  {group}: {count} row(s)");
    }
    Ok(())
}

fn corpus_workspace_dir() -> Result<Option<PathBuf>, String> {
    let Some(workspace) = env_value("PLUMB_WORKSPACE") else {
        return Ok(None);
    };
    let dir = PathBuf::from(workspace).join("corpus").join("out");
    if !dir.is_dir() {
        return Err(format!(
            "PLUMB_WORKSPACE corpus dir is missing: {} — point PLUMB_WORKSPACE \
             at the plumb workspace holding corpus/out",
            dir.display()
        ));
    }
    Ok(Some(dir))
}

fn golden_dataset_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("datasets")
        .join(gloss_eval::gold::GOLDEN_FILE)
}

fn parse_usize(args: &[String], index: usize, flag: &str) -> Result<usize, String> {
    let Some(value) = args.get(index + 1) else {
        return Err(format!("{flag} needs a number"));
    };
    value.parse().map_err(|_| format!("{flag} needs a number"))
}

fn dir_option(args: &[String]) -> Result<PathBuf, String> {
    if let Some(pair) = args.iter().position(|arg| arg == "--dir") {
        let Some(value) = args.get(pair + 1) else {
            return Err("--dir needs a path".into());
        };
        return Ok(PathBuf::from(value));
    }
    Ok(PathBuf::from(report_dir()))
}

fn report_dir() -> String {
    std::env::var("GLOSS_EVAL_DIR").unwrap_or_else(|_| REPORT_DIR.to_owned())
}

fn env_value(name: &str) -> Option<String> {
    std::env::var(name)
        .ok()
        .filter(|value| !value.trim().is_empty())
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::GateGoldFlag::{Check, CompareNew, Out};
    use super::{GateArgs, REPORT_DIR, parse_gate_args};

    fn args(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| (*value).to_owned()).collect()
    }

    #[test]
    fn gate_args_parse_gold_flags_and_reject_conflicting_options() {
        assert_eq!(
            parse_gate_args(&args(&[])).expect("bare args parse"),
            GateArgs {
                judge: false,
                limit: 8,
                gold: None
            }
        );
        assert_eq!(
            parse_gate_args(&args(&["--gold-out"]))
                .expect("gold-out parses")
                .gold,
            Some(Out)
        );
        assert_eq!(
            parse_gate_args(&args(&["--gold-check"]))
                .expect("gold-check parses")
                .gold,
            Some(Check)
        );
        assert_eq!(
            parse_gate_args(&args(&["--gold-compare-new"]))
                .expect("gold-compare-new parses")
                .gold,
            Some(CompareNew)
        );
        assert_eq!(
            parse_gate_args(&args(&["--limit", "4"])).expect("bare limit parses"),
            GateArgs {
                judge: false,
                limit: 4,
                gold: None
            }
        );

        for conflicting in [
            vec!["--gold-out", "--gold-check"],
            vec!["--gold-compare-new", "--gold-out"],
            vec!["--gold-check", "--gold-out"],
            vec!["--gold-out", "--judge"],
            vec!["--gold-check", "--limit", "4"],
            vec!["--gold-out", "--limit", "8"],
        ] {
            assert!(
                parse_gate_args(&args(&conflicting)).is_err(),
                "gold flags reject {conflicting:?}"
            );
        }
        assert!(parse_gate_args(&args(&["--nope"])).is_err());
        assert!(parse_gate_args(&args(&["--limit"])).is_err());
    }

    #[test]
    fn default_eval_dir_has_no_target_path_segment() {
        let lands_in_build_tree = Path::new(REPORT_DIR)
            .components()
            .any(|component| component.as_os_str() == "target");
        assert!(
            !lands_in_build_tree,
            "the default eval dir must stay out of the build tree: {REPORT_DIR}"
        );
    }
}
