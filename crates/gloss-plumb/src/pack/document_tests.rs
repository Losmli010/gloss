//! 装载链的文档族与文献族夹具（工作包 7.2、8.2）：要素序列、全文计票与著
//! 录项目三条文档作用面规则的合法装载与拒收面（字段作用面声明、计数缺期
//! 望项数、对不上带键、计票带编号键、门槛越千分界、著录项目缺类型集或缺必
//! 备项目、缺项缺键、出形缺拒绝字形面、类型集带未知码、杂散字段越种类），
//! 样本串即事实源；判据只看类型化错误与读回面，不碰内部状态。

use super::tests::{compiled, legal_files};
use super::*;

const RULE_SEQUENCE: &str = "id = \"C4-048.style.fixture-heading-repeat\"\nversion = 1\nname = \"标题编号重号（夹具）\"\ncategory = \"document\"\ntargets = [\"zh\"]\nscope = \"document\"\nstatus = \"active\"\nseverity = \"warning\"\nauthority = \"B\"\nconfidence = 95\nauto_fixable = false\n\n[match]\nkind = \"sequence\"\nelement = \"heading\"\npredicate = \"repeat\"\nkey = \"number\"\n"; // langspec:allow 装载夹具的规则样本文本，不是字符判定面

const RULE_TALLY: &str = "id = \"C4-049.style.fixture-marker-tally\"\nversion = 1\nname = \"列举标记两派并存（夹具）\"\ncategory = \"document\"\ntargets = [\"zh\"]\nscope = \"document\"\nstatus = \"active\"\nseverity = \"info\"\nauthority = \"C\"\nconfidence = 90\nauto_fixable = false\n\n[match]\nkind = \"tally\"\nelement = \"item\"\nkey = \"marker\"\nmin_each = 2\nmax_minority = 500\n"; // langspec:allow 装载夹具的规则样本文本，不是字符判定面

const RULE_FIELDS: &str = "id = \"REF-090.refs.fixture-missing-field\"\nversion = 1\nname = \"专著缺出版项（夹具）\"\ncategory = \"format\"\ntargets = [\"zh\"]\nscope = \"refs\"\nstatus = \"active\"\nseverity = \"warning\"\nauthority = \"B\"\nconfidence = 95\nauto_fixable = false\n\n[match]\nkind = \"fields\"\nref_type = \"M\"\nrequire = \"publication\"\n"; // langspec:allow 装载夹具的规则样本文本，不是字符判定面

const RULE_BIB_MISSING: &str = "id = \"REF-091.refs.fixture-missing-marker\"\nversion = 1\nname = \"缺文献类型标识（夹具）\"\ncategory = \"format\"\ntargets = [\"zh\"]\nscope = \"refs\"\nstatus = \"active\"\nseverity = \"warning\"\nauthority = \"B\"\nconfidence = 95\nauto_fixable = false\n\n[match]\nkind = \"sequence\"\nelement = \"bib\"\npredicate = \"missing\"\nkey = \"type_marker\"\nref_type = [\"M\", \"J\"]\n"; // langspec:allow 装载夹具的规则样本文本，不是字符判定面

const RULE_BIB_MISFORM: &str = "id = \"REF-092.refs.fixture-marker-glyph\"\nversion = 1\nname = \"类型标识字形（夹具）\"\ncategory = \"format\"\ntargets = [\"zh\"]\nscope = \"refs\"\nstatus = \"active\"\nseverity = \"warning\"\nauthority = \"B\"\nconfidence = 95\nauto_fixable = false\n\n[match]\nkind = \"sequence\"\nelement = \"bib\"\npredicate = \"misform\"\nkey = \"type_marker\"\nreject = [\"［\", \"］\"]\n"; // langspec:allow 装载夹具的规则样本文本，不是字符判定面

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

fn bibliography_pack() -> crate::pack::CompiledPack {
    let mut files = legal_files();
    files.push((
        "rules/ref-references/REF-090.refs.fixture-missing-field.toml".to_owned(),
        RULE_FIELDS.to_owned(),
    ));
    files.push((
        "rules/ref-references/REF-091.refs.fixture-missing-marker.toml".to_owned(),
        RULE_BIB_MISSING.to_owned(),
    ));
    files.push((
        "rules/ref-references/REF-092.refs.fixture-marker-glyph.toml".to_owned(),
        RULE_BIB_MISFORM.to_owned(),
    ));
    compiled(files)
}

fn document_rule_rejection(rule: &str, rename: (&str, &str), patch: &[(&str, &str)]) -> PackError {
    rule_rejection(rule, rename, patch, "rules/c4-style")
}

fn bib_rule_rejection(rule: &str, rename: (&str, &str), patch: &[(&str, &str)]) -> PackError {
    rule_rejection(rule, rename, patch, "rules/ref-references")
}

fn rule_rejection(
    rule: &str,
    rename: (&str, &str),
    patch: &[(&str, &str)],
    directory: &str,
) -> PackError {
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
    files.push((format!("{directory}/{id}.toml"), text));
    load(RawPack::try_new(files).unwrap_or_else(|e| panic!("fixture: {e}")))
        .err()
        .unwrap_or_else(|| panic!("the rejected shape must be refused"))
}

fn pack_rule<'a>(
    pack: &'a crate::pack::CompiledPack,
    id: &str,
) -> &'a crate::engine::rule::CompiledRule {
    pack.rule(&crate::core::ids::RuleId::parse(id).unwrap_or_else(|e| panic!("fixture id: {e}")))
        .unwrap_or_else(|| panic!("the rule {id} must compile"))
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

#[test]
fn compiled_pack_carries_the_fields_matcher_body() {
    let pack = bibliography_pack();
    let fields = pack_rule(&pack, "REF-090.refs.fixture-missing-field");
    let crate::r#match::Matcher::Fields(body) = fields.rule.body() else {
        panic!("the fields rule carries a fields body");
    };
    assert_eq!(body.ref_type(), &[crate::scan::document::BibKind::M]);
    assert_eq!(
        body.require(),
        crate::scan::document::BibItemName::Publication
    );
}

#[test]
fn compiled_pack_carries_the_bib_missing_predicate_body() {
    let pack = bibliography_pack();
    let missing = pack_rule(&pack, "REF-091.refs.fixture-missing-marker");
    let crate::r#match::Matcher::Sequence(body) = missing.rule.body() else {
        panic!("the bib missing rule carries a sequence body");
    };
    assert_eq!(body.predicate(), crate::r#match::PredicateName::Missing);
    assert_eq!(
        body.ref_type(),
        Some(
            &[
                crate::scan::document::BibKind::M,
                crate::scan::document::BibKind::J,
            ][..]
        )
    );
}

#[test]
fn compiled_pack_carries_the_bib_misform_predicate_body() {
    let pack = bibliography_pack();
    let misform = pack_rule(&pack, "REF-092.refs.fixture-marker-glyph");
    let crate::r#match::Matcher::Sequence(body) = misform.rule.body() else {
        panic!("the bib misform rule carries a sequence body");
    };
    assert_eq!(
        body.reject(),
        Some(&['［', '］'][..]),
        "the rejected glyph face reads back"
    );
}

#[test]
fn fields_rules_reject_missing_type_set_or_required_item_and_field_scope() {
    let error = bib_rule_rejection(
        RULE_FIELDS,
        (
            "REF-090.refs.fixture-missing-field",
            "REF-090.refs.fixture-scope",
        ),
        &[("scope = \"refs\"", "scope = \"field\"")],
    );
    assert_eq!(error.field, "scope");
    let error = bib_rule_rejection(
        RULE_FIELDS,
        (
            "REF-090.refs.fixture-missing-field",
            "REF-090.refs.fixture-no-type",
        ),
        &[("ref_type = \"M\"\n", "")],
    );
    assert_eq!(error.field, "match.ref_type");
    let error = bib_rule_rejection(
        RULE_FIELDS,
        (
            "REF-090.refs.fixture-missing-field",
            "REF-090.refs.fixture-no-require",
        ),
        &[("require = \"publication\"\n", "")],
    );
    assert_eq!(error.field, "match.require");
    let error = bib_rule_rejection(
        RULE_FIELDS,
        (
            "REF-090.refs.fixture-missing-field",
            "REF-090.refs.fixture-stray",
        ),
        &[(
            "require = \"publication\"",
            // langspec:allow 拒收样本的杂散字段记号，不是字符判定面
            "require = \"publication\"\npattern = \"，\"",
        )],
    );
    assert_eq!(error.field, "match.pattern");
}

#[test]
fn bibliography_predicates_reject_missing_key_or_face_and_unknown_codes() {
    let error = bib_rule_rejection(
        RULE_BIB_MISSING,
        (
            "REF-091.refs.fixture-missing-marker",
            "REF-091.refs.fixture-no-key",
        ),
        &[("key = \"type_marker\"\n", "")],
    );
    assert!(matches!(error.failure, PackFailure::Matcher { .. }));
    let error = bib_rule_rejection(
        RULE_BIB_MISSING,
        (
            "REF-091.refs.fixture-missing-marker",
            "REF-091.refs.fixture-unknown-code",
        ),
        &[("ref_type = [\"M\", \"J\"]", "ref_type = [\"M\", \"Q\"]")], // langspec:allow 拒收样本的未知类型码，不是字符判定面
    );
    assert!(matches!(error.failure, PackFailure::Syntax { .. }));
    let error = bib_rule_rejection(
        RULE_BIB_MISSING,
        (
            "REF-091.refs.fixture-missing-marker",
            "REF-091.refs.fixture-ref-drift",
        ),
        &[(
            "predicate = \"missing\"",
            "predicate = \"misform\"\nreject = [\"［\"]",
        )],
    );
    assert!(matches!(error.failure, PackFailure::Matcher { .. }));
    let error = bib_rule_rejection(
        RULE_BIB_MISFORM,
        (
            "REF-092.refs.fixture-marker-glyph",
            "REF-092.refs.fixture-no-face",
        ),
        &[("reject = [\"［\", \"］\"]\n", "")],
    );
    assert!(matches!(error.failure, PackFailure::Matcher { .. }));
}
