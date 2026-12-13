//! 包指纹：装载链终点的变更探针。指纹对包内全部文件按路径字典序折进一个
//! 六十四位整数——哈希取福勒·诺尔·沃一族（FNV）的整数折算，全程整数与按
//! 位运算，与整库零浮点、零随机、零时钟的纪律一致；探针只回答“包变没变”，
//! 不承担防碰撞与防伪造的安全职责，密码学哈希与第三方依赖不因此进图。清
//! 单与嵌入的原始文本一并入账：同一份内容换个路径落位，指纹即变——缓存
//! 与差分以指纹对齐。

const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;
pub const FINGERPRINT_FORMAT: &str = "gloss-plumb-pack-v1";

fn fold(state: u64, bytes: &[u8]) -> u64 {
    bytes.iter().fold(state, |acc, byte| {
        (acc ^ u64::from(*byte)).wrapping_mul(FNV_PRIME)
    })
}

pub fn fingerprint(files: &[(String, String)]) -> u64 {
    let mut state = fold(FNV_OFFSET, FINGERPRINT_FORMAT.as_bytes());
    let mut ordered: Vec<&(String, String)> = files.iter().collect();
    ordered.sort_by(|left, right| left.0.cmp(&right.0));
    for (path, text) in ordered {
        state = fold(state, path.as_bytes());
        state = fold(state, &[0]);
        state = fold(state, text.as_bytes());
        state = fold(state, &[0xFF]);
    }
    state
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fingerprint_is_stable_for_the_same_input() {
        let files = vec![
            (
                "rules/a.toml".to_owned(),
                "id = \"C1-001.character.x\"".to_owned(),
            ),
            (
                "facts/han.toml".to_owned(),
                "[meta]\nname = \"han\"".to_owned(),
            ),
        ];
        assert_eq!(fingerprint(&files), fingerprint(&files));
    }

    #[test]
    fn fingerprint_moves_with_content_path_and_order() {
        let base = vec![("rules/a.toml".to_owned(), "one".to_owned())];
        let content = vec![("rules/a.toml".to_owned(), "two".to_owned())];
        let path = vec![("rules/b.toml".to_owned(), "one".to_owned())];
        let seed = fingerprint(&base);
        assert_ne!(
            seed,
            fingerprint(&content),
            "content change moves the digest"
        );
        assert_ne!(seed, fingerprint(&path), "path change moves the digest");
        let pair = vec![
            ("rules/a.toml".to_owned(), "one".to_owned()),
            ("rules/b.toml".to_owned(), "two".to_owned()),
        ];
        let swapped = vec![
            ("rules/b.toml".to_owned(), "two".to_owned()),
            ("rules/a.toml".to_owned(), "one".to_owned()),
        ];
        assert_eq!(
            fingerprint(&pair),
            fingerprint(&swapped),
            "the digest is order-insensitive: files fold in path order"
        );
    }

    #[test]
    fn empty_pack_digests_to_the_format_marker_alone() {
        let empty = fingerprint(&[]);
        assert_ne!(empty, 0, "the empty digest is the format hash, not zero");
        assert_ne!(empty, fingerprint(&[("x".to_owned(), String::new())]));
    }

    #[test]
    fn path_content_boundary_resists_concatenation() {
        let split = vec![("rules/a".to_owned(), "b.toml".to_owned())];
        let joined = vec![("rules/ab.toml".to_owned(), String::new())];
        assert_ne!(
            fingerprint(&split),
            fingerprint(&joined),
            "the zero separator keeps path and content from merging"
        );
    }
}
