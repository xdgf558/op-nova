use crate::library::{Entry, Library};
use anyhow::Result;
use jian_ui::{LayoutId, Painter, prelude::*, scene3d::Scene3d};
use op_editor_core::model3d::Model3d;

use std::sync::Arc;

pub fn c(x: u32) -> Color {
    Color::rgb_u8((x >> 16) as u8, (x >> 8) as u8, x as u8)
}
#[derive(Clone)]
pub enum Media {
    Model(Arc<Model3d>),
    Imported(Arc<crate::imported::Imported>),
    Photo(Arc<Vec<u8>>, u64, f32),
}
impl Media {
    pub fn load(lib: &Library, e: &Entry) -> Result<Self> {
        Self::decode(&e.file, e.image, std::fs::read(lib.path(&e.file)?)?)
    }
    pub(crate) fn decode(file: &str, image: bool, bytes: Vec<u8>) -> Result<Self> {
        if image {
            let image = jian_ui::scene3d::decode_texture(&bytes).map_err(anyhow::Error::msg)?;
            let [w, h] = image.size();
            // File timestamps are not texture identities. Several imported images
            // can be written in one tick on the same filesystem.
            use std::hash::{DefaultHasher, Hasher};
            let mut key = DefaultHasher::new();
            key.write(&bytes);
            Ok(Self::Photo(Arc::new(bytes), key.finish(), w as f32 / h as f32))
        } else {
            if crate::imported::external(file) {
                return Ok(Self::Imported(Arc::new(crate::imported::load(&bytes)?)));
            }
            Ok(Self::Model(Arc::new(crate::library::read_op(&bytes)?)))
        }
    }
}
#[derive(Clone, Copy)]
pub struct Camera {
    pub yaw: f32,
    pub pitch: f32,
    pub zoom: f32,
}
impl Default for Camera {
    fn default() -> Self {
        Self { yaw: 28., pitch: 12., zoom: 1. }
    }
}

pub fn scene(model: &Model3d, cam: Camera, aspect: f32) -> Arc<Scene3d> {
    let mut m = model.clone();
    m.spin = false;
    m.shadows = false;
    m.yaw = cam.yaw;
    m.pitch = cam.pitch;
    m.zoom = cam.zoom * 0.769;
    Arc::new(op_editor_ui::widgets::model3d::render_scene(&m, aspect, 0.))
}
pub enum Brand {
    Mark,
    Full,
}
impl IntoElement for Brand {
    type Element = Self;
    fn into_element(self) -> Self {
        self
    }
}
impl Element for Brand {
    type RequestLayoutState = ();
    type PrepaintState = ();
    fn id(&self) -> Option<ElementId> {
        None
    }
    fn request_layout(
        &mut self,
        _: Option<&ElementId>,
        window: &mut Window,
        _: &mut App,
    ) -> (LayoutId, ()) {
        // Both variants are 2× assets. Keep the cat circular and the wordmark unscaled.
        let width = taffy::Dimension::Length(match self {
            Self::Mark => 32.,
            Self::Full => 139.,
        });
        let height = taffy::Dimension::Length(32.);
        (
            window.request_layout(
                taffy::Style { size: taffy::Size { width, height }, flex_shrink: 0., ..Default::default() },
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
        p: &mut dyn Painter,
    ) {
        match self {
            Self::Mark => p.draw_image(r, 0xfe7721, include_bytes!("../assets/nova-mark-64.png")),
            Self::Full => p.draw_image(r, 0xfe7731, include_bytes!("../assets/station-cat.png")),
        }
    }
}
pub struct Art {
    pub media: Option<Media>,
    pub camera: Camera,
    pub main: bool,
}
impl IntoElement for Art {
    type Element = Self;
    fn into_element(self) -> Self {
        self
    }
}
impl Element for Art {
    type RequestLayoutState = ();
    type PrepaintState = ();
    fn id(&self) -> Option<ElementId> {
        None
    }
    fn request_layout(
        &mut self,
        _: Option<&ElementId>,
        window: &mut Window,
        _: &mut App,
    ) -> (LayoutId, ()) {
        let full = taffy::Dimension::Percent(1.);
        (
            window.request_layout(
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
        p: &mut dyn Painter,
    ) {
        if r.size.min_element() <= 0. {
            return;
        }
        p.save();
        p.clip_round_rect(r, if self.main { 0. } else { 7. });
        let (w, h) = (r.size.x, r.size.y);
        if !self.main {
            p.fill_round_rect_radial_gradient(
                r,
                0.,
                &[(0., c(0x575a7b)), (0.58, c(0x34364e)), (1., c(0x1c1e2c))],
                0.5,
                0.58,
                0.76,
                1.,
            );
        }
        match &self.media {
            Some(Media::Photo(img, key, ratio)) => {
                let scale =
                    if self.main { (w / ratio).min(h) * self.camera.zoom } else { (w / ratio).max(h) };
                let size = Point2D::new(*ratio * scale, scale);
                p.draw_image(Rect { origin: r.origin + (r.size - size) * 0.5, size }, *key, img);
            }
            Some(Media::Model(m)) => {
                p.draw_scene_3d(r, scene(m, self.camera, w / h));
            }
            Some(Media::Imported(m)) => {
                let mut snapshot = scene(&Model3d::default(), self.camera, w / h);
                let scene = Arc::make_mut(&mut snapshot);
                scene.objects = m.pieces.clone();
                scene.softbox = true;
                scene.camera.near = 0.45;
                p.draw_scene_3d(r, snapshot);
            }
            None => {}
        }
        p.restore();
    }
}
