//! Which release is newer than this program. The page asks GitHub, and only
//! when the person wants to know.
use serde::Serialize;

/// Nobody needs more, and the list comes from the net.
const MOST: usize = 100;

#[derive(Debug, PartialEq, Serialize)]
pub struct Newer {
    /// Of this program.
    pub version: &'static str,
    /// The newest one, if it is newer.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub newer: Option<String>,
}

/// `v1.2.3` or `1.2.3` and nothing else.
fn numbers(tag: &str) -> Option<[u32; 3]> {
    let mut parts = tag.strip_prefix('v').unwrap_or(tag).split('.');
    let mut next = || {
        let part = parts.next()?;
        let digits = part.bytes().all(|b| b.is_ascii_digit());
        part.parse().ok().filter(|_| digits)
    };
    let all = [next()?, next()?, next()?];
    parts.next().is_none().then_some(all)
}

fn among(version: &'static str, tags: &[String]) -> Newer {
    let all = tags.iter().take(MOST).filter_map(|t| numbers(t));
    let newest = all.max().filter(|&n| Some(n) > numbers(version));
    Newer {
        version,
        newer: newest.map(|[a, b, c]| format!("{a}.{b}.{c}")),
    }
}

pub fn newer(tags: &[String]) -> Newer {
    among(env!("CARGO_PKG_VERSION"), tags)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_newest_release_is_found_whatever_else_is_in_the_list() {
        let found = |tags: &[&str]| {
            let tags: Vec<_> = tags.iter().map(ToString::to_string).collect();
            among("0.9.2", &tags).newer
        };
        assert_eq!(found(&[]), None);
        assert_eq!(found(&["v0.9.2", "v0.9.1"]), None);
        // By numbers and not by letters, and in any order.
        let new = Some("0.10.0".to_string());
        assert_eq!(found(&["v0.9.9", "v0.10.0", "v0.9.1"]), new);
        let strange = [
            "",
            "v1",
            "v1.0",
            "v1.0.0.0",
            "v1.0.0-beta",
            "v+1.0.0",
            "v1.0.x",
            "vv1.0.0",
            "v99999999999.0.0",
            "<b>1.0.0</b>",
            " 1.0.0",
        ];
        assert_eq!(found(&strange), None);
        assert_eq!(found(&["0.9.3"]), Some("0.9.3".into()));
    }
}
