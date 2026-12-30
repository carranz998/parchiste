use super::super::catalog::{all, Limit};
use super::super::test_support::ability;
use super::*;
use std::collections::HashSet;

fn filter(matching: TagMatch, tags: &[&str]) -> TagFilter {
    let tags = tags.iter().map(|t| t.to_string()).collect();
    TagFilter { tags, matching }
}

/// Searches with each of the tags as a filter of its own.
fn found(text: &str, tags: &[&str]) -> Vec<AbilityRef> {
    let filters: Vec<_> = tags.iter().map(|&t| filter(TagMatch::Any, &[t])).collect();
    search(text, &filters)
}

fn dimension(name: &str) -> &'static [&'static str] {
    DIMENSIONS.iter().find(|(n, _)| *n == name).unwrap().1
}

#[test]
fn every_ability_has_known_tags() {
    let known: Vec<&str> = DIMENSIONS.iter().flat_map(|d| d.1).copied().collect();
    let unique: HashSet<&str> = known.iter().copied().collect();
    assert_eq!(known.len(), unique.len(), "a tag is in two dimensions");
    for ability in all() {
        let own: HashSet<&str> = ability.tags.iter().copied().collect();
        assert_eq!(own.len(), ability.tags.len(), "{ability:?} repeats a tag");
        assert!(own.is_subset(&unique), "{ability:?}: {own:?}");
        for name in ["Effect", "Trigger", "Target", "Limit", "Playstyle"] {
            let any = dimension(name).iter().any(|tag| own.contains(tag));
            assert!(any, "{ability:?} has no {name}");
        }
    }
}

#[test]
fn every_tag_is_used() {
    for tag in DIMENSIONS.iter().flat_map(|d| d.1) {
        assert!(!found("", &[tag]).is_empty(), "{tag}");
    }
}

#[test]
fn limit_tags_say_what_the_game_does() {
    for ability in all() {
        let tag = match ability.limit() {
            Some(Limit::Turn) => "once-per-turn",
            Some(Limit::Key) => "once-per-key",
            Some(Limit::KeySpent) => "recharges",
            None => continue,
        };
        assert!(ability.tags.contains(&tag), "{ability:?} is not {tag}");
    }
}

#[test]
fn searches_by_tags_and_words() {
    assert!(found("", &[]).into_iter().eq(all()));
    // Every filter has to accept it.
    let both = found("", &["on-capture", "gain-points"]);
    assert!(both.contains(&ability("Point Thief")) && !both.contains(&ability("Ambush")));
    // Typed tags and words, in any case.
    assert!(found("ON-CAPTURE points", &[]).contains(&ability("Point Thief")));
    assert_eq!(
        found("doorstep ambush", &["on-exit"]),
        [ability("Doorstep Ambush")]
    );
    assert!(found("doorstep ambush", &["on-bank"]).is_empty());
}

#[test]
fn combines_the_tags_of_a_filter() {
    let has = |ability: AbilityRef, tag: &str| found("", &[tag]).contains(&ability);
    let pair = ["jump", "capture"];
    let by = |matching| search("", &[filter(matching, &pair)]);
    let expect = |test: fn(bool, bool) -> bool| -> Vec<AbilityRef> {
        all()
            .filter(|&n| test(has(n, pair[0]), has(n, pair[1])))
            .collect()
    };
    assert_eq!(by(TagMatch::Any), expect(|a, b| a || b));
    assert_eq!(by(TagMatch::All), expect(|a, b| a && b));
    assert_eq!(by(TagMatch::None), expect(|a, b| !a && !b));
    let (both, neither) = (ability("Doorstep Ambush"), ability("Deposit Guard"));
    assert!(by(TagMatch::All).contains(&both) && by(TagMatch::None).contains(&neither));

    // Each filter is combined in its own way.
    let mixed = search(
        "",
        &[
            filter(TagMatch::All, &pair),
            filter(TagMatch::None, &["on-roll", "on-exit"]),
        ],
    );
    assert!(!mixed.contains(&both));
    assert!(mixed.iter().all(|n| by(TagMatch::All).contains(n)));

    for matching in [TagMatch::Any, TagMatch::All, TagMatch::None] {
        assert!(search("", &[filter(matching, &[])]).into_iter().eq(all()));
    }
}
