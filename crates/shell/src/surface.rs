//! A piece of glass together with what is in it. Painting happens only here; everything that
//! moves is handed to the compositor.
use crate::state::{Field, State, What};
use crate::ui::{draw_sprite, Ctx, Drawn, Fold, Out, Spot, Sprite, Ui};
use crate::views;
use smooth_compose::glass::{fade, go, scale, single, span, zoom};
use smooth_compose::parts::{glide, soft_edges, Caret, Frame, Lens, Marquee, Wave};
use smooth_compose::play;
use smooth_compose::{Gfx, Glass, GlassStyle, Layer, Shape};
use smooth_core::color::Color;
use smooth_core::config::Edge;
use smooth_core::folders::Goal;
use smooth_core::{rect, Rect};
use smooth_motion::{Animated, Motion, Spring};
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::UI::Composition::*;
use windows_numerics::{Vector2, Vector3};

/// What painting needs to know.
pub struct Cx<'a> {
    pub gfx: &'a Rc<Gfx>,
    pub st: &'a State,
    pub motion: Motion,
    pub ctx: Ctx,
    pub scale: f32,
    pub lens: &'a Lens,
}

const TILE: f32 = 480.0;
/// Where the strips begin and how high they are. Each ends on a whole pixel, or two strips would share one,
/// and what is translucent would show a line there. One also ends at each of the `cuts`, so that what is below can move.
fn strips(total: f32, cuts: &[f32], k: f32) -> Vec<(f32, f32)> {
    let tile = tile(k);
    let mut ends: Vec<f32> = cuts.iter().map(|c| (c * k).round() / k).filter(|c| *c > 1.0 && *c < total - 1.0).collect();
    ends.sort_by(f32::total_cmp);
    ends.push(total.max(1.0));
    let mut v = vec![];
    let mut from = 0.0;
    for end in ends {
        let n = ((end - from) / tile - 0.001).ceil().max(0.0) as i32;
        // A hair less than whole pixels, as layers round up.
        v.extend((0..n).map(|i| from + i as f32 * tile).map(|y| (y, (tile.min(end - y) - 0.01 / k).max(0.5 / k))));
        from = end;
    }
    v
}
fn tile(k: f32) -> f32 {
    (TILE * k).round() / k
}
/// How much an icon grows right under the pointer.
const GROWTH: f32 = 1.4;

pub fn px(r: Rect, k: f32) -> Rect {
    let (x, y) = ((r.x * k).round(), (r.y * k).round());
    rect(x, y, (r.right() * k).round() - x, (r.bottom() * k).round() - y)
}

/// One of the clickable places of a page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Chrome(usize),
    Body(usize),
}

/// One of the strips. That of a card which opens or closes shows only as much as there is room for.
struct Strip {
    layer: Layer,
    _room: Option<CompositionRoundedRectangleGeometry>,
}

/// A card that is open between the rows, or was a moment ago. What is below it makes room and comes back, all on the same spring:
/// then the distances of several of them simply add up, however often they are opened and closed on the way.
struct Flap {
    key: String,
    /// Its top, and the room it takes in the end: none when it closes.
    y: f32,
    h: f32,
    /// The part of the room that is the card.
    part: f32,
    round: f32,
    /// The room it has at the moment, in pixels.
    open: Animated,
    fresh: bool,
    /// What was in it, while it closes, and how far below its top.
    ghost: Vec<(Layer, f32)>,
}
impl Flap {
    fn new(f: &Fold, open: f32) -> Flap {
        Flap { key: f.key.clone(), y: f.y, h: f.h, part: f.card / f.h, round: f.round, open: Animated::new(open), fresh: true, ghost: vec![] }
    }
    fn has(&self, y: f32) -> bool {
        self.h > 0.0 && y > self.y - 1.0 && y < self.y + self.h - 1.0
    }
}
/// Two cards of the same row begin at the same height.
fn level(a: f32, b: f32) -> bool {
    (a - b).abs() < 1.0
}

/// The scrolled part. It is painted in strips, and only the ones near the view exist.
struct Body {
    clip: ContainerVisual,
    scroller: ContainerVisual,
    strips: BTreeMap<usize, Strip>,
    bounds: Vec<(f32, f32)>,
    flaps: Vec<Flap>,
    /// What the flaps move on.
    on: Option<Spring>,
    hover: Frame,
    /// Where the highlight is.
    lit: Option<(Rect, f32)>,
    ring: Option<Frame>,
    focus: Option<Frame>,
    caret: Option<Caret>,
    thumb: SpriteVisual,
    /// Gives it round ends.
    ends: CompositionRoundedRectangleGeometry,
    area: Rect,
    total: f32,
    scroll: f32,
    /// Where the scroller is on screen, in pixels: what the compositor runs, mirrored, so that each new step of the
    /// wheel or the touchpad goes on at the speed the list already has instead of starting from rest.
    offset: Animated,
    /// The same for the mark on the right edge.
    marked: Animated,
    out: Out,
}

impl Body {
    fn new(cx: &Cx, host: &ContainerVisual, area: Rect, total: f32, fold: Option<&Fold>) -> Result<Body> {
        let c = &cx.gfx.compositor;
        let k = cx.scale;
        let a = px(area, k);
        let clip = c.CreateContainerVisual()?;
        clip.SetOffset(Vector3 { X: a.x, Y: a.y, Z: 0.0 })?;
        clip.SetSize(Vector2 { X: a.w, Y: a.h })?;
        clip.SetClip(&c.CreateInsetClip()?)?;
        let scroller = c.CreateContainerVisual()?;
        clip.Children()?.InsertAtTop(&scroller)?;
        let hover = Frame::new(cx.gfx, (a.w, total * k), 0.0, cx.st.pal.glow)?;
        scroller.Children()?.InsertAtTop(&hover.visual)?;
        let thumb = c.CreateSpriteVisual()?;
        thumb.SetBrush(&c.CreateColorBrushWithColor(smooth_compose::glass::ui_color(cx.st.pal.faint))?)?;
        thumb.SetOpacity(0.0)?;
        let ends = c.CreateRoundedRectangleGeometry()?;
        thumb.SetClip(&c.CreateGeometricClipWithGeometry(&ends)?)?;
        clip.Children()?.InsertAtTop(&thumb)?;
        host.Children()?.InsertAtTop(&clip)?;
        let mut b = Body {
            clip,
            scroller,
            strips: BTreeMap::new(),
            bounds: vec![],
            flaps: fold.map(|f| Flap::new(f, f.h * k)).into_iter().collect(),
            on: None,
            hover,
            lit: None,
            ring: None,
            focus: None,
            caret: None,
            thumb,
            ends,
            area,
            total,
            scroll: 0.0,
            offset: Animated::new(0.0),
            marked: Animated::new(0.0),
            out: Out::default(),
        };
        b.cut(k);
        Ok(b)
    }
    fn cut(&mut self, k: f32) {
        let cuts: Vec<f32> = self.flaps.iter().flat_map(|f| [f.y, f.y + f.h]).collect();
        self.bounds = strips(self.total, &cuts, k);
    }
    /// Is this the card that is open?
    fn folds(&mut self, cx: &Cx, fold: Option<&Fold>) -> bool {
        match (self.flaps.iter_mut().find(|f| f.h > 0.0), fold) {
            (None, None) => true,
            (Some(f), Some(n)) if f.y == n.y && f.h == n.h && (f.key == n.key || !cx.st.cfg.folders.has(&f.key)) => {
                // It may have got another name.
                f.key.clone_from(&n.key);
                true
            }
            _ => false,
        }
    }
    /// How far what belongs at `y` is from there, in pixels, and how fast it moves. `card`: the top of the card it is in.
    fn astray(&self, y: f32, card: Option<f32>, k: f32, now: Instant) -> (f32, f32) {
        let above = self.flaps.iter().filter(|f| match card {
            Some(c) => f.y < c - 1.0,
            None => f.y + f.h < y + 1.0,
        });
        above.map(|f| (f.open.at(now), f.h * k)).fold((0.0, 0.0), |s, ((x, v), h)| (s.0 + x - h, s.1 + v))
    }
    /// Put a strip where it belongs, from where it is now. `card` as above, with its corners.
    fn lay(&self, cx: &Cx, l: &Layer, y: f32, card: Option<(f32, f32)>, now: Instant) -> Result<Option<CompositionRoundedRectangleGeometry>> {
        let (k, c) = (cx.scale, &cx.gfx.compositor);
        let top = (y * k).round();
        let (d, speed) = self.astray(y, card.map(|c| c.0), k, now);
        let on = self.on.filter(|_| d.abs() > 0.01 || speed.abs() > 0.01);
        l.visual.SetOffset(Vector3 { X: 0.0, Y: top, Z: 0.0 })?;
        let mut slip = None;
        if let Some(s) = on {
            launch(&l.visual, h!("Offset.Y"), (top + d, speed), top, s)?;
            let p = c.CreatePropertySet()?;
            p.InsertScalar(h!("d"), d)?;
            launch(&p, h!("d"), (d, speed), 0.0, s)?;
            slip = Some(p);
        }
        if self.limit() > 0.0 {
            soft_edges(cx.gfx, l, &self.scroller.cast()?, top, slip.as_ref(), self.area.h * k, self.total * k, 26.0 * k)?;
        } else {
            l.visual.SetBrush(l.brush())?;
        }
        let Some((card, round)) = card else { return Ok(None) };
        let row = || self.flaps.iter().filter(|f| level(f.y, card));
        let Some(s) = self.on.filter(|_| row().any(|f| !f.open.settled(now))) else { return Ok(None) };
        let (x, v, to) = row().map(|f| (f.open.at(now), f)).fold((0.0, 0.0, 0.0), |s, ((x, v), f)| (s.0 + x * f.part, s.1 + v * f.part, s.2 + f.h * k * f.part));
        let g = c.CreateRoundedRectangleGeometry()?;
        g.SetOffset(Vector2 { X: 0.0, Y: (card * k).round() - top })?;
        g.SetSize(Vector2 { X: self.area.w * k, Y: x.max(0.0) })?;
        g.SetCornerRadius(Vector2 { X: round * k, Y: round * k })?;
        launch(&g, h!("Size.Y"), (x, v), to, s)?;
        l.visual.SetClip(&c.CreateGeometricClipWithGeometry(&g)?)?;
        Ok(Some(g))
    }
    /// Go on from the list as it was. A card may open or close in it; returns what fades out, and when it is gone.
    fn take_over(&mut self, cx: &Cx, old: &mut Body, fold: Option<&Fold>) -> Result<Vec<(ContainerVisual, Visual, Instant)>> {
        let (k, now) = (cx.scale, Instant::now());
        self.on = cx.motion.panel().map(|s| Spring::new(s.omega, 1.0));
        let was = old.flaps.iter().find(|f| f.h > 0.0).map(|f| (f.y, f.h));
        let mut flaps = vec![];
        for mut f in std::mem::take(&mut old.flaps) {
            f.fresh = false;
            let renamed = |n: &Fold| f.h > 0.0 && level(n.y, f.y) && !cx.st.cfg.folders.has(&f.key);
            if let Some(n) = fold.filter(|n| n.key == f.key || renamed(n)) {
                flaps.push(Flap { open: f.open, fresh: false, ..Flap::new(n, 0.0) });
                continue;
            }
            if self.on.is_none() || f.h == 0.0 && f.open.settled(now) {
                continue;
            }
            if f.h > 0.0 {
                let inside: Vec<usize> = old.strips.keys().copied().filter(|i| f.has(old.bounds[*i].0)).collect();
                f.ghost = inside.into_iter().filter_map(|i| Some((old.strips.remove(&i)?.layer, old.bounds[i].0 - f.y))).collect();
            }
            // Its place in a list where only the new one is open.
            let base = f.y - was.filter(|w| w.0 < f.y - 1.0).map_or(0.0, |w| w.1);
            f.y = base + fold.filter(|n| n.y < base - 1.0).map_or(0.0, |n| n.h);
            f.h = 0.0;
            flaps.push(f);
        }
        let opens = fold.filter(|n| !flaps.iter().any(|f| f.key == n.key));
        flaps.extend(opens.map(|n| Flap::new(n, 0.0)));
        for f in &mut flaps {
            f.open.go(now, f.h * k, self.on);
        }
        self.flaps = flaps;
        self.cut(k);

        let fading = cx.motion.popover();
        let (from, kids) = (old.scroller.Children()?, self.scroller.Children()?);
        let mut gone = vec![];
        for f in &self.flaps {
            for (l, dy) in &f.ghost {
                from.Remove(&l.visual)?;
                kids.InsertAtBottom(&l.visual)?;
                self.lay(cx, l, f.y + dy, Some((f.y, f.round)), now)?;
                fade(&l.visual, None, 0.0, fading, Duration::ZERO)?;
                gone.push((self.scroller.clone(), l.visual.cast()?, now + fading));
            }
        }
        // The highlight stays on what has not moved.
        let still = self.flaps.iter().map(|f| f.y * k).fold(f32::MAX, f32::min);
        if let Some((r, q)) = old.lit.filter(|(r, _)| !self.flaps.is_empty() && r.bottom() <= still + 1.0) {
            self.hover.go(r, q, None, Duration::ZERO)?;
            self.lit = old.lit;
        }

        (self.scroll, self.offset, self.marked) = (old.scroll, old.offset, old.marked);
        if let Some(n) = opens {
            self.scroll = self.reach(rect(0.0, n.y - n.row, self.area.w, n.row + n.card));
        }
        self.scroll = self.scroll.clamp(0.0, self.limit());
        let on = self.on.filter(|_| !self.flaps.is_empty());
        self.slide(-(self.scroll * k).round(), on)?;
        // It must be in its place before it is seen for the first time.
        self.mark(k, on)?;
        Ok(gone)
    }
    fn paint(&mut self, cx: &Cx, w: &What, again: bool) -> Result<()> {
        let k = cx.scale;
        let tile = tile(k);
        let now = Instant::now();
        // On a long, quick scroll the list is still on its way: what it passes on the way must be there too.
        let seen = -self.offset.value(now) / k;
        // The same goes for what a card pushes out of the view or lets back in.
        let astray = self.flaps.iter().map(|f| f.open.value(now) / k - f.h).sum::<f32>();
        let (top, bottom) = (self.scroll.min(seen) - astray.max(0.0), self.scroll.max(seen) - astray.min(0.0));
        let near = |b: &(f32, f32)| b.0 + b.1 > top - tile * 0.5 && b.0 < bottom + self.area.h + tile * 0.5;
        let last = self.bounds.len() - 1;
        let from = self.bounds.iter().position(near).unwrap_or(last);
        let to = self.bounds.iter().rposition(near).unwrap_or(last);
        let kids = self.scroller.Children()?;
        let spare = !again as usize;
        self.strips.retain(|i, s| {
            let keep = i + spare >= from && *i <= to + spare;
            if !keep {
                let _ = kids.Remove(&s.layer.visual);
            }
            keep
        });
        for i in from..=to {
            if self.strips.contains_key(&i) && !again {
                continue;
            }
            let (y, h) = self.bounds[i];
            let fresh = !self.strips.contains_key(&i);
            if fresh {
                self.strips.insert(i, Strip { layer: cx.gfx.layer()?, _room: None });
            }
            let l = &self.strips[&i].layer;
            let out = &mut self.out;
            l.paint(self.area.w, h, k, |p| {
                p.inner(rect(0.0, -y, self.area.w, self.total), |p| {
                    let mut ui = Ui::new(p, cx.st, cx.ctx);
                    views::body(&mut ui, w);
                    *out = ui.out;
                })
            })?;
            if fresh {
                let card = self.flaps.iter().find(|f| f.has(y));
                let room = self.lay(cx, l, y, card.map(|f| (f.y, f.round)), now)?;
                if card.is_some_and(|f| f.fresh && !f.open.settled(now)) {
                    fade(&l.visual, Some(0.0), 1.0, cx.motion.content_in(), Duration::ZERO)?;
                }
                kids.InsertAtBottom(&l.visual)?;
                self.strips.get_mut(&i).unwrap()._room = room;
            }
        }
        match self.out.ring {
            Some((r, q)) => {
                if self.ring.is_none() {
                    let f = Frame::new(cx.gfx, (self.area.w * k, self.total * k), (2.0 * k).round(), cx.st.pal.accent)?;
                    kids.InsertAtTop(&f.visual)?;
                    self.ring = Some(f);
                }
                self.ring.as_ref().unwrap().go(px(r, k), q * k, cx.motion.follow(), Duration::ZERO)?;
            }
            None => {
                if let Some(f) = self.ring.take() {
                    kids.Remove(&f.visual)?;
                }
            }
        }
        match (self.out.caret, &self.caret) {
            (Some(r), Some(c)) => c.place(px(r, k))?,
            (Some(r), None) => {
                let c = Caret::new(cx.gfx, cx.st.pal.accent)?;
                kids.InsertAtTop(&c.visual)?;
                c.place(px(r, k))?;
                self.caret = Some(c);
            }
            (None, _) => {
                if let Some(c) = self.caret.take() {
                    kids.Remove(&c.visual)?;
                }
            }
        }
        Ok(())
    }
    /// Scroll no further than it takes to see all of `r`.
    fn show(&mut self, cx: &Cx, w: &What, r: Rect) -> Result<()> {
        let spring = cx.motion.follow().map(|s| Spring::new(s.omega, 1.0));
        self.go(cx, w, self.reach(r), spring)
    }
    /// How far to scroll for that.
    fn reach(&self, r: Rect) -> f32 {
        // Clear of the edges, where everything fades. At the top the heading above it comes along.
        const EDGE: f32 = 24.0;
        if r.y < 60.0 {
            0.0
        } else if r.y - EDGE < self.scroll {
            r.y - EDGE
        } else if r.bottom() + EDGE > self.scroll + self.area.h {
            // Of what is too tall, rather the beginning.
            (r.bottom() + EDGE - self.area.h).min(r.y - EDGE)
        } else {
            self.scroll
        }
    }
    fn limit(&self) -> f32 {
        (self.total - self.area.h).max(0.0)
    }
    /// Put the mark on the right edge where the scrolling has got to.
    fn mark(&mut self, k: f32, spring: Option<Spring>) -> Result<()> {
        let h = (self.area.h * self.area.h / self.total.max(1.0)).max(24.0);
        let y = (self.area.h - h) * self.scroll / self.limit().max(1.0);
        let size = Vector2 { X: (3.0 * k).round(), Y: h * k };
        self.thumb.SetSize(size)?;
        self.ends.SetSize(size)?;
        self.ends.SetCornerRadius(Vector2 { X: size.X / 2.0, Y: size.X / 2.0 })?;
        run(&self.thumb, &mut self.marked, ((self.area.w - 4.0) * k).round(), y * k, spring)
    }
    fn go(&mut self, cx: &Cx, w: &What, to: f32, spring: Option<Spring>) -> Result<()> {
        let to = to.clamp(0.0, self.limit());
        if to == self.scroll {
            return Ok(());
        }
        self.scroll = to;
        self.paint(cx, w, false)?;
        self.slide(-(to * cx.scale).round(), spring)?;
        // Show for a moment where we are.
        self.mark(cx.scale, spring)?;
        let a = cx.gfx.compositor.CreateScalarKeyFrameAnimation()?;
        for (t, v) in [(0.1, 1.0), (0.6, 1.0), (1.0, 0.0)] {
            a.InsertKeyFrame(t, v)?;
        }
        a.SetDuration(smooth_compose::glass::span(Duration::from_millis(900)))?;
        self.thumb.StartAnimation(h!("Opacity"), &a)
    }
    /// Begin where the page before this one had got to.
    fn resume(&mut self, cx: &Cx, w: &What, at: f32) -> Result<()> {
        self.scroll = at.clamp(0.0, self.limit());
        self.paint(cx, w, false)?;
        self.slide(-(self.scroll * cx.scale).round(), None)?;
        self.mark(cx.scale, None)
    }
    fn slide(&mut self, y: f32, spring: Option<Spring>) -> Result<()> {
        run(&self.scroller, &mut self.offset, 0.0, y, spring)
    }
}

/// Move what scrolls to `y` pixels, on a spring that starts where it is and as fast as it moves. `x` never changes.
fn run(v: &impl Interface, at: &mut Animated, x: f32, y: f32, spring: Option<Spring>) -> Result<()> {
    let now = Instant::now();
    let from = at.value(now);
    let speed = at.go(now, y, spring);
    match spring {
        Some(s) if !at.settled(now) => launch(v, h!("Offset.Y"), (from, speed), y, s),
        _ => glide(v, x, y, None),
    }
}
/// Send a number of something to `to`, from a value and with a speed that are known.
fn launch(o: &impl Interface, name: &HSTRING, (from, speed): (f32, f32), to: f32, s: Spring) -> Result<()> {
    let o: CompositionObject = o.cast()?;
    let a = o.Compositor()?.CreateSpringScalarAnimation()?;
    a.SetDampingRatio(s.zeta)?;
    a.SetPeriod(span(s.period()))?;
    a.SetInitialValue(&single(from)?)?;
    a.SetInitialVelocity(speed)?;
    a.SetFinalValue(&single(to)?)?;
    o.StartAnimation(name, &a)
}

/// A sprite on screen. A picture has two parts: the outer one glides to its place and grows under
/// the pointer, the picture inside gives way and hops.
struct Live {
    sprite: Sprite,
    pic: Option<(ContainerVisual, Layer)>,
    dot: Option<Frame>,
}

/// What can happen to a picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Poke {
    Down,
    Up,
    /// So many units high.
    Hop(f32),
    Dip,
}
/// How far a hop goes when something opens, and when it only comes to the front.
pub const LEAP: f32 = 15.0;
pub const STEP: f32 = 6.0;

/// One content of the glass. Another panel is a new page fading in; another list under the
/// same chrome keeps this page and cross-fades only the list.
pub struct Page {
    root: ContainerVisual,
    above: ContainerVisual,
    chrome: Layer,
    size: Rect,
    body: Option<Body>,
    hover: Option<Frame>,
    ring: Option<Frame>,
    focus: Option<Frame>,
    caret: Option<Caret>,
    wave: Option<(Rect, Color, Wave)>,
    marquee: Option<(Rect, String, Marquee)>,
    sprites: HashMap<String, Live>,
    /// On their way out: from where to take them, and when.
    gone: Vec<(ContainerVisual, Visual, Instant)>,
    turned: bool,
    /// Follows the pointer, so it is not told where to be.
    pub held: Option<String>,
    pub out: Out,
}

impl Page {
    fn new(cx: &Cx, glass: &Glass) -> Result<Page> {
        let c = &cx.gfx.compositor;
        let (root, above) = (c.CreateContainerVisual()?, c.CreateContainerVisual()?);
        let chrome = cx.gfx.layer()?;
        root.Children()?.InsertAtTop(&chrome.visual)?;
        glass.content.Children()?.InsertAtTop(&root)?;
        glass.above.Children()?.InsertAtTop(&above)?;
        Ok(Page {
            root,
            above,
            chrome,
            size: Rect::default(),
            body: None,
            hover: None,
            ring: None,
            focus: None,
            caret: None,
            wave: None,
            marquee: None,
            sprites: HashMap::new(),
            gone: vec![],
            turned: false,
            held: None,
            out: Out::default(),
        })
    }

    fn drop_part(&self, v: &impl Interface) {
        if let Ok(v) = v.cast::<Visual>() {
            let _ = self.root.Children().and_then(|c| c.Remove(&v));
        }
    }

    /// The list that was there fades out under the new one, then goes.
    fn retire(&mut self, cx: &Cx, old: Body) -> Result<()> {
        let out = cx.motion.content_out();
        fade(&old.clip, None, 0.0, out, Duration::ZERO)?;
        self.gone.push((self.root.clone(), old.clip.cast()?, Instant::now() + out));
        Ok(())
    }

    /// `at`: the glass' target in units of the interface. `swap`: another list under the same
    /// chrome, so the list cross-fades and starts at its top, however alike the two lists are.
    fn paint(&mut self, cx: &Cx, glass: &Glass, w: &What, at: Rect, swap: bool) -> Result<()> {
        let k = cx.scale;
        let p = px(at, k);
        if (p.w, p.h) != (self.size.w, self.size.h) {
            self.size = p;
            glass.pin(&self.root, p.w, p.h)?;
            glass.pin(&self.above, p.w, p.h)?;
            // These are as large as the page.
            for f in [self.hover.take(), self.ring.take(), self.focus.take()].into_iter().flatten() {
                self.drop_part(&f.visual);
            }
        }
        let mut out = Out::default();
        self.chrome.paint(at.w, at.h, k, |p| {
            let mut ui = Ui::new(p, cx.st, cx.ctx);
            views::draw(&mut ui, w);
            out = ui.out;
        })?;
        self.out = out;
        self.parts(cx)?;
        self.sprites(cx)?;
        match self.out.body {
            Some((area, total)) => {
                let first = self.body.is_none();
                let fold = self.out.fold.clone();
                if swap || self.body.as_mut().is_none_or(|b| b.area != area || b.total != total || !b.folds(cx, fold.as_ref())) {
                    let was = self.body.take();
                    let mut b = Body::new(cx, &self.root, area, total, fold.as_ref())?;
                    if swap {
                        b.scroll = 0.0;
                        fade(&b.clip, Some(0.0), 1.0, cx.motion.content_in(), Duration::ZERO)?;
                        if let Some(old) = was {
                            self.retire(cx, old)?;
                        }
                        b.mark(k, None)?;
                    } else if let Some(mut old) = was {
                        self.gone.extend(b.take_over(cx, &mut old, fold.as_ref())?);
                        self.drop_part(&old.clip);
                    } else {
                        b.mark(k, None)?;
                    }
                    self.body = Some(b);
                }
                let b = self.body.as_mut().unwrap();
                b.paint(cx, w, true)?;
                if let Some(r) = b.out.start.filter(|_| first) {
                    b.resume(cx, w, r.cy() - area.h / 2.0)?;
                }
            }
            None => {
                if let Some(b) = self.body.take() {
                    if swap {
                        self.retire(cx, b)?;
                    } else {
                        self.drop_part(&b.clip);
                    }
                }
            }
        }
        if swap {
            // Places have new numbers: no frame may stay on the place it had.
            self.hover(cx, None)?;
            self.focus(cx, w, None)?;
        }
        Ok(())
    }

    fn parts(&mut self, cx: &Cx) -> Result<()> {
        let (k, pal, kids) = (cx.scale, &cx.st.pal, self.root.Children()?);
        let area = (self.size.w, self.size.h);
        match self.out.ring {
            Some((r, q)) => {
                if self.ring.is_none() {
                    let f = Frame::new(cx.gfx, area, (2.0 * k).round(), pal.accent)?;
                    kids.InsertAtTop(&f.visual)?;
                    self.ring = Some(f);
                }
                self.ring.as_ref().unwrap().go(px(r, k), q * k, cx.motion.follow(), Duration::ZERO)?;
            }
            None => {
                if let Some(f) = self.ring.take() {
                    self.drop_part(&f.visual);
                }
            }
        }
        match self.out.wave {
            Some((r, c)) => {
                let r = px(r, k);
                match &mut self.wave {
                    Some((at, col, w)) if *at == r => {
                        if *col != c {
                            *col = c;
                            w.color(cx.gfx, c)?;
                        }
                    }
                    _ => {
                        if let Some(w) = self.wave.take() {
                            self.drop_part(&w.2.visual);
                        }
                        let w = Wave::new(cx.gfx, r, c)?;
                        kids.InsertAtTop(&w.visual)?;
                        self.wave = Some((r, c, w));
                    }
                }
            }
            None => {
                if let Some(w) = self.wave.take() {
                    self.drop_part(&w.2.visual);
                }
            }
        }
        match self.out.marquee.clone() {
            Some((r, t, s)) => {
                let r = px(r, k);
                if self.marquee.as_ref().is_none_or(|m| m.0 != r || m.1 != t) {
                    if let Some(m) = self.marquee.take() {
                        self.drop_part(&m.2.visual);
                    }
                    let m = Marquee::new(cx.gfx, r, k, &t, s)?;
                    kids.InsertAtTop(&m.visual)?;
                    self.marquee = Some((r, t, m));
                }
            }
            None => {
                if let Some(m) = self.marquee.take() {
                    self.drop_part(&m.2.visual);
                }
            }
        }
        match self.out.caret {
            Some(r) => {
                if self.caret.is_none() {
                    let c = Caret::new(cx.gfx, pal.accent)?;
                    kids.InsertAtTop(&c.visual)?;
                    self.caret = Some(c);
                }
                self.caret.as_ref().unwrap().place(px(r, k))?;
            }
            None => {
                if let Some(c) = self.caret.take() {
                    self.drop_part(&c.visual);
                }
            }
        }
        Ok(())
    }

    /// Match the sprites on screen with the ones the view declared: move, change, add, remove.
    fn sprites(&mut self, cx: &Cx) -> Result<()> {
        let k = cx.scale;
        let kids = self.above.Children()?;
        let list = std::mem::take(&mut self.out.sprites);
        let first = self.sprites.is_empty();
        let mut old = std::mem::take(&mut self.sprites);
        for s in &list {
            let r = px(s.r, k);
            let was = old.remove(&s.key);
            let fresh = was.is_none();
            let mut live = was.unwrap_or(Live { sprite: s.clone(), pic: None, dot: None });
            let q = r.h / 2.0;
            match &s.draw {
                Drawn::Dot(col) => {
                    if live.dot.is_none() {
                        let f = Frame::new(cx.gfx, (self.size.w * 4.0, self.size.h * 2.0), 0.0, *col)?;
                        kids.InsertAtBottom(&f.visual)?;
                        live.dot = Some(f);
                    }
                    let d = live.dot.as_ref().unwrap();
                    if live.sprite.draw != s.draw {
                        d.color(cx.gfx, *col)?;
                    }
                    d.go(r, q, cx.motion.follow(), cx.motion.content_in())?;
                }
                _ => {
                    let changed = live.sprite.draw != s.draw || live.sprite.r.w != s.r.w;
                    if live.pic.is_none() {
                        let (holder, l) = (cx.gfx.compositor.CreateContainerVisual()?, cx.gfx.layer()?);
                        holder.Children()?.InsertAtTop(&l.visual)?;
                        kids.InsertAtTop(&holder)?;
                        live.pic = Some((holder, l));
                    }
                    let (holder, l) = live.pic.as_ref().unwrap();
                    if fresh || changed || l.stale() {
                        // Twice the pixels where the picture may grow.
                        let more = if s.magnify { 2.0 } else { 1.0 };
                        l.paint(s.r.w, s.r.h, k * more, |p| {
                            let a = p.area();
                            draw_sprite(p, &cx.st.pal, &s.draw, a)
                        })?;
                        l.stretch()?;
                        l.visual.SetSize(Vector2 { X: r.w, Y: r.h })?;
                        holder.SetSize(Vector2 { X: r.w, Y: r.h })?;
                    }
                    if fresh {
                        // It stands on the edge of the screen; the mark turns around its middle.
                        let ground = if s.draw == Drawn::Mark { r.h / 2.0 } else { self.ground(cx, r.h) };
                        l.visual.SetCenterPoint(Vector3 { X: r.w / 2.0, Y: ground, Z: 0.0 })?;
                    }
                    if fresh && s.magnify {
                        holder.SetCenterPoint(Vector3 { X: r.w / 2.0, Y: self.ground(cx, r.h), Z: 0.0 })?;
                        if cx.st.cfg.bar.magnify && !cx.motion.reduced {
                            cx.lens.attach(&holder.cast()?, 92.0 * k, GROWTH)?;
                        }
                    }
                    if self.held.as_deref() != Some(&s.key) {
                        glide(holder, r.x, r.y, cx.motion.follow().filter(|_| !fresh))?;
                    }
                    if fresh && !first {
                        fade(holder, Some(0.0), 1.0, cx.motion.content_in(), Duration::ZERO)?;
                        scale(&l.visual, Some(0.35), 1.0, cx.motion.bounce(), Duration::ZERO)?;
                    }
                }
            }
            live.sprite = s.clone();
            self.sprites.insert(s.key.clone(), live);
        }
        let out = cx.motion.popover();
        for (_, l) in old {
            let v: Visual = match (&l.pic, &l.dot) {
                (Some((holder, l)), _) => {
                    zoom(&l.visual, None, 0.4, out)?;
                    holder.cast()?
                }
                (_, Some(d)) => d.visual.cast()?,
                _ => continue,
            };
            fade(&v, None, 0.0, out, Duration::ZERO)?;
            self.gone.push((self.above.clone(), v, Instant::now() + out));
        }
        self.out.sprites = list;
        Ok(())
    }
    /// Put a held sprite under the pointer.
    pub fn carry(&self, key: &str, x: f32, k: f32) -> Result<()> {
        if let Some((l, s)) = self.sprites.get(key).and_then(|l| Some((l.pic.as_ref()?, &l.sprite))) {
            glide(&l.0, ((x - s.r.w / 2.0) * k).round(), (s.r.y * k).round(), None)?;
        }
        Ok(())
    }

    /// The side of a picture that is towards the edge of the screen.
    fn ground(&self, cx: &Cx, h: f32) -> f32 {
        if cx.st.cfg.bar.edge == Edge::Bottom {
            h
        } else {
            0.0
        }
    }
    /// Let a picture feel what happened to it.
    pub fn poke(&self, cx: &Cx, key: &str, p: Poke) -> Result<()> {
        let Some((_, l)) = self.sprites.get(key).and_then(|l| l.pic.as_ref()) else { return Ok(()) };
        let up = if cx.st.cfg.bar.edge == Edge::Bottom { cx.scale } else { -cx.scale };
        let v: Visual = l.visual.cast()?;
        match p {
            _ if cx.motion.reduced => Ok(()),
            Poke::Down => scale(&v, None, 0.8, cx.motion.feedback(), Duration::ZERO),
            Poke::Up => scale(&v, None, 1.0, cx.motion.bounce(), Duration::ZERO),
            Poke::Hop(_) if cx.motion.hop().is_zero() => scale(&v, None, 1.0, cx.motion.bounce(), Duration::ZERO),
            // A smaller hop takes less time.
            Poke::Hop(high) => play::hop(&v, high * up, cx.motion.hop().mul_f32((high / LEAP).sqrt().min(1.0))),
            Poke::Dip => play::dip(&v, 7.0 * up, cx.motion.bounce()),
        }
    }
    /// The pictures come out one after another, starting at the pointer. `x` is where that is on the page.
    pub fn emerge(&self, cx: &Cx, x: f32, after: Duration) -> Result<()> {
        let down = if cx.st.cfg.bar.edge == Edge::Bottom { 30.0 } else { -30.0 } * cx.scale;
        for l in self.sprites.values().filter(|l| l.sprite.magnify) {
            let Some((_, p)) = &l.pic else { continue };
            let far = (l.sprite.r.cx() - x).abs();
            let after = after + cx.motion.wave(far * 2.2);
            let on = cx.motion.emerge((1.0 - far / 400.0).max(0.0));
            go(&p.visual, h!("Offset.Y"), on.map(|_| down), 0.0, on, after)?;
            scale(&p.visual, on.map(|_| 0.3), 1.0, on, after)?;
        }
        Ok(())
    }
    /// The mark lies on its side while Start is open.
    pub fn turn(&mut self, cx: &Cx, on: bool) -> Result<()> {
        if std::mem::replace(&mut self.turned, on) == on {
            return Ok(());
        }
        match self.sprites.values().find(|l| l.sprite.draw == Drawn::Mark).and_then(|l| l.pic.as_ref()) {
            Some((_, l)) => go(&l.visual, h!("RotationAngleInDegrees"), None, if on { 90.0 } else { 0.0 }, cx.motion.panel(), Duration::ZERO),
            None => Ok(()),
        }
    }

    /// A place gives way under the finger and lights up from there; `None` when it is let go.
    pub fn press(&mut self, cx: &Cx, p: Place, at: Option<(f32, f32)>) -> Result<()> {
        let k = cx.scale;
        let frame = match p {
            Place::Chrome(_) => self.hover.as_ref(),
            Place::Body(_) => self.body.as_ref().map(|b| &b.hover),
        };
        if let Some(f) = frame {
            let (by, on) = if at.is_some() { (2.0 * k, cx.motion.feedback()) } else { (0.0, cx.motion.bounce()) };
            f.squeeze(by, on)?;
        }
        let time = cx.motion.bloom();
        let Some(((x, y), (r, q))) = at.zip(self.spot(p).and_then(|s| Some((s.r, s.glow?)))).filter(|_| !time.is_zero()) else { return Ok(()) };
        let c = cx.st.pal.glow;
        let light = c.alpha((c.a * 3.2).min(0.5));
        // Above what is painted, below what moves.
        let (host, above, x, y): (_, Visual, _, _) = match (p, &self.body) {
            (Place::Body(_), Some(b)) => (b.scroller.clone(), b.hover.visual.cast()?, x - b.area.x, y - b.area.y + b.scroll),
            _ => (self.root.clone(), self.chrome.visual.cast()?, x, y),
        };
        let v = play::bloom(cx.gfx, px(r, k), q * k, (x * k, y * k), light, time)?;
        host.Children()?.InsertAbove(&v, &above)?;
        self.gone.push((host, v.cast()?, Instant::now() + time));
        Ok(())
    }

    pub fn levels(&self, v: &[f32; 5], time: Duration) {
        if let Some(w) = &self.wave {
            let _ = w.2.set(v, time);
        }
    }
    pub fn has_wave(&self) -> bool {
        self.wave.is_some()
    }

    /// What is at a point of the page. Later spots lie on top of earlier ones.
    pub fn hit(&self, x: f32, y: f32) -> Option<Place> {
        if let Some(b) = self.body.as_ref().filter(|b| b.area.contains(x, y)) {
            let (bx, by) = (x - b.area.x, y - b.area.y + b.scroll);
            return b.out.spots.iter().rposition(|s| s.r.contains(bx, by)).map(Place::Body);
        }
        self.out.spots.iter().rposition(|s| s.r.contains(x, y)).map(Place::Chrome)
    }
    /// Where something dragged would go if it was let go of there.
    pub fn goal(&self, x: f32, y: f32) -> Option<&Goal> {
        let b = self.body.as_ref().filter(|b| b.area.contains(x, y))?;
        let (bx, by) = (x - b.area.x, y - b.area.y + b.scroll);
        b.out.goals.iter().rev().find(|g| g.0.contains(bx, by)).map(|g| &g.1)
    }
    /// How close a point is to the upper end of the scrolled part, down to -1, or to the lower, up to 1.
    pub fn brink(&self, y: f32) -> f32 {
        const NEAR: f32 = 44.0;
        let Some(b) = self.body.as_ref().filter(|b| b.limit() > 0.0) else { return 0.0 };
        let (up, down) = ((b.area.y + NEAR - y) / NEAR, (y - b.area.bottom() + NEAR) / NEAR);
        down.clamp(0.0, 1.0) - up.clamp(0.0, 1.0)
    }
    pub fn spot(&self, p: Place) -> Option<&Spot> {
        match p {
            Place::Chrome(i) => self.out.spots.get(i),
            Place::Body(i) => self.body.as_ref()?.out.spots.get(i),
        }
    }
    /// Where a spot is on the page, scrolling included.
    pub fn place(&self, p: Place) -> Option<Rect> {
        let r = self.spot(p)?.r;
        Some(match (p, &self.body) {
            (Place::Body(_), Some(b)) => r.offset(b.area.x, b.area.y - b.scroll),
            _ => r,
        })
    }
    /// Whether something in the scrolled part can be seen.
    pub fn in_view(&self, r: Rect) -> bool {
        self.body.as_ref().is_none_or(|b| r.bottom() > b.area.y + 2.0 && r.y < b.area.bottom() - 2.0)
    }
    /// All places in reading order: what is above the scrolled part, the part itself, the rest.
    pub fn order(&self) -> Vec<Place> {
        let chrome = (0..self.out.spots.len()).map(Place::Chrome);
        let Some(b) = &self.body else { return chrome.collect() };
        let (top, bottom): (Vec<_>, Vec<_>) = chrome.partition(|p| matches!(p, Place::Chrome(i) if self.out.spots[*i].r.y < b.area.y));
        top.into_iter().chain((0..b.out.spots.len()).map(Place::Body)).chain(bottom).collect()
    }
    /// The place of a field's text on the page and the size of its letters.
    pub fn edit(&self, f: Field) -> Option<(Rect, f32)> {
        let find = |o: &Out| o.edits.iter().find(|e| e.0 == f).map(|e| (e.1, e.2));
        find(&self.out).or_else(|| {
            let b = self.body.as_ref()?;
            find(&b.out).map(|(r, s)| (r.offset(b.area.x, b.area.y - b.scroll), s))
        })
    }
    /// The caret on the page, for input methods.
    pub fn caret(&self) -> Option<Rect> {
        self.out.caret.or_else(|| {
            let b = self.body.as_ref()?;
            b.out.caret.map(|r| r.offset(b.area.x, b.area.y - b.scroll))
        })
    }

    pub fn hover(&mut self, cx: &Cx, p: Option<Place>) -> Result<()> {
        let k = cx.scale;
        let glow = p.and_then(|p| self.spot(p).and_then(|s| Some((p, s.r, s.glow?))));
        let (time, spring) = (cx.motion.content_in().mul_f32(0.6), cx.motion.feedback());
        // Within a list the highlight slides, across the page it does not.
        let near = |f: &Frame, r: Rect| {
            spring.filter(|_| {
                f.at().is_some_and(|a| (a.w - r.w).abs() < 1.0 && (a.cx() - r.cx()).abs().min((a.cy() - r.cy()).abs()) < 1.0 && (a.cx() - r.cx()).hypot(a.cy() - r.cy()) < r.w.max(r.h) * 1.6)
            })
        };
        let mut done = [false; 2];
        match glow {
            Some((Place::Chrome(_), r, q)) => {
                if self.hover.is_none() {
                    let f = Frame::new(cx.gfx, (self.size.w, self.size.h), 0.0, cx.st.pal.glow)?;
                    self.root.Children()?.InsertAbove(&f.visual, &self.chrome.visual)?;
                    self.hover = Some(f);
                }
                let f = self.hover.as_ref().unwrap();
                let r = px(r, k);
                f.go(r, q * k, near(f, r), time)?;
                done[0] = true;
            }
            Some((Place::Body(_), r, q)) => {
                if let Some(b) = &mut self.body {
                    let r = px(r, k);
                    b.hover.go(r, q * k, near(&b.hover, r), time)?;
                    b.lit = Some((r, q * k));
                    done[1] = true;
                }
            }
            None => {}
        }
        if let Some(f) = self.hover.as_ref().filter(|_| !done[0]) {
            f.hide(time)?;
        }
        if let Some(b) = self.body.as_mut().filter(|_| !done[1]) {
            b.hover.hide(time)?;
            b.lit = None;
        }
        Ok(())
    }

    /// The frame that shows where the keyboard is.
    pub fn focus(&mut self, cx: &Cx, w: &What, p: Option<Place>) -> Result<()> {
        if let Some(f) = &self.focus {
            f.hide(Duration::ZERO)?;
        }
        if let Some(f) = self.body.as_ref().and_then(|b| b.focus.as_ref()) {
            f.hide(Duration::ZERO)?;
        }
        let Some((p, r, q)) = p.and_then(|p| self.spot(p).map(|s| (p, s.r, s.glow.unwrap_or(10.0)))) else { return Ok(()) };
        let k = cx.scale;
        let make = |w: f32, h: f32| Frame::new(cx.gfx, (w, h), (2.0 * k).round(), cx.st.pal.text);
        match p {
            Place::Chrome(_) => {
                if self.focus.is_none() {
                    let f = make(self.size.w, self.size.h)?;
                    self.root.Children()?.InsertAtTop(&f.visual)?;
                    self.focus = Some(f);
                }
                self.focus.as_ref().unwrap().go(px(r, k), q * k, None, Duration::ZERO)
            }
            Place::Body(_) => {
                let Some(b) = &mut self.body else { return Ok(()) };
                if b.focus.is_none() {
                    let f = make(b.area.w * k, b.total * k)?;
                    b.scroller.Children()?.InsertAtTop(&f.visual)?;
                    b.focus = Some(f);
                }
                b.focus.as_ref().unwrap().go(px(r, k), q * k, None, Duration::ZERO)?;
                b.show(cx, w, r)
            }
        }
    }

    /// Bring what is selected in the scrolled part into view.
    pub fn reveal(&mut self, cx: &Cx, w: &What) -> Result<()> {
        match self.body.as_mut().and_then(|b| Some((b.out.ring.map(|r| r.0).or(b.out.start)?, b))) {
            Some((r, b)) => b.show(cx, w, r),
            None => Ok(()),
        }
    }
    /// Returns whether there was anything to scroll. The pointer may be anywhere on the page.
    pub fn scroll(&mut self, cx: &Cx, w: &What, by: f32) -> Result<bool> {
        let spring = cx.motion.follow().map(|s| Spring::new(s.omega, 1.0));
        match self.body.as_mut().filter(|b| b.limit() > 0.0) {
            Some(b) => b.go(cx, w, b.scroll + by, spring).map(|_| true),
            None => Ok(false),
        }
    }

    fn leave(&self, time: Duration) -> Result<()> {
        fade(&self.root, None, 0.0, time, Duration::ZERO)?;
        fade(&self.above, None, 0.0, time, Duration::ZERO)
    }
    fn remove(&self, glass: &Glass) {
        let _ = glass.content.Children().and_then(|c| c.Remove(&self.root));
        let _ = glass.above.Children().and_then(|c| c.Remove(&self.above));
    }
    fn tick(&mut self, now: Instant) -> Option<Instant> {
        // Touching the compositor without need would wake this thread again, forever.
        self.gone.retain(|(host, v, t)| {
            if now >= *t {
                let _ = host.Children().and_then(|c| c.Remove(v));
            }
            now < *t
        });
        self.gone.iter().map(|g| g.2).min()
    }
}

pub struct Surface {
    pub what: What,
    key: views::Key,
    /// The list under the chrome changed since anyone asked: places have new numbers.
    pub swapped: bool,
    pub glass: Glass,
    pub page: Page,
    old: Vec<(Page, Instant)>,
    /// Where it is or is heading, in units of the interface.
    pub rect: Rect,
}

impl Surface {
    /// `anchor`: the point that stays while the glass grows.
    pub fn new(cx: &Cx, style: &GlassStyle, overlay: (f32, f32), what: &What, r: Rect, anchor: (f32, f32)) -> Result<Surface> {
        let glass = Glass::new(cx.gfx, overlay)?;
        if matches!(what, What::Menu(_)) {
            glass.over()?;
        }
        glass.style(style, &cx.st.pal)?;
        glass.set_anchor(anchor.0, anchor.1)?;
        let mut s = Surface { what: what.clone(), key: views::key(cx.st, what), swapped: false, page: Page::new(cx, &glass)?, glass, old: vec![], rect: r };
        s.glass.move_to(s.shape(cx, r), None)?;
        s.page.paint(cx, &s.glass, what, r, false)?;
        Ok(s)
    }
    fn shape(&self, cx: &Cx, r: Rect) -> Shape {
        Shape { rect: px(r, cx.scale), radius: views::radius(cx.st, &self.what, r.h) * cx.scale }
    }
    /// Show `what` at `r`. Paints only when `dirty` touches what is shown.
    pub fn update(&mut self, cx: &Cx, what: &What, r: Rect, dirty: u32, spring: Option<Spring>) -> Result<()> {
        let key = views::key(cx.st, what);
        let mut change = views::change(&self.key, &key);
        let other = self.what != *what;
        if change == views::Change::InPlace && other && !views::flows(&self.what, what) {
            change = views::Change::Page;
        }
        self.what = what.clone();
        let sized = (px(r, cx.scale).w, px(r, cx.scale).h) != (self.page.size.w, self.page.size.h);
        if change == views::Change::Content {
            // The chrome is painted again where it stands; only the list cross-fades.
            self.key = key;
            self.swapped = true;
            self.page.paint(cx, &self.glass, what, r, true)?;
        } else if change == views::Change::Page {
            self.key = key;
            let ring = self.page.ring.as_ref().and_then(|f| f.at());
            let mut next = Page::new(cx, &self.glass)?;
            // The selection frame crosses over from the old page.
            if let Some(at) = ring {
                let f = Frame::new(cx.gfx, (px(r, cx.scale).w, px(r, cx.scale).h), (2.0 * cx.scale).round(), cx.st.pal.accent)?;
                f.go(at, 12.0 * cx.scale, None, Duration::ZERO)?;
                next.root.Children()?.InsertAtTop(&f.visual)?;
                next.size = px(r, cx.scale);
                self.glass.pin(&next.root, next.size.w, next.size.h)?;
                self.glass.pin(&next.above, next.size.w, next.size.h)?;
                next.ring = Some(f);
            }
            next.paint(cx, &self.glass, what, r, false)?;
            let (out, into) = (cx.motion.content_out(), cx.motion.content_in());
            if !into.is_zero() {
                let (ax, ay) = self.glass.anchor();
                for v in [&next.root, &next.above] {
                    fade(v, Some(0.0), 1.0, into, out.mul_f32(0.5))?;
                    // It opens up together with the glass.
                    v.SetCenterPoint(Vector3 { X: next.size.w * ax, Y: next.size.h * ay, Z: 0.0 })?;
                    zoom(v, Some(0.95), 1.0, into * 3)?;
                }
            }
            let was = std::mem::replace(&mut self.page, next);
            was.leave(out)?;
            self.old.push((was, Instant::now() + out));
        } else if sized || other || dirty & views::topics(what) != 0 {
            self.page.paint(cx, &self.glass, what, r, false)?;
        }
        self.rect = r;
        self.glass.move_to(self.shape(cx, r), spring)
    }
    /// Colours or sizes changed: start over, without a transition.
    pub fn redo(&mut self, cx: &Cx, style: &GlassStyle) -> Result<()> {
        self.glass.style(style, &cx.st.pal)?;
        for (p, _) in self.old.drain(..) {
            p.remove(&self.glass);
        }
        let mut next = Page::new(cx, &self.glass)?;
        next.paint(cx, &self.glass, &self.what, self.rect, false)?;
        if let (Some(b), Some(old)) = (&mut next.body, &self.page.body) {
            b.resume(cx, &self.what, old.scroll)?;
        }
        std::mem::replace(&mut self.page, next).remove(&self.glass);
        Ok(())
    }
    /// A point of the overlay as a point of the page, if it is on this glass.
    pub fn local(&self, x: f32, y: f32) -> Option<(f32, f32)> {
        self.rect.contains(x, y).then_some((x - self.rect.x, y - self.rect.y))
    }
    pub fn tick(&mut self, now: Instant) -> Option<Instant> {
        let glass = &self.glass;
        self.old.retain(|(p, t)| {
            if now >= *t {
                p.remove(glass);
            }
            now < *t
        });
        let a = self.glass.tick(now).ok().flatten();
        let b = self.page.tick(now);
        self.old.iter().map(|o| o.1).chain(a).chain(b).min()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn strips_meet_without_sharing_a_pixel() {
        for screen in [1.0, 1.25, 1.5, 1.75, 2.0, 2.25, 3.0] {
            for size in [0.88, 1.0, 1.14, 1.3] {
                let k: f32 = screen * size;
                for cuts in [vec![], vec![100.3], vec![700.0, 1210.6], vec![480.0], vec![0.0, 300.0, 300.0]] {
                    let v = strips(5000.4, &cuts, k);
                    for w in v.windows(2) {
                        let ((y, h), next) = (w[0], w[1].0);
                        assert_eq!((y * k).round() + (h * k).ceil(), (next * k).round(), "strip at {y}, {k}, {cuts:?}");
                        assert!(((y * k) - (y * k).round()).abs() < 0.01);
                        assert!(h <= tile(k));
                    }
                    for c in cuts.iter().filter(|c| **c > 0.0) {
                        assert!(v.iter().any(|s| (s.0 * k).round() == (c * k).round()), "nothing begins at {c}");
                    }
                    let (y, h) = v[v.len() - 1];
                    assert!(((y + h) - 5000.4).abs() < 0.1);
                }
            }
        }
    }
}
