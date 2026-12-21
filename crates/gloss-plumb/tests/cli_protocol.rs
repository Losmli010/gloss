//! 第一层（L1）进程级集成测试：起命令行（plumb）二进制、喂输入行、比对输
//! 出行——审计子命令（check）的逐行协议，发现行按输入行身份回配、只报与
//! 可修的区分、外部区域压制、用法错与内部错的退出码分界；用例子命令
//! （test）的用例运行器，逐条结果与汇总行，失败退出非零；指纹子命令
//! （fingerprint）的指纹行与用法出口；代理子命令（agent）的定义转储与包内
//! 原文逐字节一致。判据只看进程输出与退出码，不碰引擎内部状态。

use std::io::Write;
use std::process::{Command, Output, Stdio};

fn plumb() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_plumb"));
    command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    command
}

#[allow(clippy::panic)]
fn feed(command: &mut Command, input: &str) -> (String, String, i32) {
    let mut child = command
        .spawn()
        .unwrap_or_else(|error| panic!("the plumb binary must spawn: {error}"));
    {
        let stdin = child
            .stdin
            .as_mut()
            .unwrap_or_else(|| panic!("the child stdin must be piped"));
        stdin
            .write_all(input.as_bytes())
            .unwrap_or_else(|error| panic!("the input must be written: {error}"));
    }
    let output: Output = child
        .wait_with_output()
        .unwrap_or_else(|error| panic!("the child must finish: {error}"));
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    let code = output.status.code().unwrap_or(-1);
    (stdout, stderr, code)
}

fn check() -> Command {
    let mut command = plumb();
    command.args(["check", "--profile", "popup_zh_plain"]);
    command
}

fn fingerprint() -> Command {
    let mut command = plumb();
    command.arg("fingerprint");
    command
}

fn test() -> Command {
    let mut command = plumb();
    command.arg("test");
    command
}

const QUOTE_INPUT: &str = r#"{"id":"q1","text":"他说:\"好的。\"","target":"zh"}"#;
const QUOTE_OUTPUT: &str = concat!(
    r#"{"id":"q1","findings":[{"rule":"C1-010.character.colon-halfwidth","#,
    r#""category":"character","start":2,"end":3,"severity":"error","advisory":false,"#,
    r#""action":"中文语境中的半角冒号应为全角"},"#,
    r#"{"rule":"C2-022.punctuation.quote-straight","category":"punctuation","start":3,"#,
    r#""end":8,"severity":"error","advisory":true,"action":"把直引号换成中文弯引号，先按语境判断方向再改：起引一侧紧贴引文的头，用前引号“；收引一侧紧贴引文的尾，用后引号”；逐对判断，不成对就不动。判断依据：引文起头的那只才是前引号，收尾的那只才是后引号，左右不分时看引号与引文的邻接关系。英文词内撇号（don't、user's 一类缩略与所有格）是正字法，不是引号，不碰。"}]}"#,
);

const SPACE_INPUT: &str = r#"{"id":"s1","text":"光泽　测试","target":"zh"}"#;
const SPACE_OUTPUT: &str = concat!(
    r#"{"id":"s1","findings":[{"rule":"C1-021.character.fullwidth-space","#,
    r#""category":"character","start":2,"end":3,"severity":"warning","advisory":true,"#,
    r#""action":"把这个全角空格换成半角空格。"}]}"#,
);

const PERIOD_INPUT: &str = r#"{"id":"p1","text":"写完了。。","target":"zh"}"#;
const PERIOD_OUTPUT: &str = concat!(
    r#"{"id":"p1","findings":[{"rule":"C2-002.punctuation.period-run","#,
    r#""category":"punctuation","start":3,"end":5,"severity":"error","advisory":false,"#,
    r#""action":"句号连用"}]}"#,
);

#[test]
fn check_reports_findings_line_by_line_reusing_the_input_id() {
    let input = format!("{QUOTE_INPUT}\n{SPACE_INPUT}\n{PERIOD_INPUT}\n");
    let (stdout, stderr, code) = feed(&mut check(), &input);
    assert_eq!(
        code, 0,
        "check completes with data regardless of findings: {stderr}"
    );
    let lines: Vec<&str> = stdout.lines().collect();
    assert_eq!(lines, vec![QUOTE_OUTPUT, SPACE_OUTPUT, PERIOD_OUTPUT]);
}

#[test]
fn the_popup_profile_advises_quote_pairs_instead_of_applying_them() {
    let mut command = plumb();
    command.args(["check", "--profile", "popup_zh_plain"]);
    let input = r#"{"id":"c1","text":"他说「好的」。","target":"zh"}"#;
    let (stdout, _, code) = feed(&mut command, input);
    assert_eq!(code, 0);
    assert_eq!(
        stdout,
        concat!(
            r#"{"id":"c1","findings":[{"rule":"C2-060.punctuation.corner-quote","#,
            r#""category":"punctuation","start":2,"end":3,"severity":"error","advisory":true,"#,
            r#""action":"把直角引号换成中文弯引号：「是前引号、」是后引号，方向本无歧义，成对换形不改语序。判断依据：与直引号同一处置——按语境确认引文的起讫，起处换前引号“，讫处换后引号”；只出现一侧时先找配对，找不到不成对就不动。"},"#,
            r#"{"rule":"C2-060.punctuation.corner-quote","category":"punctuation","#,
            r#""start":5,"end":6,"severity":"error","advisory":true,"action":"把直角引号换成中文弯引号：「是前引号、」是后引号，方向本无歧义，成对换形不改语序。判断依据：与直引号同一处置——按语境确认引文的起讫，起处换前引号“，讫处换后引号”；只出现一侧时先找配对，找不到不成对就不动。"}]}"#,
            '\n'
        ),
        "corner quotes carry the context judgment and are never rewritten"
    );
}

#[test]
fn the_phonetic_profile_serves_both_target_languages_without_declaring_one() {
    let mut command = plumb();
    command.args(["check", "--profile", "popup_phonetic"]);
    let input = concat!(
        r#"{"id":"p1","text":"θənˈɪʃ","target":"zh"}"#,
        '\n',
        r#"{"id":"p2","text":"θənˈɪʃ","target":"en"}"#,
        '\n',
    );
    let (stdout, _, code) = feed(&mut command, input);
    assert_eq!(code, 0);
    let lines: Vec<&str> = stdout.lines().collect();
    assert_eq!(lines.len(), 2, "both targets get their row back");
    for line in lines {
        assert!(
            line.contains(r#""rule":"CUS-009.custom.phonetic-charset""#)
                && line.contains(r#""start":0,"end":1"#)
                && line.contains(r#""advisory":true"#),
            "the out-of-face greek letter is reported on every target: {line}"
        );
    }
}

#[test]
fn the_english_profile_takes_the_curly_quotes_into_its_allowed_face() {
    let mut command = plumb();
    command.args(["check", "--profile", "popup_en_plain"]);
    let input = concat!(
        r#"{"id":"w1","text":"He said “fine”.","target":"en"}"#,
        '\n',
        r#"{"id":"w2","text":"He said \"fine\" 好吧","target":"en"}"#,
        '\n',
    );
    let (stdout, _, code) = feed(&mut command, input);
    assert_eq!(code, 0);
    let lines: Vec<&str> = stdout.lines().collect();
    assert_eq!(
        lines[0], r#"{"id":"w1","findings":[]}"#,
        "curly quotes are the correct english form, the complement stays silent"
    );
    assert!(
        lines[1].contains(r#""rule":"C2-022.punctuation.quote-straight""#)
            && lines[1].contains(r#""advisory":true"#)
            && lines[1].contains(r#""rule":"C5-035.mixed.hanzi-residue""#),
        "straight quotes are advised and hanzi residue is reported: {}",
        lines[1]
    );
}

#[test]
fn check_routes_headings_marked_lines_through_the_document_path() {
    let plain = r#"{"id":"h1","text":"光泽　测试","target":"zh"}"#;
    let marked = r#"{"id":"h2","text":"光泽　测试","headings":[[0,5,1]],"target":"zh"}"#;
    let (plain_out, _, plain_code) = feed(&mut check(), &format!("{plain}\n"));
    let (marked_out, _, marked_code) = feed(&mut check(), &format!("{marked}\n"));
    assert_eq!(plain_code, 0);
    assert_eq!(marked_code, 0);
    assert_eq!(
        plain_out.trim(),
        marked_out.trim().replace("\"id\":\"h2\"", "\"id\":\"h1\""),
        "the document path reproduces the field findings on a field-only profile"
    );
    let bad = r#"{"id":"h3","text":"甲","headings":[[9,3,1]],"target":"zh"}"#;
    let (_, stderr, bad_code) = feed(&mut check(), &format!("{bad}\n"));
    assert_eq!(
        bad_code, 64,
        "reversed heading marks are a usage error: {stderr}"
    );
}

#[test]
fn check_masks_findings_inside_opaque_regions() {
    let input = r#"{"id":"o1","text":"光泽　测试","opaque":[[2,3]],"target":"zh"}"#;
    let (stdout, _, code) = feed(&mut check(), input);
    assert_eq!(code, 0);
    assert_eq!(stdout, "{\"id\":\"o1\",\"findings\":[]}\n");
}

#[test]
fn check_rejects_unknown_profiles_with_the_usage_exit() {
    let mut command = plumb();
    command.args(["check", "--profile", "absent_zh"]);
    let (_, stderr, code) = feed(&mut command, "");
    assert_eq!(code, 64, "an absent profile is a usage problem");
    assert!(
        stderr.contains("档案不在包内"),
        "the refusal names the profile: {stderr}"
    );
}

#[test]
fn check_rejects_malformed_input_lines_with_the_usage_exit() {
    let (_, stderr, code) = feed(&mut check(), "{\"id\":\"x\",\"text\":\"甲\"}\n");
    assert_eq!(code, 64, "a missing target field is a usage problem");
    assert!(
        stderr.contains("无法解析"),
        "the refusal names the line: {stderr}"
    );
    let (_, _, code) = feed(
        &mut check(),
        "{\"id\":\"x\",\"text\":\"甲\",\"target\":\"jp\"}\n",
    );
    assert_eq!(code, 64, "an unknown target language is a usage problem");
    let (_, _, code) = feed(
        &mut check(),
        "{\"id\":\"x\",\"text\":\"甲乙\",\"opaque\":[[2,1]],\"target\":\"zh\"}\n",
    );
    assert_eq!(code, 64, "a reversed opaque region is a usage problem");
    let (_, _, code) = feed(
        &mut check(),
        "{\"id\":\"x\",\"text\":\"甲乙\",\"opaque\":[[1,3]],\"target\":\"zh\"}\n",
    );
    assert_eq!(
        code, 64,
        "an out-of-bounds opaque region is a usage problem"
    );
}

#[test]
#[allow(clippy::panic)]
fn fingerprint_prints_a_stable_sixteen_digit_digest() {
    let (first, _, code) = feed(&mut fingerprint(), "");
    assert_eq!(code, 0);
    let (second, _, again) = feed(&mut fingerprint(), "");
    assert_eq!(again, 0);
    assert_eq!(
        first.trim(),
        second.trim(),
        "the digest is stable across runs"
    );
    let row: serde_json::Value = serde_json::from_str(first.trim())
        .unwrap_or_else(|error| panic!("the fingerprint row must parse: {error}"));
    let digest = row["fingerprint"].as_str().unwrap_or_default();
    assert_eq!(
        digest.len(),
        16,
        "the digest is sixteen hex digits: {digest}"
    );
    assert!(
        digest.bytes().all(|byte| byte.is_ascii_hexdigit()),
        "the digest is hex: {digest}"
    );
}

#[test]
fn test_runs_every_pack_case_and_reports_a_summary_line() {
    let (stdout, stderr, code) = feed(&mut test(), "");
    assert_eq!(code, 0, "every shipped case passes: {stderr}");
    let lines: Vec<&str> = stdout.lines().collect();
    let (results, summary) = lines.split_at(lines.len() - 1);
    let row: serde_json::Value = serde_json::from_str(summary[0])
        .unwrap_or_else(|error| panic!("the summary line must parse: {error}"));
    let cases = row["cases"].as_u64().unwrap_or_default() as usize;
    let failed = row["failed"].as_u64().unwrap_or_default() as usize;
    assert!(cases > 0, "the summary counts the shipped cases");
    assert_eq!(results.len(), cases, "every case gets one result line");
    assert_eq!(failed, 0, "every result passes");
    assert!(
        results.iter().all(|row| row.contains("\"pass\":true")),
        "every result passes"
    );
}

#[test]
fn missing_subcommand_fails_with_the_usage_exit() {
    let (_, stderr, code) = feed(&mut plumb(), "");
    assert_eq!(code, 64);
    assert!(
        stderr.contains("用法"),
        "the usage text is printed: {stderr}"
    );
}

#[test]
fn help_prints_the_usage_and_exits_zero() {
    let mut command = plumb();
    command.arg("--help");
    let (_, stderr, code) = feed(&mut command, "");
    assert_eq!(code, 0);
    assert!(
        stderr.contains("plumb check"),
        "the usage lists the commands: {stderr}"
    );
}

fn fix() -> Command {
    let mut command = plumb();
    command.args(["fix", "--profile", "popup_zh_plain"]);
    command
}

fn verify() -> Command {
    let mut command = plumb();
    command.args(["verify", "--profile", "popup_zh_plain"]);
    command
}

#[test]
fn fix_rewrites_a_line_and_reports_the_net_change_on_original_coordinates() {
    let input = format!("{PERIOD_INPUT}\n");
    let (stdout, stderr, code) = feed(&mut fix(), &input);
    assert_eq!(code, 0, "fix completes with data: {stderr}");
    assert_eq!(
        stdout,
        concat!(
            r#"{"id":"p1","text":"写完了。","termination":"converged","rounds":2,"#,
            r#""edits":[{"rule":"C2-002.punctuation.period-run","start":3,"end":5,"#,
            r#""before":"。。","after":"。"}],"findings":[]}"#,
            '\n'
        ),
        "the final text rides with the composed change on input coordinates"
    );
}

#[test]
fn fix_lands_several_disjoint_edits_and_keeps_advised_findings_as_leftovers() {
    let input = r#"{"id":"x1","text":"他说:\"好的。\"。。","target":"zh"}"#;
    let (stdout, _, code) = feed(&mut fix(), input);
    assert_eq!(code, 0);
    let row: serde_json::Value = serde_json::from_str(stdout.trim())
        .unwrap_or_else(|error| panic!("the fix row must parse: {error}"));
    assert_eq!(
        row["text"], "他说：\"好的。\"。",
        "the mechanical fixes land"
    );
    assert_eq!(
        row["edits"]
            .as_array()
            .unwrap_or_else(|| panic!("the row must carry edits"))
            .len(),
        2,
        "the colon and the period run land as two disjoint changes"
    );
    assert_eq!(
        row["termination"], "converged",
        "the loop converges within the budget"
    );
    let findings = row["findings"]
        .as_array()
        .unwrap_or_else(|| panic!("the row must carry findings"));
    assert_eq!(findings.len(), 1, "the advised quote pair stays a leftover");
    assert_eq!(findings[0]["rule"], "C2-022.punctuation.quote-straight");
    assert!(
        findings[0]["action"]
            .as_str()
            .is_some_and(|action| !action.is_empty()),
        "the leftover carries its action wording"
    );
}

#[test]
fn fix_keeps_masked_regions_intact_and_rejects_document_marks() {
    let masked = r#"{"id":"m1","text":"光泽　测试","opaque":[[2,3]],"target":"zh"}"#;
    let (stdout, _, code) = feed(&mut fix(), masked);
    assert_eq!(code, 0);
    let row: serde_json::Value = serde_json::from_str(stdout.trim())
        .unwrap_or_else(|error| panic!("the fix row must parse: {error}"));
    assert_eq!(
        row["text"], "光泽　测试",
        "the masked region's content never moves"
    );
    assert!(
        row["edits"]
            .as_array()
            .unwrap_or_else(|| panic!("the row must carry edits"))
            .is_empty(),
        "the guarded hit is skipped"
    );
    let marked = r#"{"id":"m2","text":"写完了。。","headings":[[0,6,1]],"target":"zh"}"#;
    let (_, stderr, code) = feed(&mut fix(), marked);
    assert_eq!(code, 64, "documents are audited, never rewritten: {stderr}");
    assert!(
        stderr.contains("只收字段行"),
        "the refusal names the field-only contract: {stderr}"
    );
}

#[test]
fn fix_rejects_unknown_profiles_with_the_usage_exit() {
    let mut command = plumb();
    command.args(["fix", "--profile", "absent_zh"]);
    let (_, stderr, code) = feed(&mut command, "");
    assert_eq!(code, 64, "an absent profile is a usage problem");
    assert!(
        stderr.contains("档案不在包内"),
        "the refusal names the profile: {stderr}"
    );
}

#[test]
fn verify_clears_when_the_revision_fixes_every_named_finding() {
    let input = r#"{"id":"v1","text":"写完了。。","revised":"写完了。","target":"zh"}"#;
    let (stdout, _, code) = feed(&mut verify(), input);
    assert_eq!(code, 0);
    assert_eq!(
        stdout, "{\"id\":\"v1\",\"outcome\":\"cleared\",\"findings\":[]}\n",
        "a clean revision clears the named diagnostics"
    );
}

#[test]
fn verify_improves_when_only_part_of_the_named_findings_survive() {
    let input = r#"{"id":"v2","text":"他说:\"好的。\"。。","revised":"他说：\"好的。\"。。","target":"zh"}"#;
    let (stdout, _, code) = feed(&mut verify(), input);
    assert_eq!(code, 0);
    let row: serde_json::Value = serde_json::from_str(stdout.trim())
        .unwrap_or_else(|error| panic!("the verify row must parse: {error}"));
    assert_eq!(
        row["outcome"], "improved",
        "one of three named rules cleared"
    );
    let rules: Vec<&str> = row["findings"]
        .as_array()
        .unwrap_or_else(|| panic!("the row must carry findings"))
        .iter()
        .filter_map(|finding| finding["rule"].as_str())
        .collect();
    assert_eq!(
        rules,
        vec![
            "C2-022.punctuation.quote-straight",
            "C2-002.punctuation.period-run",
        ],
        "the survivors ride as the reasons with their action wording"
    );
}

#[test]
fn verify_worsens_when_the_revision_leaves_or_grows_findings() {
    let unchanged = r#"{"id":"v3","text":"写完了。。","revised":"写完了。。","target":"zh"}"#;
    let (stdout, _, code) = feed(&mut verify(), unchanged);
    assert_eq!(code, 0);
    let row: serde_json::Value = serde_json::from_str(stdout.trim())
        .unwrap_or_else(|error| panic!("the verify row must parse: {error}"));
    assert_eq!(
        row["outcome"], "worse",
        "a no-op revision leaves the named finding standing"
    );
    let stray = r#"{"id":"v4","text":"光泽　测试。。","revised":"光泽 测试。。","target":"zh"}"#;
    let (stdout, _, code) = feed(&mut verify(), stray);
    assert_eq!(code, 0);
    let row: serde_json::Value = serde_json::from_str(stdout.trim())
        .unwrap_or_else(|error| panic!("the verify row must parse: {error}"));
    assert_eq!(
        row["outcome"], "worse",
        "a revision that grows a new rule's diagnostics is never a pass"
    );
}

#[test]
fn verify_rejects_document_marks_and_malformed_rows_with_the_usage_exit() {
    let marked = r#"{"id":"v5","text":"写完了。。","revised":"写完了。","target":"zh","headings":[[0,5,1]]}"#;
    let (_, stderr, code) = feed(&mut verify(), marked);
    assert_eq!(code, 64, "verify judges fields, not documents: {stderr}");
    assert!(
        stderr.contains("无法解析"),
        "the refusal names the line: {stderr}"
    );
    let (_, _, code) = feed(
        &mut verify(),
        "{\"id\":\"v6\",\"text\":\"甲\",\"revised\":\"乙\",\"opaque\":[[2,1]],\"target\":\"zh\"}\n",
    );
    assert_eq!(code, 64, "a reversed opaque region is a usage problem");
    let mut command = plumb();
    command.args(["verify", "--profile", "absent_zh"]);
    let (_, stderr, code) = feed(&mut command, "");
    assert_eq!(code, 64, "an absent profile is a usage problem");
    assert!(
        stderr.contains("档案不在包内"),
        "the refusal names the profile: {stderr}"
    );
}

fn agent() -> Command {
    let mut command = plumb();
    command.arg("agent");
    command
}

#[test]
fn agent_prints_the_packed_definition_verbatim_and_names_its_subcommands() {
    let (stdout, stderr, code) = feed(&mut agent(), "");
    assert_eq!(code, 0, "agent completes by printing: {stderr}");
    let packed = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/pack/agents/repo-prose.md"
    ));
    assert_eq!(
        stdout, packed,
        "the printed definition is the pack original byte for byte"
    );
    for cited in [
        "plumb check --profile repo_zh",
        "plumb verify --profile repo_zh",
    ] {
        assert!(
            stdout.contains(cited),
            "the definition cites the subcommand it steps on: {cited}"
        );
    }
}
