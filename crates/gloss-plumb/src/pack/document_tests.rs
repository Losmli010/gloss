//! 装载链的文档族夹具（工作包 7.2）：要素序列与全文计票两条文档作用面规
//! 则的合法装载与六类拒收面（字段作用面声明、计数缺期望项数、对不上带键、
//! 计票带编号键、门槛越千分界、杂散字段越种类），样本串即事实源；判据只看
//! 类型化错误与读回面，不碰内部状态。

use super::tests::{compiled, legal_files};
use super::*;

const RULE_SEQUENCE: &str = "id = \"C4-048.style.fixture-heading-repeat\"\nversion = 1\nname = \"标题编号重号（夹具）\"\ncategory = \"document\"\ntargets = [\"zh\"]\nscope = \"document\"\nstatus = \"active\"\nseverity = \"warning\"\nauthority = \"B\"\nconfidence = 95\nauto_fixable = false\n\n[match]\nkind = \"sequence\"\nelement = \"heading\"\npredicate = \"repeat\"\nkey = \"number\"\n"; // langspec:allow 装载夹具的规则样本文本，不是字符判定面

const RULE_TALLY: &str = "id = \"C4-049.style.fixture-marker-tally\"\nversion = 1\nname = \"列举标记两派并存（夹具）\"\ncategory = \"document\"\ntargets = [\"zh\"]\nscope = \"document\"\nstatus = \"active\"\nseverity = \"info\"\nauthority = \"C\"\nconfidence = 90\nauto_fixable = false\n\n[match]\nkind = \"tally\"\nelement = \"item\"\nkey = \"marker\"\nmin_each = 2\nmax_minority = 500\n"; // langspec:allow 装载夹具的规则样本文本，不是字符判定面

#[test]
fn compiled_pack_carries_sequence_and_tally_document_rules() {
    let mut files = legal_files();
    files.push((
        "rules/c4-style/C4-048.style.fixture-heading-repeat.toml".to_owned(),
        RULE_SEQUENCE.to_owned(),
    ));
    files.push((
        "rules/c4-style/C4-049.style.fixture-marker-tally.toml".to_owned(),
        RULE_TALLY.to_owned(),
    ));
    let pack = compiled(files);
    let sequence = pack
        .rule(
            &crate::core::ids::RuleId::parse("C4-048.style.fixture-heading-repeat")
                .unwrap_or_else(|e| panic!("fixture id: {e}")),
        )
        .unwrap_or_else(|| panic!("the sequence rule must compile"));
    assert!(matches!(
        sequence.rule.body(),
        crate::r#match::Matcher::Sequence(_)
    ));
    assert!(matches!(
        sequence.emit,
        crate::engine::rule::CompiledEmit::None
    ));
    let tally = pack
        .rule(
            &crate::core::ids::RuleId::parse("C4-049.style.fixture-marker-tally")
                .unwrap_or_else(|e| panic!("fixture id: {e}")),
        )
        .unwrap_or_else(|| panic!("the tally rule must compile"));
    let crate::r#match::Matcher::Tally(body) = tally.rule.body() else {
        panic!("the tally rule carries a tally body");
    };
    assert_eq!((body.min_each(), body.max_minority_permille()), (2, 500));
}

fn document_rule_rejection(rule: &str, rename: (&str, &str), patch: &[(&str, &str)]) -> PackError {
    let mut text = rule.to_owned();
    text = text.replace(rename.0, rename.1);
    for (needle, replacement) in patch {
        text = text.replace(needle, replacement);
    }
    let stem = text
        .lines()
        .find(|line| line.starts_with("id = "))
        .unwrap_or_else(|| panic!("fixture carries an id"))
        .to_owned();
    let id = stem.trim_start_matches("id = \"").trim_end_matches('"');
    let mut files = legal_files();
    files.push((format!("rules/c4-style/{id}.toml"), text));
    load(RawPack::try_new(files).unwrap_or_else(|e| panic!("fixture: {e}")))
        .err()
        .unwrap_or_else(|| panic!("the rejected shape must be refused"))
}

#[test]
fn document_matchers_reject_field_scope_and_stray_fields() {
    let error = document_rule_rejection(
        RULE_SEQUENCE,
        (
            "C4-048.style.fixture-heading-repeat",
            "C4-048.style.fixture-field-scope",
        ),
        &[("scope = \"document\"", "scope = \"field\"")],
    );
    assert_eq!(error.field, "scope");
    let error = document_rule_rejection(
        RULE_SEQUENCE,
        (
            "C4-048.style.fixture-heading-repeat",
            "C4-048.style.fixture-stray",
        ),
        &[("key = \"number\"", "key = \"number\"\npattern = \"，\"")], // langspec:allow 拒收样本的杂散字段记号，不是字符判定面
    );
    assert!(matches!(error.failure, PackFailure::Syntax { .. }));
    assert_eq!(error.field, "match.pattern");
}

#[test]
fn document_sequence_rules_reject_inconsistent_predicates() {
    let error = document_rule_rejection(
        RULE_SEQUENCE,
        (
            "C4-048.style.fixture-heading-repeat",
            "C4-048.style.fixture-item-count",
        ),
        &[
            ("predicate = \"repeat\"", "predicate = \"count\""),
            ("element = \"heading\"", "element = \"item\""),
            ("key = \"number\"", "key = \"marker\""),
        ],
    );
    assert!(matches!(error.failure, PackFailure::Matcher { .. }));
    assert_eq!(error.field, "match");
    let error = document_rule_rejection(
        RULE_SEQUENCE,
        (
            "C4-048.style.fixture-heading-repeat",
            "C4-048.style.fixture-mismatch-key",
        ),
        &[
            ("predicate = \"repeat\"", "predicate = \"mismatch\""),
            ("element = \"heading\"", "element = \"reference\""),
        ],
    );
    assert!(matches!(error.failure, PackFailure::Matcher { .. }));
}

#[test]
fn tally_rules_reject_vector_keys_and_out_of_range_thresholds() {
    let error = document_rule_rejection(
        RULE_TALLY,
        (
            "C4-049.style.fixture-marker-tally",
            "C4-049.style.fixture-vector-key",
        ),
        &[
            ("element = \"item\"", "element = \"heading\""),
            ("key = \"marker\"", "key = \"number\""),
        ],
    );
    assert!(matches!(error.failure, PackFailure::Matcher { .. }));
    let error = document_rule_rejection(
        RULE_TALLY,
        (
            "C4-049.style.fixture-marker-tally",
            "C4-049.style.fixture-threshold",
        ),
        &[("max_minority = 500", "max_minority = 1001")],
    );
    assert!(matches!(error.failure, PackFailure::Matcher { .. }));
}
