//! Start and search are one panel: typing turns the first into the second.
use crate::state::*;
use crate::ui::*;
use smooth_core::folders::{Goal, Tile};
use smooth_core::i18n::tr;
use smooth_core::{rect, Rect};
use smooth_platform::apps::App;

const PAD: f32 = 18.0;
const COLS: usize = 6;
const TILE: f32 = 92.0;
pub const ROWS: usize = 7;
const ROW: f32 = 50.0;
/// The card next to the results: its picture, names and button, and a line for everything else that can be done.
const CARD: f32 = 198.0;
const LINE: f32 = 34.0;
/// Above the apps in a folder: its name, and a button to delete it.
const NAME: f32 = 50.0;
/// Below the card of a folder.
const GAP: f32 = 10.0;
/// What a pinned app says when it is dragged, to be told from the same app in the list.
pub const PINNED: &str = "#pin";

/// What is pinned in Start: the user's choice, or else the taskbar's pins.
pub fn pinned(st: &State) -> Vec<String> {
    match &st.cfg.bar.start_pins {
        Some(p) => p.clone(),
        None => st.pins().to_vec(),
    }
}
/// The apps listed below the pins: not their installers, manuals and the like, which only search shows.
fn listed(st: &State) -> Vec<&App> {
    if !st.cfg.search.all_apps {
        return vec![];
    }
    let windows = std::env::var("SystemRoot").unwrap_or_default();
    st.apps.iter().filter(|a| !smooth_core::clutter::clutter(&a.name, &a.target, &windows)).collect()
}
/// One place in the list of all apps.
enum Entry<'a> {
    /// By its key.
    Folder(&'a str, Vec<&'a App>),
    App(&'a App),
}
/// The list as it is shown: the folders, then everything that is in none.
fn entries(st: &State) -> Vec<Entry<'_>> {
    let apps = listed(st);
    if apps.is_empty() {
        return vec![];
    }
    let apps: Vec<(&App, Option<&str>)> = apps.into_iter().map(|a| (a, st.cfg.folders.of(&a.id, a.folder))).collect();
    let inside = |key: &str| apps.iter().filter(|a| a.1 == Some(key)).map(|a| a.0).collect();
    let folders = st.cfg.folders.order.iter().map(|k| Entry::Folder(k, inside(k)));
    folders.chain(apps.iter().filter(|a| a.1.is_none()).map(|a| Entry::App(a.0))).collect()
}
/// How tall the card of a folder is. An empty one has a line that says what to do with it.
fn inside(apps: usize) -> f32 {
    NAME + apps.div_ceil(COLS).max(1) as f32 * TILE
}
/// How tall the list of all apps is, with its title, and the folder that is open in it.
fn all_height(st: &State) -> (f32, Option<Fold>) {
    let v = entries(st);
    if v.is_empty() {
        return (0.0, None);
    }
    let open = v.iter().enumerate().find_map(|(i, e)| match e {
        Entry::Folder(k, apps) if st.folder.as_deref() == Some(*k) => {
            let card = inside(apps.len());
            Some(Fold { key: k.to_string(), y: 34.0 + (i / COLS + 1) as f32 * TILE, card, h: card + GAP, round: 16.0, row: TILE })
        }
        _ => None,
    });
    (34.0 + v.len().div_ceil(COLS) as f32 * TILE + open.as_ref().map_or(0.0, |f| f.h), open)
}
fn searching(st: &State) -> bool {
    !st.draft(Field::Search).trim().is_empty()
}

pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    let pins = pinned(st).len().div_ceil(COLS).clamp(1, 3) as f32;
    let recent = if st.cfg.search.recent { st.recent.len().min(6).div_ceil(2) as f32 } else { 0.0 };
    // Pins, recent files and the beginning of all apps, so that it is clear there is more below.
    let apps = if listed(st).is_empty() { 0.0 } else { 34.0 + 2.4 * TILE };
    let list = 30.0 + pins * TILE + if recent > 0.0 { 34.0 + recent * 48.0 } else { 0.0 } + apps;
    let rest = PAD + 48.0 + 12.0 + list + 10.0 + 40.0 + PAD;
    // Typing leaves the panel as it is, however much is found. Only one with next to nothing in it grows, once.
    let found = PAD + 48.0 + 12.0 + (ROWS as f32 * ROW).max(CARD + 6.0 * LINE) + 12.0 + 20.0 + PAD;
    let h = if searching(st) { rest.max(found) } else { rest };
    (640.0, h.min(ctx.h - 24.0))
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);
    let top = a.cut_top(48.0);
    ui.field(top, Field::Search, tr("Search apps, files and the web"), Some(g::SEARCH), 15.0);
    a.cut_top(12.0);
    if searching(st) {
        return results(ui, a);
    }
    let mut foot = a.cut_bottom(40.0);
    a.cut_bottom(10.0);
    let before = 30.0 + pinned(st).len().div_ceil(COLS).max(1) as f32 * TILE + if recent(st) > 0 { 34.0 + recent(st).div_ceil(2) as f32 * 48.0 } else { 0.0 };
    let (all, open) = all_height(st);
    ui.out.body = Some((a, before + all));
    ui.out.fold = open.map(|f| Fold { y: before + f.y, ..f });

    let me = foot.cut_left(260.0);
    let pic = rect(me.x, me.cy() - 15.0, 30.0, 30.0);
    ui.p.fill(pic, 15.0, c.accent);
    let name = if st.user.is_empty() { &st.cfg.general.name } else { &st.user };
    let initial: String = name.chars().next().unwrap_or('S').to_uppercase().collect();
    ui.center(&initial, pic, 13.5, 600, c.on_accent);
    ui.text(name, rect(pic.right() + 10.0, me.y, me.w - 40.0, me.h), 13.0, 600, c.text);
    ui.spot(me.inset(-4.0, 1.0), tr("Account settings"), 16.0, Act::Url("ms-settings:yourinfo".into()));
    for (gl, l, act) in [
        // Behind a menu, so that no single click turns the computer off.
        (g::POWER, tr("Power"), Act::Open(What::Menu(Menu::Power))),
        (g::LOCK, tr("Lock"), Act::Session(Session::Lock)),
        (g::SETTINGS, tr("Windows settings"), Act::Url("ms-settings:".into())),
    ] {
        let b = foot.cut_right(40.0);
        ui.icon_button(b.center(36.0, 36.0), gl, l, act).tip = Some(l.into());
    }
}
fn recent(st: &State) -> usize {
    if st.cfg.search.recent {
        st.recent.len().min(6)
    } else {
        0
    }
}

fn tile(ui: &mut Ui, r: Rect, id: &str) {
    let name = ui.st.app_name(id);
    let q = r.inset(4.0, 3.0);
    ui.spot(q, &name, 16.0, Act::Launch(id.into())).alt = Act::Open(What::Menu(Menu::StartApp(id.into())));
    let key = ui.st.cfg.bar.icons.get(id).map_or(id, |s| s.as_str());
    ui.picture(&IconRef::App(key.into()), rect(q.cx() - 20.0, q.y + 12.0, 40.0, 40.0));
    ui.center(&name, rect(q.x + 5.0, q.bottom() - 28.0, q.w - 10.0, 20.0), 12.0, 400, ui.c.text);
}

/// What is dragged would go here.
fn goal(ui: &Ui, r: Rect, radius: f32) {
    ui.p.fill(r, radius, ui.c.accent.alpha(0.16));
    ui.p.stroke(r, radius, 1.5, ui.c.accent);
}
fn is_goal(st: &State, g: &Goal) -> bool {
    st.moving.as_ref().is_some_and(|m| m.1.as_ref() == Some(g))
}
/// It hangs on the pointer, so only its place is left.
fn is_away(st: &State, t: &Tile) -> bool {
    st.moving.as_ref().is_some_and(|m| m.0 == *t)
}

/// An app in the list, which can be dragged. Outside the folders another one can be put on it.
fn loose(ui: &mut Ui, r: Rect, id: &str, outside: bool) {
    let pic = picture_in(r);
    if is_away(ui.st, &Tile::App(id.into())) {
        ui.p.fill(pic, 11.0, ui.c.well);
        return;
    }
    let with = Goal::With(id.into());
    if outside {
        if is_goal(ui.st, &with) {
            goal(ui, pic.inset(-6.0, -6.0), 14.0);
        }
        ui.out.goals.push((pic.inset(-4.0, -4.0), with));
    }
    tile(ui, r, id);
    if let Some(s) = ui.out.spots.last_mut() {
        s.drag = Some(id.into());
    }
}

/// Where in a tile its picture is.
fn picture_in(r: Rect) -> Rect {
    let q = r.inset(4.0, 3.0);
    rect(q.cx() - 20.0, q.y + 12.0, 40.0, 40.0)
}
/// The pinned apps, which can be put in another order, and others between them.
fn pins(ui: &mut Ui, mut a: Rect) {
    let (st, c, v) = (ui.st, ui.c, pinned(ui.st));
    let to = match st.moving {
        Some((_, Some(Goal::Pin(i)))) => Some(i.min(v.len())),
        _ => None,
    };
    // Anywhere but on one of them means behind the last.
    ui.out.goals.push((a, Goal::Pin(v.len())));
    ui.text(tr("Pinned"), a.cut_top(30.0).inset(6.0, 0.0), 13.0, 600, if to.is_some() { c.accent } else { c.dim });
    if v.is_empty() {
        ui.text(tr("Right-click an app to pin it here"), a.cut_top(TILE).inset(6.0, 0.0), 13.0, 400, c.faint);
    }
    for (n, row) in v.chunks(COLS).enumerate() {
        for (i, (id, r)) in row.iter().zip(a.cut_top(TILE).columns(COLS, 0.0)).enumerate() {
            let at = n * COLS + i;
            let mut right = r;
            let left = right.cut_left(r.w / 2.0);
            ui.out.goals.extend([(left, Goal::Pin(at)), (right, Goal::Pin(at + 1))]);
            if is_away(st, &Tile::Pin(id.clone())) {
                ui.p.fill(picture_in(r), 11.0, c.well);
            } else {
                tile(ui, r, id);
                if let Some(s) = ui.out.spots.last_mut() {
                    s.drag = Some(PINNED.into());
                }
            }
            // Between two rows it shows at the end of one and at the beginning of the other.
            let sides = [(to == Some(at), r.x), (to == Some(at + 1) && i + 1 == row.len(), r.right())];
            for (_, x) in sides.into_iter().filter(|s| s.0) {
                ui.p.fill(rect((x - 1.5).max(0.0), r.y + 11.0, 3.0, r.h - 22.0), 1.5, c.accent);
            }
        }
    }
}

/// The first of the apps in a folder, small.
fn cover(ui: &Ui, pic: Rect, apps: &[&App]) {
    ui.p.fill(pic, 11.0, ui.c.track);
    for (i, a) in apps.iter().take(4).enumerate() {
        let key = ui.st.cfg.bar.icons.get(&a.id).unwrap_or(&a.id).clone();
        ui.picture(&IconRef::App(key), rect(pic.x + 5.0 + (i % 2) as f32 * 16.0, pic.y + 5.0 + (i / 2) as f32 * 16.0, 14.0, 14.0));
    }
}
/// A folder opens below its row.
fn folder(ui: &mut Ui, r: Rect, key: &str, apps: &[&App]) {
    let (st, c, open) = (ui.st, ui.c, ui.st.folder.as_deref() == Some(key));
    let (q, name) = (r.inset(4.0, 3.0), st.cfg.folders.name(key));
    let pic = rect(q.cx() - 20.0, q.y + 12.0, 40.0, 40.0);
    ui.out.goals.push((r, Goal::Into(key.into())));
    if is_away(st, &Tile::Folder(key.into())) {
        ui.p.fill(pic, 11.0, c.well);
        return;
    }
    if open {
        ui.p.fill(q, 16.0, c.card);
    }
    match &st.moving {
        Some((Tile::Folder(from), Some(Goal::Into(to)))) if to == key => {
            // It goes to the side it does not come from.
            let at = |k: &str| st.cfg.folders.order.iter().position(|o| o == k);
            let x = if at(from) < at(key) { r.right() - 1.5 } else { r.x - 1.5 };
            ui.p.fill(rect(x, q.y + 8.0, 3.0, q.h - 16.0), 1.5, c.accent);
        }
        Some((Tile::App(_), Some(Goal::Into(to)))) if to == key => goal(ui, q, 16.0),
        _ => {}
    }
    let s = ui.spot(q, name, 16.0, Act::Folder(key.into()));
    s.role = Role::Toggle(open);
    s.alt = Act::Open(What::Menu(Menu::Folder(key.into())));
    s.drag = Some(key.into());
    cover(ui, pic, apps);
    ui.center(name, rect(q.x + 1.0, q.bottom() - 28.0, q.w - 2.0, 20.0), 12.0, 400, c.text);
}
/// How large what hangs on the pointer is.
pub const HELD: (f32, f32) = (56.0, 56.0);
/// What hangs on the pointer while it is dragged.
pub fn held(ui: &mut Ui, t: &Tile) {
    let pic = ui.p.area().inset(4.0, 4.0);
    match t {
        Tile::App(id) | Tile::Pin(id) => {
            let key = ui.st.cfg.bar.icons.get(id).unwrap_or(id).clone();
            ui.picture(&IconRef::App(key), pic);
        }
        Tile::Folder(key) => {
            let v = entries(ui.st);
            let apps = v.iter().find_map(|e| match e {
                Entry::Folder(k, apps) if k == key => Some(&apps[..]),
                _ => None,
            });
            // The glass is not behind it here.
            ui.p.fill(pic.center(40.0, 40.0), 11.0, if ui.c.dark { smooth_core::color::rgb(0x3a3a42) } else { smooth_core::color::rgb(0xf0f0f4) });
            cover(ui, pic.center(40.0, 40.0), apps.unwrap_or_default());
        }
    }
}

pub fn body(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area();
    pins(ui, a.cut_top(30.0 + pinned(st).len().div_ceil(COLS).max(1) as f32 * TILE));
    if recent(st) > 0 {
        ui.text(tr("Recent"), a.cut_top(34.0).inset(6.0, 0.0), 13.0, 600, c.dim);
        for row in st.recent[..recent(st)].chunks(2) {
            for ((name, path), mut r) in row.iter().zip(a.cut_top(48.0).columns(2, 6.0)) {
                r = r.inset(2.0, 2.0);
                ui.spot(r, name, 12.0, Act::Url(path.clone())).alt = Act::Open(What::Menu(Menu::File(path.clone())));
                r.cut_left(8.0);
                ui.picture(&IconRef::File(path.clone()), r.cut_left(28.0).center(26.0, 26.0));
                r.cut_left(10.0);
                ui.text(name, r, 12.5, 400, c.text);
            }
        }
    }
    // The list takes a moment after the start.
    let all = entries(st);
    if !all.is_empty() {
        ui.out.goals.push((a, Goal::Out));
        ui.text(tr("All apps"), a.cut_top(34.0).inset(6.0, 0.0), 13.0, 600, if is_goal(st, &Goal::Out) { c.accent } else { c.dim });
    }
    for row in all.chunks(COLS) {
        let mut open = None;
        for (e, r) in row.iter().zip(a.cut_top(TILE).columns(COLS, 0.0)) {
            match e {
                Entry::App(app) => loose(ui, r, &app.id, true),
                Entry::Folder(key, apps) => {
                    folder(ui, r, key, apps);
                    if st.folder.as_deref() == Some(*key) {
                        open = Some((*key, apps));
                    }
                }
            }
        }
        if let Some((key, apps)) = open {
            let mut card = a.cut_top(inside(apps.len()));
            a.cut_top(GAP);
            ui.card(card);
            let into = Goal::Into(key.into());
            if is_goal(st, &into) && matches!(st.moving, Some((Tile::App(_), _))) {
                goal(ui, card, 16.0);
            }
            ui.out.goals.push((card, into));
            if st.field == Some(Field::Folder) {
                ui.out.start = Some(rect(card.x, card.y - TILE, card.w, card.h + TILE));
            }
            let mut top = card.cut_top(NAME).inset(9.0, 8.0);
            ui.field(top.cut_left(260.0), Field::Folder, tr("Name of the folder"), None, 13.0);
            ui.icon_button(top.cut_right(36.0).center(34.0, 34.0), g::DELETE, tr("Delete folder"), Act::DeleteFolder(key.into())).tip = Some(tr("Delete folder").into());
            if apps.is_empty() {
                ui.center(tr("Drag apps here"), rect(card.x, card.y, card.w, TILE - 14.0), 13.0, 400, c.faint);
            }
            for row in apps.chunks(COLS) {
                for (app, r) in row.iter().zip(card.cut_top(TILE).columns(COLS, 0.0)) {
                    loose(ui, r, &app.id, false);
                }
            }
        }
    }
}

fn results(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let mut foot = a.cut_bottom(20.0);
    for (key, what) in [("Enter", tr("Open")), ("Ctrl + Enter", tr("As administrator")), ("↑ ↓", tr("Choose")), ("Esc", tr("Close"))] {
        let w = ui.p.measure(key, 11.0, 600) + 12.0;
        let k = foot.cut_left(w);
        ui.p.fill(k, 6.0, c.track);
        ui.center(key, k, 11.0, 600, c.dim);
        foot.cut_left(7.0);
        let w = ui.p.measure(what, 11.5, 400) + 18.0;
        ui.text(what, foot.cut_left(w), 11.5, 400, c.faint);
    }
    a.cut_bottom(12.0);
    let mut side = a.cut_right(a.w * 0.4);
    a.cut_right(14.0);
    if st.results.is_empty() {
        ui.empty(a, g::SEARCH, tr("Nothing found"), st.draft(Field::Search));
        return;
    }
    for (i, h) in st.results.iter().take(ROWS).enumerate() {
        let r = a.cut_top(ROW);
        let q = r.inset(0.0, 1.5);
        if i == st.selected {
            ui.out.ring = Some((q, ui.p.corner(q, 13.0)));
        }
        let s = ui.spot(q, &format!("{}. {}", h.title, h.kind), 13.0, Act::Result(i));
        s.role = Role::Radio(i == st.selected);
        s.alt = match (&h.act, &h.icon) {
            (Act::Launch(id), _) => Act::Open(What::Menu(Menu::StartApp(id.clone()))),
            (_, IconRef::File(p)) => Act::Open(What::Menu(Menu::File(p.clone()))),
            _ => Act::None,
        };
        let mut r = q.inset(10.0, 0.0);
        ui.picture(&h.icon, r.cut_left(30.0).center(28.0, 28.0));
        r.cut_left(12.0);
        let w = ui.p.measure(h.kind, 11.5, 400) + 4.0;
        ui.right(h.kind, r.cut_right(w), 11.5, 400, c.faint);
        r.cut_right(8.0);
        if h.sub.is_empty() {
            ui.text(&h.title, r, 13.5, 600, c.text);
        } else {
            ui.text(&h.title, rect(r.x, r.y + 5.0, r.w, 20.0), 13.5, 600, c.text);
            ui.text(&h.sub, rect(r.x, r.y + 24.0, r.w, 17.0), 11.5, 400, c.dim);
        }
    }
    let Some(h) = st.results.get(st.selected) else { return };
    ui.card(side);
    side = side.inset(14.0, 16.0);
    let file = matches!(h.icon, IconRef::File(_));
    let pic = side.cut_top(if file { 76.0 } else { 62.0 });
    match &h.icon {
        IconRef::File(p) => ui.picture(&IconRef::File(format!("preview:{p}")), pic.center(110.0, 72.0)),
        i => ui.picture(i, pic.center(58.0, 58.0)),
    }
    side.cut_top(10.0);
    ui.center(&h.title, side.cut_top(24.0), 16.0, 600, c.text);
    ui.center(if h.sub.is_empty() { h.kind } else { &h.sub }, side.cut_top(20.0), 12.0, 400, c.dim);
    side.cut_top(12.0);
    ui.button(side.cut_top(36.0), None, tr("Open"), Kind::Primary, Act::Result(st.selected));
    for (gl, l, act) in &h.more {
        if side.h < LINE {
            break;
        }
        side.cut_top(2.0);
        let mut r = side.cut_top(32.0);
        let bad = *gl == g::DELETE;
        ui.spot(r, l, 10.0, act.clone());
        r.cut_left(10.0);
        ui.p.icon(*gl, r.cut_left(18.0), 14.0, if bad { c.bad } else { c.dim });
        r.cut_left(10.0);
        ui.text(l, r, 13.0, 400, if bad { c.bad } else { c.text });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn typing_does_not_change_the_shape() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        let ctx = Ctx { apps: 0, monitor: 1, w: 1920.0, h: 1080.0 };
        st.cfg.bar.start_pins = Some((0..12).map(|i| i.to_string()).collect());
        st.apps = (0..40).map(|i| App { id: i.to_string(), name: format!("Note {i}"), ..Default::default() }).collect();
        let rest = size(&st, ctx);
        for q in ["n", "note", "note 7", "nothing like it"] {
            st.drafts.insert(Field::Search, smooth_core::edit::TextBox::new(q));
            st.results = crate::search::results(&st, q);
            assert_eq!(size(&st, ctx), rest, "{q}");
        }
        // Without the list of all apps there is less room, but it is still the same for every search.
        st.cfg.search.all_apps = false;
        let some = size(&st, ctx);
        st.results.clear();
        assert_eq!(size(&st, ctx), some);
    }
}
