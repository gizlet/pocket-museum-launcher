use super::*;
use crate::catalog::{Availability, Platform};

fn game(title: &str, subtitle: &str) -> Game {
    Game {
        id: "dev.mock.ember-78".into(),
        title: title.into(),
        subtitle: subtitle.into(),
        platform: Platform::Gbc,
        availability: Availability::Ready,
        art: None,
        alternative_art: Vec::new(),
        serial: 1,
        installed_at: 0,
        last_played_at: 0,
    }
}

#[test]
fn searches_both_names_and_short_id_without_crossing_boundaries() {
    let index = Index::new(&[game("星际巡逻 ２", "Stár Patrol 2"), game("１９４２", "")]);
    for query in [
        "",
        "XJXL2",
        "xingjixunluo2",
        "JIXUN",
        "XINGJXL",
        "际巡",
        "巡逻2",
        "STARPATROL2",
        "PaTról",
        "EMBER78",
    ] {
        assert!(index.matches(0, query), "{query}");
    }
    for query in ["DEV", "MOCK", "2STAR", "2EMBER", "XLSTAR", "XJXL3", "陌生"] {
        assert!(!index.matches(0, query), "{query}");
    }
    assert_eq!(index.title(0), "xingjixunluo2");
    assert_eq!(index.initial(0), 'X');
    assert_eq!(index.title(1), "1942");
    assert_eq!(index.initial(1), '1');
    assert!(index.matches(1, "942"));
    assert!(!Index::new(&[]).matches(0, ""));
}

#[test]
fn permits_multiple_polyphones_and_traditional_han_in_either_name() {
    let index = Index::new(&[game("重慶音樂DX 3", ""), game("Cloud Wander", "雲上旅人")]);
    for q in ["CQYYDX3", "ZQYLDX", "CHONGQINGYINYUEDX3", "YINYU", "慶音樂"] {
        assert!(index.matches(0, q), "{q}");
    }
    assert!(!index.matches(0, "QYINDX"));
    assert!(index.matches(1, "YSLR"));
    assert!(index.matches(1, "YUNSHANGLVREN"));
    assert!(index.matches(1, "LUREN"));
    assert_eq!(index.initial(1), 'C');
}

#[test]
fn unambiguous_original_names_join_sequels_in_any_catalog_order() {
    let mut games = [
        game("星际巡逻２（美版）", "Star Patrol II (USA)"),
        game("Star Patrol", ""),
        game("Star Patrol III: New Dawn", ""),
        game("星际巡逻 4：归途", ""),
        game("Star Patrol Ⅴ - Return [Japan]", ""),
        game("STAR PATROL (USA, Europe) (Rev 1)", ""),
    ];
    for _ in 0..2 {
        let index = Index::new(&games);
        for (i, g) in games.iter().enumerate() {
            assert_eq!(index.series(i), "star patrol", "{}", g.title);
            assert_eq!(index.related(i), games.len());
        }
        games.reverse();
    }
}

#[test]
fn preserves_boundaries_dates_homophones_and_conflicting_localizations() {
    let games = [
        game("Star Drift", ""),
        game("Star Patrol", ""),
        game("Star: Dawn", ""),
        game("Star: Dusk", ""),
        game("Circuit 1997", ""),
        game("Circuit 1998", ""),
        game("1942", ""),
        game("1943", ""),
        game("心海", ""),
        game("新海", ""),
        game("月光", "Moonlight"),
        game("月光", "Lunar Glow"),
        game("月光", ""),
    ];
    let index = Index::new(&games);
    for (i, g) in games.iter().enumerate() {
        assert_eq!(index.related(i), 1, "{}", g.title);
    }
    assert_eq!(index.title(8), index.title(9));
}

#[test]
fn groups_numbered_and_explicit_subtitles_without_guessing_shared_words() {
    let index = Index::new(&[
        game("晨星之剑", ""),
        game("晨星之剑Ⅲ", ""),
        game("晨星之剑：东岸", ""),
        game("晨星之剑II", ""),
        game("晨星之剑 二代", ""),
        game("晨星之剑 2 汉化版", ""),
        game("晨星之弓", ""),
        game("Suncrest", ""),
        game("Suncrest II", ""),
        game("Suncrest3", ""),
        game("Suncrest - 4", ""),
    ]);
    assert_eq!(index.related(0), 6);
    assert_eq!(index.related(6), 1);
    assert_eq!(index.related(7), 4);
}

#[test]
fn handles_unknown_symbols_and_the_bitset_boundary() {
    let index = Index::new(&[
        game("★★★", ""),
        game(&"重".repeat(65), ""),
        game("星海", "巡逻"),
        game("南𰻞北", ""),
    ]);
    assert_eq!(index.initial(0), '#');
    assert!(!index.matches(0, "★"));
    assert!(index.matches(1, &"C".repeat(64)));
    assert!(index.matches(1, &"Z".repeat(65)));
    assert!(!index.matches(1, &format!("{}X", "C".repeat(63))));
    assert!(!index.matches(2, "HX"));
    assert!(index.matches(3, "𰻞"));
    assert!(!index.matches(3, "NB"));
}
