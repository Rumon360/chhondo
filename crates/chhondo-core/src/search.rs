use crate::commands::PaletteItem;
use nucleo_matcher::{
    pattern::{AtomKind, CaseMatching, Normalization, Pattern},
    Config, Matcher, Utf32Str,
};

/// Indices into `items`, best match first. An empty query keeps the original order.
pub fn rank(query: &str, items: &[PaletteItem]) -> Vec<usize> {
    let q = query.trim();
    if q.is_empty() {
        return (0..items.len()).collect();
    }
    let mut config = Config::DEFAULT;
    config.prefer_prefix = true;
    let mut matcher = Matcher::new(config);
    let pattern = Pattern::new(q, CaseMatching::Ignore, Normalization::Smart, AtomKind::Fuzzy);
    let mut buf = Vec::new();
    let mut scored: Vec<(u32, usize)> = items
        .iter()
        .enumerate()
        .filter_map(|(i, it)| {
            let hay = format!("{} {}", it.title, it.subtitle);
            let s = pattern.score(Utf32Str::new(&hay, &mut buf), &mut matcher)?;
            Some((s, i))
        })
        .collect();
    scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    scored.into_iter().map(|(_, i)| i).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{Command, Group};

    fn item(t: &str) -> PaletteItem {
        PaletteItem { group: Group::Actions, title: t.into(), subtitle: String::new(), command: Command::Next }
    }

    #[test]
    fn rank_prefers_prefix_match() {
        let items = [item("Show overview"), item("New desktop"), item("Desktop 1")];
        assert_eq!(rank("desk", &items)[0], 2);
    }

    #[test]
    fn rank_handles_empty_query_returns_all_in_order() {
        let items = [item("a"), item("b"), item("c")];
        assert_eq!(rank("  ", &items), vec![0, 1, 2]);
    }

    #[test]
    fn rank_non_ascii_and_empty_titles_do_not_panic() {
        let items = [item(""), item("日本語のウィンドウ"), item("Café 🚀")];
        let _ = rank("日", &items);
        let _ = rank("🚀", &items);
        assert_eq!(rank("caf", &items), vec![2]);
    }

    #[test]
    fn rank_filters_non_matches() {
        assert!(rank("zzz", &[item("Next desktop")]).is_empty());
    }
}
