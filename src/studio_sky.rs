use super::*;

pub(super) const ARENA: &[u8] = include_bytes!("../assets/arena.png");
pub(super) fn backdrop(w: f32, h: f32, media: Option<&crate::art::Media>) -> Div {
    let image = if let Some(crate::art::Media::Photo(bytes, id, _)) = media {
        Some((bytes.clone(), *id))
    } else {
        None
    };
    pos(0., 0., w, h).overflow_hidden().child(Sky::Game(image))
}
// The soft image is a tiny, prefiltered copy. Drawing it inside a clip keeps
// the color under the glass aligned without GPU readback or per-frame blur.
macro_rules! scene {
    ($name:literal) => {
        (
            include_bytes!(concat!("../assets/studio/", $name, ".jpg")),
            include_bytes!(concat!("../assets/studio/", $name, "-soft.jpg")),
        )
    };
}
const ART: [(&[u8], &[u8]); 6] =
    [scene!("beacon"), scene!("mail"), scene!("echo"), scene!("tram"), scene!("harbor"), scene!("surge")];
pub(super) const COUNT: usize = ART.len();
enum Sky {
    Ambient,
    Game(Option<(std::sync::Arc<Vec<u8>>, u64)>),
    Studio { index: usize, frost: Option<Rect>, shade: f32 },
}

pub(super) fn scene(w: f32, h: f32, index: usize, frost: Option<Rect>, shade: f32) -> Div {
    pos(0., 0., w, h).overflow_hidden().child(Sky::Studio { index: index % COUNT, frost, shade })
}
pub(super) fn ambient(w: f32, h: f32) -> Div {
    pos(0., 0., w, h).overflow_hidden().child(Sky::Ambient)
}
pub(super) fn studio(w: f32, h: f32) -> Div {
    div()
        .size_full()
        .bg(c(BG))
        .child(scene(w, h, 0, None, 0.51))
        .child(pos(0., 0., w, 60.).bg(title_tint()))
}

fn cover(r: Rect) -> Rect {
    let width = r.size.x.max(r.size.y * 1530. / 1028.);
    let height = width * 1028. / 1530.;
    // Hold the point of interest on the right and keep the skyline in frame.
    Rect::xywh(
        r.origin.x + (r.size.x - width) * 0.815,
        r.origin.y + (r.size.y - height) * 0.20,
        width,
        height,
    )
}

impl IntoElement for Sky {
    type Element = Self;
    fn into_element(self) -> Self {
        self
    }
}
impl Element for Sky {
    type RequestLayoutState = ();
    type PrepaintState = ();
    fn id(&self) -> Option<ElementId> {
        None
    }
    fn request_layout(
        &mut self,
        _: Option<&ElementId>,
        win: &mut Window,
        _: &mut App,
    ) -> (jian_ui::LayoutId, ()) {
        let full = taffy::Dimension::Percent(1.);
        (
            win.request_layout(
                taffy::Style { size: taffy::Size { width: full, height: full }, ..Default::default() },
                &[],
            ),
            (),
        )
    }
    fn prepaint(&mut self, _: Option<&ElementId>, _: Rect, _: &mut (), _: &mut Window, _: &mut App) {}
    fn paint(
        &mut self,
        _: Option<&ElementId>,
        r: Rect,
        _: &mut (),
        _: &mut (),
        _: &mut Window,
        _: &mut App,
        p: &mut dyn jian_ui::Painter,
    ) {
        match self {
            Self::Ambient => p.draw_image(cover(r), 0xfe7801, ART[0].1),
            Self::Game(Some((data, id))) => p.draw_image(r, *id, data),
            Self::Game(None) => p.draw_image(r, 0xfe7722, ARENA),
            Self::Studio { index, frost, shade } => {
                let art = cover(r);
                let id = 0xfe7800 + *index as u64 * 2;
                let (image, soft) = ART[*index];
                p.save();
                p.clip_rect(r);
                p.draw_image(art, id, image);
                if *shade > 0. {
                    p.fill_rect(r, Color { a: *shade, ..c(BG) });
                }
                if r.size.x < r.size.y * 1.18 {
                    let ink = |a| Color { a, ..c(BG) };
                    p.fill_round_rect_linear_gradient(
                        r,
                        0.,
                        &[(0., ink(0.86)), (0.64, ink(0.53)), (1., ink(0.15))],
                        0.,
                        1.,
                    );
                }
                if let Some(panel) = frost {
                    p.clip_round_rect(*panel, 24.);
                    p.draw_image(art, id + 1, soft);
                }
                p.restore();
            }
        }
    }
}
