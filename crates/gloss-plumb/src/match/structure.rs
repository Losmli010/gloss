//! 配对与范围两个结构消费件。范围记号以记号清单随区域表交出，本件不再重
//! 复扫描：按记号种类、分隔号与百分号声明过滤结构层的记号表；百分号范围带
//! 尾随百分号，声明不放行时不取。配对件按规则声明的家族走配对栈判方向——
//! 家族的检出字符集在构造期校验（无检出字符的家族是盲家族，拒绝），英文邻
//! 接缺省开、声明即关；检出字符落在适配器送入的外部区域（代码片段）与计量
//! 记号区（前邻数字的分秒号与英寸记号）时不进栈，与结构层装配同一约定。
//! 两件的触发表读各自键面：范围记号一律数字起手，配对取家族检出字符。

#[cfg(test)]
use super::TargetLang;
use super::firstset::FirstSet;
use super::{Body, HitError, HitPayload, MatchCtx};
use crate::core::span::Span;
use crate::scan::RegionKind;
use crate::scan::pairing::{self, Family};
use crate::scan::range::RangeKind;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PairsError {
    EmptyFamilyName,
    BlindFamily,
    EmptyGroup,
}

impl core::fmt::Display for PairsError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::EmptyFamilyName => write!(f, "the pairing family name is empty"),
            Self::BlindFamily => write!(f, "the pairing family detects no character"),
            Self::EmptyGroup => write!(f, "the pairing group carries no family"),
        }
    }
}

impl std::error::Error for PairsError {}

#[derive(Debug, Clone)]
pub struct PairsBody {
    name: String,
    family: Family,
    skip_english: bool,
    first: FirstSet,
}

impl PairsBody {
    pub fn try_new(name: &str, family: Family, skip_english: bool) -> Result<Self, PairsError> {
        if name.is_empty() {
            return Err(PairsError::EmptyFamilyName);
        }
        if detection_chars(&family).is_empty() {
            return Err(PairsError::BlindFamily);
        }
        let first = FirstSet::from_chars(detection_chars(&family));
        Ok(Self {
            name: name.to_owned(),
            family,
            skip_english,
            first,
        })
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn family(&self) -> &Family {
        &self.family
    }

    pub fn skips_english(&self) -> bool {
        self.skip_english
    }
}

impl Body for PairsBody {
    fn first_set(&self) -> &FirstSet {
        &self.first
    }

    fn run(&self, ctx: &MatchCtx<'_>) -> Result<Vec<(Span, HitPayload)>, HitError> {
        let mut skip: Vec<Span> = ctx.structure.regions().table(RegionKind::External).to_vec();
        skip.extend(ctx.structure.regions().table(RegionKind::MeasureMark));
        let convention = pairing::Convention {
            family: &self.family,
            skip_english: self.skip_english,
            skip: &skip,
            sheets: ctx.sheets,
        };
        let resolved = pairing::resolve(ctx.chars, &convention).map_err(HitError::Coverage)?;
        if !resolved.unclosed().is_empty() {
            return Ok(resolved
                .unclosed()
                .iter()
                .filter_map(|index| {
                    Some((
                        Span::new(*index, index + 1).ok()?,
                        HitPayload::PairsUnclosed {
                            family: self.name.clone(),
                        },
                    ))
                })
                .collect());
        }
        Ok(resolved
            .into_pairs()
            .into_iter()
            .map(|span| {
                (
                    span,
                    HitPayload::Pairs {
                        family: self.name.clone(),
                    },
                )
            })
            .collect())
    }
}

fn detection_chars(family: &Family) -> Vec<char> {
    let mut chars: Vec<char> = family.neutral.clone();
    if let Some(open) = family.open {
        chars.push(open);
    }
    if let Some(close) = family.close {
        chars.push(close);
    }
    chars
}

#[derive(Debug, Clone)]
pub struct PairsGroup {
    bodies: Vec<PairsBody>,
    first: FirstSet,
}

impl PairsGroup {
    pub fn try_new(bodies: Vec<PairsBody>) -> Result<Self, PairsError> {
        if bodies.is_empty() {
            return Err(PairsError::EmptyGroup);
        }
        let chars = bodies
            .iter()
            .flat_map(|body| detection_chars(body.family()))
            .collect::<Vec<char>>();
        Ok(Self {
            bodies,
            first: FirstSet::from_chars(chars),
        })
    }

    pub fn bodies(&self) -> &[PairsBody] {
        &self.bodies
    }
}

impl Body for PairsGroup {
    fn first_set(&self) -> &FirstSet {
        &self.first
    }

    fn run(&self, ctx: &MatchCtx<'_>) -> Result<Vec<(Span, HitPayload)>, HitError> {
        let mut out = Vec::new();
        for body in &self.bodies {
            out.extend(body.run(ctx)?);
        }
        Ok(out)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RangeError {
    EmptyAccepted,
    EmptySeparators,
    DuplicateSeparator { separator: char },
}

impl core::fmt::Display for RangeError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::EmptyAccepted => write!(f, "the accepted range kinds are empty"),
            Self::EmptySeparators => write!(f, "the separator set is empty"),
            Self::DuplicateSeparator { separator } => {
                write!(f, "separator {separator:?} appears more than once")
            }
        }
    }
}

impl std::error::Error for RangeError {}

#[derive(Debug, Clone)]
pub struct RangeBody {
    accepted: Vec<RangeKind>,
    separators: Vec<char>,
    allow_percent: bool,
    first: FirstSet,
}

impl RangeBody {
    pub fn try_new(
        accepted: Vec<RangeKind>,
        separators: Vec<char>,
        allow_percent: bool,
    ) -> Result<Self, RangeError> {
        if accepted.is_empty() {
            return Err(RangeError::EmptyAccepted);
        }
        if separators.is_empty() {
            return Err(RangeError::EmptySeparators);
        }
        let mut sorted = separators;
        sorted.sort_unstable();
        let duplicated = sorted
            .windows(2)
            .find(|pair| pair.first() == pair.get(1))
            .and_then(|pair| pair.first().copied());
        if let Some(separator) = duplicated {
            return Err(RangeError::DuplicateSeparator { separator });
        }
        Ok(Self {
            accepted,
            separators: sorted,
            allow_percent,
            first: FirstSet::from_chars(('0'..='9').chain('０'..='９')),
        })
    }

    pub fn accepted(&self) -> &[RangeKind] {
        &self.accepted
    }

    pub fn separators(&self) -> &[char] {
        &self.separators
    }

    pub fn allows_percent(&self) -> bool {
        self.allow_percent
    }
}

impl Body for RangeBody {
    fn first_set(&self) -> &FirstSet {
        &self.first
    }

    fn run(&self, ctx: &MatchCtx<'_>) -> Result<Vec<(Span, HitPayload)>, HitError> {
        let mut out = Vec::new();
        for token in ctx.structure.ranges() {
            if !self.accepted.contains(&token.kind()) {
                continue;
            }
            if token.kind() == RangeKind::PercentRange && !self.allow_percent {
                continue;
            }
            let separator = match ctx.chars.get(token.left().end()) {
                Some(ch) => *ch,
                None => continue,
            };
            if self.separators.binary_search(&separator).is_err() {
                continue;
            }
            out.push((
                token.span(),
                HitPayload::Range {
                    kind: token.kind(),
                    left: token.left(),
                    right: token.right(),
                    separator,
                },
            ));
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::super::Haystack;
    use super::*;
    use crate::core::span::Span as TestSpan;
    use crate::scan::class::Sheets as TestSheets;
    use crate::scan::structure as scan_structure;

    fn span(start: usize, end: usize) -> TestSpan {
        TestSpan::new(start, end)
            .unwrap_or_else(|error| panic!("fixture span must be valid: {error}"))
    }

    fn with_ctx<T>(
        raw: &str,
        external: &[TestSpan],
        inspect: impl FnOnce(&MatchCtx<'_>) -> T,
    ) -> T {
        let chars: Vec<char> = raw.chars().collect();
        let sheets = TestSheets::minimal();
        let built = scan_structure(&chars, &sheets, external)
            .unwrap_or_else(|error| panic!("fixture structure must build: {error}"));
        let hay = Haystack::of(&chars);
        let ctx = MatchCtx::new(&chars, &built, &sheets, &hay, TargetLang::Zh);
        inspect(&ctx)
    }

    fn ranges(ctx: &MatchCtx<'_>, body: &RangeBody) -> Vec<(usize, usize, RangeKind)> {
        body.run(ctx)
            .unwrap_or_else(|error| panic!("fixture run must succeed: {error}"))
            .iter()
            .map(|(span, payload)| match payload {
                HitPayload::Range { kind, .. } => (span.start(), span.end(), *kind),
                _ => panic!("fixture hits must be ranges"),
            })
            .collect()
    }

    #[test]
    fn range_body_filters_tokens_by_kind_and_separator() {
        let body = RangeBody::try_new(vec![RangeKind::NumericRange], vec!['-', '－'], false)
            .unwrap_or_else(|error| panic!("fixture range body must build: {error}"));
        let found = with_ctx("工期3-5个，10－20米，2010—2020年", &[], |ctx| {
            ranges(ctx, &body)
        });
        assert_eq!(
            found,
            vec![
                (2, 5, RangeKind::NumericRange),
                (7, 12, RangeKind::NumericRange)
            ],
            "the year form rides an em dash and sits outside the accepted kinds"
        );
    }

    #[test]
    fn percent_ranges_pass_only_when_declared() {
        let strict = RangeBody::try_new(vec![RangeKind::NumericRange], vec!['-'], false)
            .unwrap_or_else(|error| panic!("fixture range body must build: {error}"));
        let found = with_ctx("增幅5-10%平缓", &[], |ctx| ranges(ctx, &strict));
        assert!(
            found.is_empty(),
            "a percent range stays out when the body declines it"
        );
        let permitting = RangeBody::try_new(
            vec![RangeKind::PercentRange, RangeKind::NumericRange],
            vec!['-'],
            true,
        )
        .unwrap_or_else(|error| panic!("fixture range body must build: {error}"));
        let found = with_ctx("增幅5-10%平缓", &[], |ctx| ranges(ctx, &permitting));
        assert_eq!(found, vec![(2, 7, RangeKind::PercentRange)]);
    }

    #[test]
    fn range_body_rejects_empty_faces_and_duplicate_separators() {
        assert!(matches!(
            RangeBody::try_new(Vec::new(), vec!['-'], false),
            Err(RangeError::EmptyAccepted)
        ));
        assert!(matches!(
            RangeBody::try_new(vec![RangeKind::NumericRange], Vec::new(), false),
            Err(RangeError::EmptySeparators)
        ));
        assert!(matches!(
            RangeBody::try_new(vec![RangeKind::NumericRange], vec!['-', '-'], false),
            Err(RangeError::DuplicateSeparator { separator: '-' })
        ));
        assert!(
            RangeError::DuplicateSeparator { separator: '-' }
                .to_string()
                .contains("more than once")
        );
    }

    #[test]
    fn pairs_body_yields_family_pairs_and_skips_external_spans() {
        let family = Family::double_quotes(TestSheets::minimal().curly());
        let body = PairsBody::try_new("double", family, true)
            .unwrap_or_else(|error| panic!("fixture pairs body must build: {error}"));
        let found = with_ctx("他说“外层”与“内层”好", &[], |ctx| {
            body.run(ctx)
                .unwrap_or_else(|error| panic!("fixture run must succeed: {error}"))
                .iter()
                .map(|(span, payload)| match payload {
                    HitPayload::Pairs { family } => (span.start(), span.end(), family.clone()),
                    _ => panic!("fixture hits must be pairs"),
                })
                .collect::<Vec<_>>()
        });
        assert_eq!(
            found,
            vec![(2, 6, "double".to_owned()), (7, 11, "double".to_owned())]
        );
        let found = with_ctx("他说“代码”好", &[span(2, 6)], |ctx| {
            body.run(ctx)
                .unwrap_or_else(|error| panic!("fixture run must succeed: {error}"))
        });
        assert!(
            found.is_empty(),
            "a quote pair inside an external region does not pair"
        );
    }

    #[test]
    fn pairs_group_runs_each_family_and_triggers_on_the_char_union() {
        let curly = Family::double_quotes(TestSheets::minimal().curly());
        let straight = Family {
            open: Some('‘'),
            close: Some('’'),
            neutral: vec!['\'', '＇', '′'],
        };
        let double =
            PairsBody::try_new("double", curly, true).unwrap_or_else(|e| panic!("fixture: {e}"));
        let single =
            PairsBody::try_new("single", straight, true).unwrap_or_else(|e| panic!("fixture: {e}"));
        let group =
            PairsGroup::try_new(vec![double, single]).unwrap_or_else(|e| panic!("fixture: {e}"));
        assert_eq!(group.bodies().len(), 2);
        let found = with_ctx("他说“外”与‘内’好", &[], |ctx| {
            group
                .run(ctx)
                .unwrap_or_else(|error| panic!("fixture run must succeed: {error}"))
                .iter()
                .filter_map(|(_, payload)| match payload {
                    HitPayload::Pairs { family } => Some(family.clone()),
                    _ => None,
                })
                .collect::<Vec<_>>()
        });
        assert_eq!(
            found,
            vec!["double".to_owned(), "single".to_owned()],
            "each family pairs on its own stack"
        );
        let ranges = group.first_set().ranges();
        let covers = |ch: char| {
            ranges
                .iter()
                .any(|&(start, end)| (ch as u32) >= start && (ch as u32) <= end)
        };
        assert!(
            covers('“') && covers('\''),
            "the trigger set unions both families"
        );
        assert!(matches!(
            PairsGroup::try_new(Vec::new()),
            Err(PairsError::EmptyGroup)
        ));
    }

    #[test]
    fn pairs_body_rejects_empty_names_and_blind_families() {
        let family = Family::double_quotes(TestSheets::minimal().curly());
        assert!(matches!(
            PairsBody::try_new("", family.clone(), true),
            Err(PairsError::EmptyFamilyName)
        ));
        let blind = Family {
            open: None,
            close: None,
            neutral: Vec::new(),
        };
        assert!(matches!(
            PairsBody::try_new("double", blind, true),
            Err(PairsError::BlindFamily)
        ));
        assert!(
            PairsError::BlindFamily.to_string().contains("detects"),
            "the error is readable"
        );
    }
}
