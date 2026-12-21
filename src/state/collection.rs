//! Controller-only collection tools. Work proportional to library size happens
//! on a filter or query change, never on a normal frame or directional repeat.
use super::*;
use std::cmp::Reverse;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Order {
    #[default]
    Shelf,
    Recent,
    Time,
    Title,
    Series,
}
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Filter {
    #[default]
    All,
    Ready,
    Played,
    Incomplete,
}
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Library,
    Options,
    System,
}
#[derive(Default)]
pub struct Search {
    pub jump: bool,
    pub key: usize,
    pub text: String,
    pub hits: Vec<usize>,
    pub row: usize,
}
pub const KEYS: &[u8; 36] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";

impl Museum {
    pub fn last_play(&self, g: &Game) -> u64 {
        g.last_played_at
            .max(self.prefs.journal.note(&g.id).map_or(0, |note| note.last))
    }
    pub fn narrowed(&self) -> bool {
        !self.query.is_empty() || self.prefs.filter != Filter::All
    }
    fn eligible(&self, i: usize) -> bool {
        let g = &self.games[i];
        let include = match self.prefs.filter {
            Filter::All => true,
            Filter::Ready => g.availability == Availability::Ready,
            Filter::Played => self.last_play(g) > 0,
            Filter::Incomplete => g.availability != Availability::Ready,
        };
        include && (self.query.is_empty() || self.index.matches(i, &self.query))
    }
    fn sort_items(&self, items: &mut [usize], order: Order) {
        match order {
            // Stable partition keeps the host's original order within each group.
            Order::Shelf => {
                items.sort_by_key(|&i| self.games[i].availability != Availability::Ready)
            }
            Order::Recent => items.sort_by_key(|&i| Reverse(self.last_play(&self.games[i]))),
            Order::Time => items.sort_by_key(|&i| {
                Reverse(
                    self.prefs
                        .journal
                        .note(&self.games[i].id)
                        .map_or(0, |n| n.seconds),
                )
            }),
            Order::Title => items.sort_by(|a, b| self.index.title(*a).cmp(self.index.title(*b))),
            Order::Series => items.sort_by_key(|&i| (self.index.series(i), self.index.title(i))),
        }
    }
    pub(super) fn rebuild(&mut self) {
        let mut items = std::mem::take(&mut self.items);
        items.clear();
        self.available = [false; HALLS.len()];
        self.available[0] = true;
        self.available[FAVORITES] = true;
        for (i, g) in self.games.iter().enumerate() {
            if self.eligible(i) {
                self.available[hall_index(g.platform)] = true;
                if self.matches(self.prefs.hall, g) {
                    items.push(i)
                }
            }
        }
        self.sort_items(&mut items, self.prefs.order);
        self.cursor = self.cursor.min(items.len().saturating_sub(1));
        self.items = items;
    }
    pub(super) fn refocus(&mut self, old: Option<usize>) {
        self.rebuild();
        if self.items.is_empty() && self.prefs.hall != 0 {
            self.prefs.hall = 0;
            self.rebuild();
        }
        self.cursor = old
            .and_then(|idx| self.items.iter().position(|&i| i == idx))
            .unwrap_or(0);
        self.detail = false;
        self.inspect = false;
        self.slide = 0.;
        self.reset_orbit();
        self.remember();
    }
    pub fn can_page(&self) -> bool {
        self.items.len() > 1
            && self.menu.is_none()
            && self.search.is_none()
            && !self.inspect
            && !self.detail
            && !self.screening
            && !self.rom_prompt
            && self.launch.is_none()
    }
    pub(super) fn flip_page(&mut self, dir: i8, columns: usize) -> Outcome {
        let len = self.items.len();
        let step = match self.prefs.view {
            View::Wall => columns * self.wall_rows,
            View::List => columns,
            View::Stage => 8,
        }
        .min(len - 1);
        if dir > 0 {
            self.cursor = if self.cursor == len - 1 {
                0
            } else {
                (self.cursor + step).min(len - 1)
            }
        } else {
            self.cursor = if self.cursor == 0 {
                len - 1
            } else {
                self.cursor.saturating_sub(step)
            };
        }
        self.slide = 0.;
        self.reset_orbit();
        self.remember();
        self.fast = 0.18;
        Outcome {
            sound: Some(Cue::Page),
            pulse: 9,
            ..Outcome::default()
        }
    }
    pub fn menu_len(&self) -> usize {
        match self.tab {
            Tab::Library => 7 - usize::from(self.source == Source::Tour),
            Tab::Options => 7,
            Tab::System => 4,
        }
    }
    pub(super) fn menu_input(&mut self, row: usize, button: Button, dir: isize) -> Outcome {
        use Button::*;
        match button {
            B | Start => {
                self.menu = None;
                return Outcome::cue(Cue::Back);
            }
            L1 | R1 => {
                let count = if self.can_open { 3 } else { 2 };
                self.tab =
                    [Tab::Library, Tab::Options, Tab::System][cycle(self.tab as usize, dir, count)];
                self.menu = Some(0);
                return Outcome::cue(Cue::Page);
            }
            Up | Down => self.menu = Some(cycle(row, dir, self.menu_len())),
            Left | Right | A if self.tab == Tab::Options => return self.option(row, dir),
            A if self.tab == Tab::System && self.can_open => {
                let page = [Page::Details, Page::Store, Page::Storage, Page::Settings][row];
                if page == Page::Details && self.selected().is_none() {
                    return Outcome::cue(Cue::Back);
                }
                return self.system_page(page);
            }
            Left | Right | A if self.tab == Tab::Library => {
                let selected = self.items.get(self.cursor).copied();
                match row {
                    0 | 3 if button == A && !self.games.is_empty() => {
                        self.search = Some(Search {
                            jump: row == 3,
                            text: if row == 3 {
                                String::new()
                            } else {
                                self.query.clone()
                            },
                            ..Search::default()
                        });
                        self.find();
                        return Outcome::cue(Cue::Page);
                    }
                    1 => {
                        self.prefs.filter = [
                            Filter::All,
                            Filter::Ready,
                            Filter::Played,
                            Filter::Incomplete,
                        ][cycle(self.prefs.filter as usize, dir, 4)];
                        if self.prefs.filter == Filter::Played {
                            self.prefs.order = Order::Recent;
                        }
                        self.refocus(selected);
                    }
                    2 => {
                        self.prefs.order = [
                            Order::Shelf,
                            Order::Recent,
                            Order::Time,
                            Order::Title,
                            Order::Series,
                        ][cycle(self.prefs.order as usize, dir, 5)];
                        // A new sort should immediately show its first game.
                        self.refocus(None);
                    }
                    4 if button == A && selected.is_some() => {
                        self.menu = None;
                        self.detail = true;
                        self.idle = 0.;
                        return Outcome::cue(Cue::Page);
                    }
                    5 if button == A => return self.option(7, 1),
                    6 if button == A => return Outcome::command(Intent::Refresh),
                    _ => return Outcome::default(),
                }
            }
            _ => return Outcome::default(),
        }
        Outcome::cue(Cue::Tick)
    }
    pub(super) fn system_page(&mut self, page: Page) -> Outcome {
        if !self.can_open || self.source == Source::Tour || self.source == Source::Preview {
            return Outcome::cue(Cue::Back);
        }
        self.remember();
        Outcome::command(Intent::Open(page))
    }
    pub fn find(&mut self) {
        let Some(mut search) = self.search.take() else {
            return;
        };
        let key = KEYS[search.key] as char;
        search.hits.clear();
        search.row = 0;
        for i in 0..self.games.len() {
            let matched = if search.jump {
                self.index.initial(i).eq_ignore_ascii_case(&key)
            } else {
                search.text.is_empty() || self.index.matches(i, &search.text)
            };
            if matched {
                search.hits.push(i)
            }
        }
        self.sort_items(
            &mut search.hits,
            if search.jump {
                Order::Title
            } else {
                self.prefs.order
            },
        );
        self.search = Some(search);
    }
    pub(super) fn search_input(&mut self, button: Button) -> Outcome {
        use Button::*;
        let search = self.search.as_mut().unwrap();
        match button {
            B => {
                self.search = None;
                return Outcome::cue(Cue::Back);
            }
            Start | A if button == Start || search.jump => {
                let Some(&selected) = search.hits.get(search.row) else {
                    return Outcome::cue(Cue::Back);
                };
                self.query = std::mem::take(&mut search.text);
                if search.jump {
                    self.prefs.order = Order::Title;
                }
                self.prefs.filter = Filter::All;
                self.prefs.hall = 0;
                self.search = None;
                self.menu = None;
                self.refocus(Some(selected));
                return Outcome::cue(Cue::Page);
            }
            A if search.text.len() < 18 => search.text.push(KEYS[search.key] as char),
            X if !search.jump => {
                search.text.pop();
            }
            Y if !search.jump => search.text.clear(),
            L1 | R1 if !search.hits.is_empty() => {
                search.row = cycle(
                    search.row,
                    if button == L1 { -1 } else { 1 },
                    search.hits.len(),
                );
                return Outcome::cue(Cue::Tick);
            }
            Up | Down | Left | Right => {
                let (row, col) = (search.key / 6, search.key % 6);
                search.key = match button {
                    Up => cycle(row, -1, 6) * 6 + col,
                    Down => cycle(row, 1, 6) * 6 + col,
                    Left => row * 6 + cycle(col, -1, 6),
                    _ => row * 6 + cycle(col, 1, 6),
                };
                if !search.jump {
                    return Outcome::cue(Cue::Tick);
                }
            }
            _ => return Outcome::default(),
        }
        self.find();
        Outcome::cue(Cue::Tick)
    }
}
