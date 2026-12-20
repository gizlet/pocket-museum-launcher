use super::*;
use Button::*;

fn shelf(count: usize) -> Museum {
    let demo = crate::catalog::tour(Path::new("."), true);
    let games = (0..count)
        .map(|i| {
            let mut game = demo[i % 8].clone();
            game.id = format!("org.garden.episode{i}");
            game.title = format!("{} {i:03}", game.title);
            game.serial = i + 1;
            game.last_played_at = if i % 4 == 0 { 10_000 + i as u64 } else { 0 };
            game.availability = if i % 5 == 0 {
                Availability::MissingRom
            } else {
                Availability::Ready
            };
            game
        })
        .collect();
    Museum::new(games, Prefs::default(), Source::Library, true, None)
}
fn send(m: &mut Museum, keys: &[Button]) -> Intent {
    let mut intent = Intent::Stay;
    for &key in keys {
        intent = m
            .input(
                Press {
                    action: Some(key),
                    ..Default::default()
                },
                1. / 60.,
                4,
            )
            .intent;
    }
    intent
}
#[test]
fn big_library_pages_in_place_and_finds_pinyin_without_launching() {
    let mut m = shelf(500);
    assert!(
        m.items[..400]
            .iter()
            .all(|&i| m.games[i].availability == Availability::Ready)
    );
    m.prefs.view = View::Wall;
    for _ in 0..24 {
        m.input(
            Press {
                page: 1,
                ..Default::default()
            },
            1. / 60.,
            4,
        );
    }
    assert_eq!((m.cursor, m.prefs.hall), (192, 0));
    let id = m.selected().unwrap().id.clone();
    assert_eq!(send(&mut m, &[Start, A]), Intent::Stay);
    assert_eq!(m.search.as_ref().unwrap().hits.len(), 500);
    send(&mut m, &[B, B]);
    assert_eq!(m.selected().unwrap().id, id);
    // A->X in 6 columns. X,W,W,Y match the initials of the first exhibit.
    send(&mut m, &[Start, A, Left, Down, Down, Down, A, Left, A, A]);
    send(&mut m, &[Down, Right, Right, A]);
    let search = m.search.as_ref().unwrap();
    assert_eq!(search.text, "XWWY");
    assert_eq!(search.hits.len(), 63);
    let second = search.hits[1];
    send(&mut m, &[R1, Start]);
    assert_eq!(m.items[m.cursor], second);
    assert_eq!(m.items.len(), 63);
    assert!(m.launch.is_none() && m.search.is_none() && m.menu.is_none());
    send(&mut m, &[B]);
    assert_eq!(m.items.len(), 500);
    assert_eq!(m.items[m.cursor], second);
}
#[test]
fn search_empty_results_delete_clear_and_jump() {
    let mut m = shelf(19);
    send(&mut m, &[Start, A, Left, Left, A, A, A, Start]);
    assert!(m.search.as_ref().unwrap().hits.is_empty());
    send(&mut m, &[X]);
    assert_eq!(m.search.as_ref().unwrap().text.len(), 2);
    send(&mut m, &[Y]);
    assert_eq!(m.search.as_ref().unwrap().hits.len(), 19);
    send(&mut m, &[B, Down, Down, Down, A]);
    assert!(m.search.as_ref().unwrap().jump);
    send(&mut m, &[Right, Right, A]);
    assert_eq!(m.prefs.order, Order::Title);
    assert_eq!(m.index.initial(m.items[m.cursor]), 'C');
    assert_eq!(m.items.len(), 19);
}
#[test]
fn ready_filter_excludes_missing_even_when_collection_is_empty() {
    let mut m = shelf(500);
    send(&mut m, &[Start, Down, Right, B]);
    assert_eq!(m.prefs.filter, Filter::Ready);
    assert_eq!(m.items.len(), 400);
    let id = m.selected().unwrap().id.clone();
    m.report_availability(Availability::Offline);
    assert_eq!(m.prefs.filter, Filter::All);
    assert_eq!(m.selected().unwrap().id, id);
    assert_eq!(send(&mut m, &[A]), Intent::Check);
    m.report_availability(Availability::Ready);
    assert_eq!(m.selected().unwrap().id, id);
    let mut one = shelf(1);
    send(&mut one, &[Start, Down, A, B]);
    assert!(one.selected().is_none());
    assert_eq!(send(&mut one, &[A]), Intent::Stay);
    assert!(one.selected().is_some() && one.launch.is_none());
}
#[test]
fn history_and_series_sorts_keep_distinct_games_and_focus() {
    let mut m = shelf(500);
    m.prefs.journal.pending = Some(m.games[7].id.clone());
    m.prefs.journal.finish(Some((&m.games[7].id, 7200)), 600);
    for (order, first) in [(Order::Time, 7), (Order::Recent, 496)] {
        m.prefs.order = order;
        m.rebuild();
        assert_eq!(m.items[0], first);
    }
    m.prefs.filter = Filter::Played;
    m.rebuild();
    assert_eq!(m.items.len(), 126);
    m.prefs.filter = Filter::All;
    m.prefs.order = Order::Series;
    m.rebuild();
    assert!(
        m.items
            .windows(2)
            .all(|pair| m.index.series(pair[0]) <= m.index.series(pair[1]))
    );
    assert_eq!(m.items.iter().collect::<BTreeSet<_>>().len(), 500);
    let bytes = serde_json::to_vec(&m.prefs).unwrap();
    let prefs: Prefs = serde_json::from_slice(&bytes).unwrap();
    let id = m.games[7].id.clone();
    let m = Museum::new(m.games, prefs, Source::Library, true, Some(&id));
    assert_eq!(m.selected().unwrap().id, id);
    assert_eq!(m.prefs.journal.note(&id).unwrap().seconds, 7200);
}
#[test]
fn system_tab_and_missing_rom_actions_require_explicit_capability() {
    let mut m = shelf(1);
    assert_eq!(send(&mut m, &[A]), Intent::Check);
    send(&mut m, &[Start, L1]);
    assert_eq!(m.tab, Tab::Options);
    send(&mut m, &[B]);
    m.can_open = true;
    assert_eq!(send(&mut m, &[A]), Intent::Open(Page::Details));
    assert!(m.launch.is_none());
    send(&mut m, &[Start, L1]);
    assert_eq!(m.tab, Tab::System);
    for page in [Page::Details, Page::Store, Page::Storage, Page::Settings] {
        assert_eq!(send(&mut m, &[A]), Intent::Open(page));
        send(&mut m, &[Down]);
    }
    m.can_open = false;
    assert_eq!(send(&mut m, &[A]), Intent::Stay);
}
#[test]
fn inspection_case_log_and_favorites_are_reversible() {
    let mut m = shelf(6);
    send(&mut m, &[X, R2]);
    m.tick(0.4);
    assert!(m.inspect && m.case_goal && m.case_open == 1. && m.prefs.boxed);
    send(&mut m, &[L2, Select]);
    assert!(m.detail && m.prefs.fav.contains(&m.selected().unwrap().id));
    let id = m.selected().unwrap().id.clone();
    assert!(m.prefs.journal.note(&id).unwrap().starred > 0);
    send(&mut m, &[B]);
    assert!(!m.detail && m.case_goal);
    send(&mut m, &[B]);
    m.tick(0.4);
    assert_eq!(m.case_open, 0.);
    send(&mut m, &[B]);
    assert!(!m.inspect);
    send(&mut m, &[L1, X, L2, Select]);
    assert!(m.selected().is_none() && !m.detail && !m.inspect);
}
#[test]
fn case_launch_timing_and_cues_are_independent_of_frame_rate() {
    for hz in [20, 30, 60, 120] {
        for (opened, still, seconds, expected) in [
            (false, false, 1.20, vec!["Unbox", "Lift", "Snap", "Bloom"]),
            (true, false, 0.8976, vec!["Lift", "Snap", "Bloom"]),
            (false, true, 0.18, vec!["Tick", "QuickLatch"]),
        ] {
            let mut m = shelf(2);
            m.prefs.still = still;
            m.prefs.boxed = true;
            if opened {
                send(&mut m, &[X, R2]);
                m.tick(0.4);
            }
            let dt = 1. / hz as f32;
            let o = m.input(
                Press {
                    action: Some(A),
                    ..Default::default()
                },
                dt,
                4,
            );
            let mut cues = vec![format!("{:?}", o.sound.unwrap())];
            let mut launches = 0;
            for i in 1..=2 * hz {
                let frame = m.tick(dt);
                if let Some(cue) = frame.sound {
                    cues.push(format!("{cue:?}"));
                }
                if matches!(frame.intent, Intent::Launch(Launch::Play)) {
                    assert!((i as f32 * dt - seconds).abs() < dt + 0.0001);
                    launches += 1;
                }
            }
            assert_eq!(launches, 1);
            assert_eq!(cues, expected);
        }
    }
}
