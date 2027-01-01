//! Map script world-space commands to one depth-tested Jian viewport.
use crate::art::{self, Media};
use crate::ui::program_ui::{color, number};
use anyhow::{Result, ensure};
use jian_ui::scene3d::{Camera3d, EulerRot, Mat4, Mesh3d, Object3d, Quat, Scene3d, Vec3};
use serde_json::Value;
use std::{collections::BTreeMap, sync::OnceLock};
fn vec3(v: &Value, start: usize) -> Vec3 {
    Vec3::new(number(&v[start]), number(&v[start + 1]), number(&v[start + 2]))
}
pub(crate) fn primitive(ball: bool) -> Mesh3d {
    static CUBE: OnceLock<Mesh3d> = OnceLock::new();
    static ROUND: OnceLock<Mesh3d> = OnceLock::new();
    if !ball {
        return CUBE.get_or_init(Mesh3d::cube).clone();
    }
    ROUND
        .get_or_init(|| {
            let mut positions = vec![];
            let mut indices = vec![];
            const N: u32 = 24;
            for y in 0..=N / 2 {
                let (s, c) = (std::f32::consts::PI * y as f32 / (N / 2) as f32).sin_cos();
                for x in 0..=N {
                    let (u, v) = (std::f32::consts::TAU * x as f32 / N as f32).sin_cos();
                    positions.push([s * v, c, s * u]);
                    let a = y * (N + 1) + x;
                    let b = a + N + 1;
                    if y < N / 2 && x < N {
                        indices.extend([a, a + 1, b, b, a + 1, b + 1]);
                    }
                }
            }
            Mesh3d::new(positions.clone(), indices).unwrap().with_normals(positions).unwrap()
        })
        .clone()
}
fn cylinder_mesh() -> Mesh3d {
    static CYL: OnceLock<Mesh3d> = OnceLock::new();
    CYL.get_or_init(|| {
        const N: u32 = 18;
        let (mut pos, mut norm, mut idx) = (vec![], vec![], vec![]);
        for i in 0..=N {
            let (s, c) = (std::f32::consts::TAU * i as f32 / N as f32).sin_cos();
            pos.push([c * 0.5, 0.5, s * 0.5]);
            norm.push([c, 0., s]);
            pos.push([c * 0.5, -0.5, s * 0.5]);
            norm.push([c, 0., s]);
        }
        for i in 0..N {
            let a = i * 2;
            idx.extend([a, a + 2, a + 1, a + 1, a + 2, a + 3]);
        }
        let tc = pos.len() as u32;
        pos.push([0., 0.5, 0.]);
        norm.push([0., 1., 0.]);
        for i in 0..=N {
            let (s, c) = (std::f32::consts::TAU * i as f32 / N as f32).sin_cos();
            pos.push([c * 0.5, 0.5, s * 0.5]);
            norm.push([0., 1., 0.]);
        }
        for i in 0..N {
            idx.extend([tc, tc + 2 + i, tc + 1 + i]);
        }
        let bc = pos.len() as u32;
        pos.push([0., -0.5, 0.]);
        norm.push([0., -1., 0.]);
        for i in 0..=N {
            let (s, c) = (std::f32::consts::TAU * i as f32 / N as f32).sin_cos();
            pos.push([c * 0.5, -0.5, s * 0.5]);
            norm.push([0., -1., 0.]);
        }
        for i in 0..N {
            idx.extend([bc, bc + 1 + i, bc + 2 + i]);
        }
        Mesh3d::new(pos, idx).unwrap().with_normals(norm).unwrap()
    })
    .clone()
}
fn cone_mesh() -> Mesh3d {
    static CONE: OnceLock<Mesh3d> = OnceLock::new();
    CONE.get_or_init(|| {
        const N: u32 = 16;
        let (mut pos, mut norm, mut idx) = (vec![], vec![], vec![]);
        let len = (0.5f32).hypot(1.0);
        let (up, slope) = (1.0 / len, 0.5 / len);
        for i in 0..N {
            let a0 = std::f32::consts::TAU * i as f32 / N as f32;
            let a1 = std::f32::consts::TAU * (i + 1) as f32 / N as f32;
            let (s0, c0) = a0.sin_cos();
            let (s1, c1) = a1.sin_cos();
            let (sm, cm) = ((a0 + a1) * 0.5).sin_cos();
            let v = pos.len() as u32;
            pos.push([0., 0.5, 0.]);
            norm.push([cm * up, slope, sm * up]);
            pos.push([c1 * 0.5, -0.5, s1 * 0.5]);
            norm.push([c1 * up, slope, s1 * up]);
            pos.push([c0 * 0.5, -0.5, s0 * 0.5]);
            norm.push([c0 * up, slope, s0 * up]);
            idx.extend([v, v + 1, v + 2]);
        }
        Mesh3d::new(pos, idx).unwrap().with_normals(norm).unwrap()
    })
    .clone()
}
fn ring_mesh() -> Mesh3d {
    static RING: OnceLock<Mesh3d> = OnceLock::new();
    RING.get_or_init(|| {
        const N: u32 = 24;
        let (mut pos, mut norm, mut idx) = (vec![], vec![], vec![]);
        for i in 0..=N {
            let (s, c) = (std::f32::consts::TAU * i as f32 / N as f32).sin_cos();
            pos.push([c, 0.5, s]);
            norm.push([0., 1., 0.]);
            pos.push([c * 0.78, 0.5, s * 0.78]);
            norm.push([0., 1., 0.]);
        }
        for i in 0..N {
            let a = i * 2;
            idx.extend([a, a + 1, a + 2, a + 2, a + 1, a + 3]);
        }
        Mesh3d::new(pos, idx).unwrap().with_normals(norm).unwrap()
    })
    .clone()
}
pub fn build(
    commands: &[Value],
    assets: &BTreeMap<String, Media>,
    aspect: f32,
    actors: &[Object3d],
) -> Result<Scene3d> {
    let mut scene =
        Scene3d { objects: actors.to_vec(), ambient: 0.44, softbox: true, ..Default::default() };
    let mut instances = BTreeMap::<String, Vec<Object3d>>::new();
    let mut triangles = 0;
    for v in commands {
        match v[0].as_str() {
            Some("camera") => {
                let eye = vec3(v, 1);
                let target = vec3(v, 4);
                let dir = (target - eye).normalize_or_zero();
                ensure!(dir != Vec3::ZERO, "Camera position and target must differ");
                let up = if dir.y.abs() > 0.999 { Vec3::NEG_Z } else { Vec3::Y };
                scene.camera = Camera3d {
                    eye,
                    target,
                    up,
                    fov_y: number(&v[7]).clamp(18., 110.).to_radians(),
                    near: 0.035,
                    far: 1500.,
                };
            }
            Some("light") => {
                if let Some(direction) = vec3(v, 1).try_normalize() {
                    scene.light_direction = direction;
                }
                scene.ambient = number(&v[4]).clamp(0.05, 1.);
                if number(&v[6]) > 0. {
                    scene.fog = Some((color(&v[5]), number(&v[6]) * 0.32, number(&v[6])));
                }
            }
            Some("box" | "sphere") => {
                let ball = v[0] == "sphere";
                let scale = if ball { Vec3::splat(number(&v[4])) } else { vec3(v, 4) };
                if scale.min_element() <= 0. {
                    continue;
                }
                let rot = Quat::from_euler(EulerRot::YXZ, number(&v[8]), number(&v[9]), number(&v[10]));
                let transform = Mat4::from_scale_rotation_translation(scale, rot, vec3(v, 1));
                let mesh = primitive(ball);
                triangles += mesh.indices().len() / 3;
                scene.objects.push(Object3d::new(
                    scene.objects.len() as u64,
                    mesh,
                    transform,
                    color(&v[if ball { 5 } else { 7 }]),
                ));
            }
            Some("cylinder" | "cone" | "ring3d") => {
                let kind = v[0].as_str().unwrap();
                let r = number(&v[4]);
                let h = number(&v[5]);
                if r <= 0. || h <= 0. {
                    continue;
                }
                let scale =
                    if kind == "ring3d" { Vec3::new(r, h, r) } else { Vec3::new(r * 2., h, r * 2.) };
                let rot = Quat::from_euler(EulerRot::YXZ, number(&v[7]), number(&v[8]), number(&v[9]));
                let transform = Mat4::from_scale_rotation_translation(scale, rot, vec3(v, 1));
                let mesh = match kind {
                    "cylinder" => cylinder_mesh(),
                    "cone" => cone_mesh(),
                    _ => ring_mesh(),
                };
                triangles += mesh.indices().len() / 3;
                scene.objects.push(Object3d::new(
                    scene.objects.len() as u64,
                    mesh,
                    transform,
                    color(&v[6]),
                ));
            }
            Some("model") => {
                let key = v[1].as_str().unwrap_or("");
                let Some(media) = assets.get(key) else { continue };
                let models = instances.entry(key.into()).or_insert_with(|| match media {
                    Media::Imported(m) => m.pieces.clone(),
                    Media::Model(m) => art::scene(m, Default::default(), 1.).objects.clone(),
                    Media::Photo(..) => vec![],
                });
                let scale = number(&v[5]) / if matches!(media, Media::Imported(_)) { 258. } else { 200. };
                let rot = Quat::from_euler(EulerRot::YXZ, number(&v[6]), number(&v[7]), number(&v[8]));
                let root = Mat4::from_scale_rotation_translation(Vec3::splat(scale), rot, vec3(v, 2));
                for model in models {
                    let mut object = model.clone();
                    object.transform = root * object.transform;
                    object.id = scene.objects.len() as u64;
                    triangles += object.mesh.indices().len() / 3;
                    scene.objects.push(object);
                    ensure!(
                        scene.objects.len() <= 16384 && triangles <= 3_000_000,
                        "3D scene exceeds geometry budget"
                    );
                }
            }
            _ => (),
        }
    }
    ensure!(
        scene.camera.view_projection(aspect).is_some() && !scene.objects.is_empty(),
        "Empty or invalid 3D view"
    );
    scene.shadow = scene.camera.fitted_shadow(aspect, scene.light_direction, 45., 2048);
    Ok(scene)
}
