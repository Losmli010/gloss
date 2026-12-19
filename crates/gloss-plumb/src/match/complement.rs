//! 补集匹配器：目标标点集之外的字符与音标出界字符的判定面。两种形态——
//! 场景允许表补集（按入口语言取中英两份允许表，附随面按位置放行，破折号
//! 省略号家族与逐位重复的短横点号放行，字母数字与空白天然在外）与单一字符
//! 面补集（音标字段只认登记面，面外即命中）。允许表在装载期自事实表合成，
//! 本件只按语言取面与按位置判放行，判据沿现行判定器的标点检查。逐字符扫
//! 描，命中即单字符跨度；触发表全域——补集没有可枚举的首字符集，预筛恒在
//! 场。

use super::firstset::FirstSet;
use super::{Body, HitError, HitPayload, MatchCtx, TargetLang};
use crate::core::span::Span;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SceneFaces {
    pub allow_zh: Vec<char>,
    pub allow_en: Vec<char>,
    pub attached_after_zh: Vec<char>,
    pub attached_after_en: Vec<char>,
    pub attached_before_zh: Vec<char>,
    pub attached_before_en: Vec<char>,
    pub attached_between: Vec<char>,
    pub dash_ellipsis: Vec<char>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ComplementError {
    EmptyScene,
    EmptyFace,
}

impl core::fmt::Display for ComplementError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::EmptyScene => write!(f, "the scene allow faces carry an empty face"),
            Self::EmptyFace => write!(f, "the complement carries neither a scene nor a face"),
        }
    }
}

impl std::error::Error for ComplementError {}

#[derive(Debug, Clone)]
pub struct ComplementBody {
    scene: Option<SceneFaces>,
    face: Option<Vec<char>>,
    first: FirstSet,
}

impl ComplementBody {
    pub fn try_new(
        scene: Option<SceneFaces>,
        face: Option<Vec<char>>,
    ) -> Result<Self, ComplementError> {
        if scene.is_none() && face.is_none() {
            return Err(ComplementError::EmptyFace);
        }
        if face.as_ref().is_some_and(Vec::is_empty) {
            return Err(ComplementError::EmptyFace);
        }
        let empty_scene = scene.as_ref().is_some_and(|faces| {
            faces.allow_zh.is_empty()
                || faces.allow_en.is_empty()
                || faces.attached_after_zh.is_empty()
                || faces.attached_after_en.is_empty()
                || faces.attached_before_zh.is_empty()
                || faces.attached_before_en.is_empty()
                || faces.attached_between.is_empty()
                || faces.dash_ellipsis.is_empty()
        });
        if empty_scene {
            return Err(ComplementError::EmptyScene);
        }
        Ok(Self {
            scene,
            face,
            first: FirstSet::any(),
        })
    }

    pub fn scene(&self) -> Option<&SceneFaces> {
        self.scene.as_ref()
    }

    pub fn face(&self) -> Option<&[char]> {
        self.face.as_deref()
    }
}

impl Body for ComplementBody {
    fn first_set(&self) -> &FirstSet {
        &self.first
    }

    fn run(&self, ctx: &MatchCtx<'_>) -> Result<Vec<(Span, HitPayload)>, HitError> {
        let mut out = Vec::new();
        for (index, &ch) in ctx.chars.iter().enumerate() {
            let caught = match (&self.scene, &self.face) {
                (Some(faces), _) => {
                    !self.in_allow(faces, ctx.lang, ch)
                        && !self.attached(faces, ctx.lang, ctx.chars, index)
                        && !self.family_or_repeat(faces, ctx.chars, index, ch)
                }
                (None, Some(face)) => !face.contains(&ch),
                (None, None) => false,
            };
            if caught && let Ok(span) = Span::new(index, index + 1) {
                out.push((span, HitPayload::Char { found: ch }));
            }
        }
        Ok(out)
    }
}

impl ComplementBody {
    fn in_allow(&self, faces: &SceneFaces, lang: TargetLang, ch: char) -> bool {
        if ch.is_whitespace() || ch.is_alphanumeric() {
            return true;
        }
        match lang {
            TargetLang::Zh => faces.allow_zh.contains(&ch),
            TargetLang::En => faces.allow_en.contains(&ch),
        }
    }

    fn attached(&self, faces: &SceneFaces, lang: TargetLang, chars: &[char], at: usize) -> bool {
        let Some(ch) = chars.get(at).copied() else {
            return false;
        };
        let prev = if at > 0 {
            chars.get(at - 1).copied()
        } else {
            None
        };
        let next = chars.get(at + 1).copied();
        let after = match lang {
            TargetLang::Zh => &faces.attached_after_zh,
            TargetLang::En => &faces.attached_after_en,
        };
        let before = match lang {
            TargetLang::Zh => &faces.attached_before_zh,
            TargetLang::En => &faces.attached_before_en,
        };
        if after.contains(&ch) && prev.is_some_and(|ch| ch.is_ascii_digit()) {
            return true;
        }
        if before.contains(&ch) && next.is_some_and(|ch| ch.is_ascii_digit()) {
            return true;
        }
        faces.attached_between.contains(&ch)
            && prev.is_some_and(|ch| ch.is_ascii_digit())
            && next.is_some_and(|ch| ch.is_ascii_digit())
    }

    fn family_or_repeat(&self, faces: &SceneFaces, chars: &[char], at: usize, ch: char) -> bool {
        if faces.dash_ellipsis.contains(&ch) {
            return true;
        }
        if ch != '-' && ch != '.' {
            return false;
        }
        let prev = if at > 0 { chars.get(at - 1) } else { None };
        let next = chars.get(at + 1);
        prev == Some(&ch) || next == Some(&ch)
    }
}

#[cfg(test)]
mod tests {
    use super::super::Haystack;
    use super::*;
    use crate::scan::class::Sheets;
    use crate::scan::structure;

    fn scene() -> SceneFaces {
        SceneFaces {
            allow_zh: "，。、！？（）～“”‘’《》".chars().collect(),
            allow_en: ".,!?()\"'-".chars().collect(),
            attached_after_zh: "%‰°′″".chars().collect(),
            attached_after_en: "%‰°′″".chars().collect(),
            attached_before_zh: "￥".chars().collect(),
            attached_before_en: "€".chars().collect(),
            attached_between: ".,-:".chars().collect(),
            dash_ellipsis: "—–…".chars().collect(),
        }
    }

    fn body_scene() -> ComplementBody {
        ComplementBody::try_new(Some(scene()), None)
            .unwrap_or_else(|error| panic!("fixture complement must build: {error}"))
    }

    fn caught(raw: &str, body: &ComplementBody, lang: TargetLang) -> Vec<char> {
        let chars: Vec<char> = raw.chars().collect();
        let sheets = Sheets::minimal();
        let built = structure(&chars, &sheets, &[])
            .unwrap_or_else(|error| panic!("fixture structure must build: {error}"));
        let hay = Haystack::of(&chars);
        let ctx = MatchCtx::new(&chars, &built, &sheets, &hay, lang);
        body.run(&ctx)
            .unwrap_or_else(|error| panic!("fixture run must succeed: {error}"))
            .iter()
            .filter_map(|(_, payload)| match payload {
                HitPayload::Char { found } => Some(*found),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn scene_complement_catches_marks_outside_the_scene_allow_face() {
        let body = body_scene();
        assert_eq!(
            caught("他说“好的”。", &body, TargetLang::Zh),
            Vec::<char>::new(),
            "han and allowed marks stay outside the complement"
        );
        assert_eq!(caught("温度5℃高", &body, TargetLang::Zh), ['℃']);
        assert_eq!(
            caught("写「直角」引号", &body, TargetLang::Zh),
            ['「', '」']
        );
    }

    #[test]
    fn scene_complement_takes_the_allow_face_by_the_entry_language() {
        let body = body_scene();
        assert_eq!(
            caught("a,b and c.", &body, TargetLang::En),
            Vec::<char>::new()
        );
        assert_eq!(
            caught("value，done", &body, TargetLang::En),
            ['，'],
            "a zh mark in an en entry sits outside the en allow face"
        );
        assert_eq!(
            caught("value,done", &body, TargetLang::Zh),
            [','],
            "an en mark in a zh entry sits outside the zh allow face"
        );
    }

    #[test]
    fn attached_faces_pass_by_position_and_dash_family_passes() {
        let body = body_scene();
        assert_eq!(
            caught("增幅5%起", &body, TargetLang::Zh),
            Vec::<char>::new()
        );
        assert_eq!(
            caught("增幅5%起", &body, TargetLang::En),
            Vec::<char>::new()
        );
        assert_eq!(
            caught("占比%高", &body, TargetLang::Zh),
            ['%'],
            "a detached percent is judged again"
        );
        assert_eq!(
            caught("工期5-10天", &body, TargetLang::Zh),
            Vec::<char>::new(),
            "digit-flanked marks and the dash family stay out"
        );
        assert_eq!(
            caught("写——省略……号", &body, TargetLang::Zh),
            Vec::<char>::new(),
            "the dash and ellipsis family is exempt wholesale"
        );
        assert_eq!(
            caught("他说……完", &body, TargetLang::En),
            Vec::<char>::new()
        );
    }

    #[test]
    fn face_complement_catches_everything_outside_the_registered_face() {
        let body = ComplementBody::try_new(None, Some("abcefhlouəʊ˥/[](). ,".chars().collect()))
            .unwrap_or_else(|error| panic!("fixture complement must build: {error}"));
        assert_eq!(caught("həˈləʊ", &body, TargetLang::Zh), ['ˈ']);
        assert_eq!(
            caught("həˈləʊ", &body, TargetLang::En),
            ['ˈ'],
            "the entry language plays no role in face mode"
        );
        assert_eq!(
            caught("声调5˥调", &body, TargetLang::Zh),
            ['声', '调', '5', '调']
        );
    }

    #[test]
    fn complement_refuses_empty_faces_and_the_bare_mode() {
        assert!(matches!(
            ComplementBody::try_new(None, None),
            Err(ComplementError::EmptyFace)
        ));
        assert!(matches!(
            ComplementBody::try_new(None, Some(Vec::new())),
            Err(ComplementError::EmptyFace)
        ));
        let mut faces = scene();
        faces.attached_between.clear();
        assert!(matches!(
            ComplementBody::try_new(Some(faces), None),
            Err(ComplementError::EmptyScene)
        ));
        assert!(
            ComplementError::EmptyScene.to_string().contains("scene"),
            "the error is readable"
        );
    }

    #[test]
    fn complement_triggers_everywhere_for_the_prescreen() {
        let body = body_scene();
        assert!(body.first_set().is_any());
    }
}
