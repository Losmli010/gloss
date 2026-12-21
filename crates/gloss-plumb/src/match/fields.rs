//! 著录项目匹配器：文献类型表的行式判断——“某种文献类型缺某个著录项目”
//! 的封闭二元组（类型集、必备项目），规则本身就是类型表（设计 5.10）。判定
//! 走文献条目表：条目带显式类型标识、归一类型落在声明的类型集、必备项目缺
//! 位，三者齐备即报条目区间；缺项守卫（bib_guard）先行挡掉畸形条目——宁漏
//! 不误。显式标识是本匹配器的门槛：推断类型只用于类型不可判时的静默兜底，
//! 不做缺项比对，与原式（plumb）的类型置信度门槛同构。整篇作用面只判不改，
//! 产出区间交运行入口折成只报发现；本层不写日志、不读时钟、不取随机数、不
//! 做输入输出。

use serde::Deserialize;

use crate::core::span::Span;
use crate::scan::document::{BibEntry, BibItemName, BibKind};

use super::bib_guard;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum BibKindName {
    #[serde(rename = "M")]
    M,
    #[serde(rename = "J")]
    J,
    #[serde(rename = "D")]
    D,
    #[serde(rename = "C")]
    C,
    #[serde(rename = "S")]
    S,
    #[serde(rename = "P")]
    P,
    #[serde(rename = "N")]
    N,
    #[serde(rename = "R")]
    R,
    #[serde(rename = "A")]
    A,
    #[serde(rename = "Z")]
    Z,
    #[serde(rename = "EB")]
    Eb,
    #[serde(rename = "DB")]
    Db,
    #[serde(rename = "CP")]
    Cp,
    #[serde(rename = "CM")]
    Cm,
    #[serde(rename = "DS")]
    Ds,
    #[serde(rename = "G")]
    G,
    #[serde(rename = "PP")]
    Pp,
}

impl From<BibKindName> for BibKind {
    fn from(name: BibKindName) -> Self {
        match name {
            BibKindName::M => Self::M,
            BibKindName::J => Self::J,
            BibKindName::D => Self::D,
            BibKindName::C => Self::C,
            BibKindName::S => Self::S,
            BibKindName::P => Self::P,
            BibKindName::N => Self::N,
            BibKindName::R => Self::R,
            BibKindName::A => Self::A,
            BibKindName::Z => Self::Z,
            BibKindName::Eb => Self::Eb,
            BibKindName::Db => Self::Db,
            BibKindName::Cp => Self::Cp,
            BibKindName::Cm => Self::Cm,
            BibKindName::Ds => Self::Ds,
            BibKindName::G => Self::G,
            BibKindName::Pp => Self::Pp,
        }
    }
}

pub(crate) fn bib_item_of(key: super::KeyName) -> Option<BibItemName> {
    use super::KeyName as K;
    Some(match key {
        K::BibAuthors => BibItemName::Authors,
        K::BibTitle => BibItemName::Title,
        K::BibTypeMarker => BibItemName::TypeMarker,
        K::BibPublication => BibItemName::Publication,
        K::BibPlace => BibItemName::Place,
        K::BibStandardNumber => BibItemName::StandardNumber,
        K::BibPatentNumber => BibItemName::PatentNumber,
        K::BibIssueDate => BibItemName::IssueDate,
        K::BibYear => BibItemName::Year,
        K::BibVolumeIssue => BibItemName::VolumeIssue,
        K::BibPages => BibItemName::Pages,
        K::BibEdition => BibItemName::Edition,
        K::BibUrl => BibItemName::Url,
        K::BibAccessDate => BibItemName::AccessDate,
        K::BibUpdateDate => BibItemName::UpdateDate,
        _ => return None,
    })
}

#[derive(Debug, Clone)]
pub struct FieldsBody {
    ref_type: Vec<BibKind>,
    require: BibItemName,
}

impl FieldsBody {
    pub fn try_new(ref_type: Vec<BibKind>, require: BibItemName) -> Result<Self, FieldsError> {
        if ref_type.is_empty() {
            return Err(FieldsError::TypeEmpty);
        }
        if ref_type.contains(&BibKind::Unknown) {
            return Err(FieldsError::TypeUnknown);
        }
        if require == BibItemName::TypeMarker {
            return Err(FieldsError::RequireTypeMarker);
        }
        Ok(Self { ref_type, require })
    }

    pub fn ref_type(&self) -> &[BibKind] {
        &self.ref_type
    }

    pub fn require(&self) -> BibItemName {
        self.require
    }

    pub fn run(&self, chars: &[char], doc: &crate::scan::document::DocumentElements) -> Vec<Span> {
        bib_guard::admitted(chars, doc.bib_entries())
            .into_iter()
            .filter(|entry| {
                entry.item(BibItemName::TypeMarker).is_some()
                    && self.ref_type.contains(&entry.kind())
                    && entry.item(self.require).is_none()
            })
            .map(BibEntry::span)
            .collect()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FieldsError {
    TypeEmpty,
    TypeUnknown,
    RequireTypeMarker,
}

impl core::fmt::Display for FieldsError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::TypeEmpty => write!(f, "the fields matcher must name at least one type"),
            Self::TypeUnknown => write!(
                f,
                "the unknown type carries no required fields and never joins the table"
            ),
            Self::RequireTypeMarker => write!(
                f,
                "the type marker rides on the missing predicate, not the fields matcher"
            ),
        }
    }
}

impl std::error::Error for FieldsError {}

#[cfg(test)]
mod tests {
    #![allow(
        clippy::indexing_slicing,
        reason = "夹具按字符位切片取条目文本，位由同一夹具的扫描结果给出恒在界内"
    )]

    use crate::scan::document::{self, BibKind};

    use super::*;

    fn entries_of(raw: &str) -> (Vec<char>, crate::scan::document::DocumentElements) {
        let chars: Vec<char> = raw.chars().collect();
        let doc = document::scan_document(&chars, &[], &[])
            .unwrap_or_else(|error| panic!("fixture scan must build: {error}"));
        (chars, doc)
    }

    fn spans(raw: &str, ref_type: &[BibKind], require: BibItemName) -> (Vec<String>, usize) {
        let (chars, doc) = entries_of(raw);
        let body = FieldsBody::try_new(ref_type.to_vec(), require)
            .unwrap_or_else(|error| panic!("fixture body must build: {error}"));
        let spans = body.run(&chars, &doc);
        let texts = spans
            .iter()
            .map(|span| chars[span.start()..span.end()].iter().collect::<String>())
            .collect();
        (texts, spans.len())
    }

    #[test]
    fn constructor_refuses_empty_or_unknown_types_and_marker_require() {
        assert!(matches!(
            FieldsBody::try_new(Vec::new(), BibItemName::Publication),
            Err(FieldsError::TypeEmpty)
        ));
        assert!(matches!(
            FieldsBody::try_new(vec![BibKind::Unknown], BibItemName::Publication),
            Err(FieldsError::TypeUnknown)
        ));
        assert!(matches!(
            FieldsBody::try_new(vec![BibKind::M], BibItemName::TypeMarker),
            Err(FieldsError::RequireTypeMarker)
        ));
        let message = FieldsError::RequireTypeMarker.to_string();
        assert!(message.contains("missing predicate"), "{message}");
    }

    #[test]
    fn monograph_missing_publication_reports_the_entry_span() {
        let raw = "正文。\n\n参考文献\n[1] 王力. 汉语史稿[M]. 1980.\n";
        let (texts, count) = spans(raw, &[BibKind::M], BibItemName::Publication);
        assert_eq!(count, 1);
        assert_eq!(texts, vec!["[1] 王力. 汉语史稿[M]. 1980.".to_owned()]);
    }

    #[test]
    fn complete_entries_and_other_types_stay_silent() {
        let raw = "参考文献\n[1] 王力. 汉语史稿[M]. 北京: 中华书局, 1980: 12-15.\n[2] 李四. 论文[J]. 中国科学, 2020, 12(3): 45-56.\n";
        let (texts, count) = spans(raw, &[BibKind::M], BibItemName::Publication);
        assert_eq!(
            (texts, count),
            (Vec::<String>::new(), 0),
            "the monograph is complete"
        );
        let (texts, count) = spans(raw, &[BibKind::J], BibItemName::Pages);
        assert_eq!(
            (texts, count),
            (Vec::<String>::new(), 0),
            "the journal entry is complete; the monograph is out of the type set"
        );
    }

    #[test]
    fn inferred_and_unknown_type_entries_stay_silent_on_missing_fields() {
        let raw = "参考文献\n[1] 王力. 汉语史稿. 北京: 中华书局.\n[2] 赵六. 残条[Q]. 1980.\n";
        let (texts, count) = spans(raw, &[BibKind::M], BibItemName::Year);
        assert_eq!(
            (texts, count),
            (Vec::<String>::new(), 0),
            "inferred types carry no explicit marker; unknown types sit outside the table"
        );
    }

    #[test]
    fn shared_type_sets_judge_each_declared_kind() {
        let raw = "参考文献\n[1] 王力. 汉语史稿[M]. 中华书局, 1980.\n[2] 李四. 学位论文[D]. 北京大学, 2019.\n";
        let (texts, count) = spans(raw, &[BibKind::M, BibKind::D], BibItemName::Place);
        assert_eq!(count, 2, "both entries miss the place item");
        assert_eq!(texts.len(), 2);
    }
}
