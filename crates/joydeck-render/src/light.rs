//! Light rigs (`a:lightRig rig= dir=`) and materials (`a:sp3d prstMaterial=`) for 3-D shapes:
//! how bright a surface is for its normal.
//!
//! The three-point rig with the matte material is fitted to PowerPoint's exports (see
//! [`crate::bevel`]): `c · (0.453 + 0.731 · max(0, n · L)) + 14.7` with the key light from the upper
//! left. The classic solid materials are also fitted to PowerPoint exports. Each rig is a set of
//! directional lights with an ambient level and a colour tint, each material scales the diffuse
//! and ambient terms and adds a specular highlight.

mod smooth;

use joydeck_color::Rgba;
use quick_xml::{
    NsReader, XmlVersion,
    events::{BytesStart, Event},
    name::ResolveResult,
};

/// A light rig and material: what lights a 3-D surface.
#[derive(Clone, Debug, PartialEq)]
pub struct Lighting {
    lights: Vec<Lamp>,
    pub ambient: f64,
    pub diffuse: f64,
    /// Added to every channel (the measured lift of the three-point rig).
    pub lift: f64,
    /// Colour of the light, per channel.
    pub tint: [f64; 3],
    pub specular: f64,
    pub shininess: f64,
    /// `flat`: no shading at all.
    pub flat: bool,
}

#[derive(Clone, Debug, PartialEq)]
struct Lamp {
    direction: [f64; 3],
    strength: f64,
    halfway: [f64; 3],
    halfway_length: f64,
}

impl Lamp {
    fn new(direction: [f64; 3], strength: f64) -> Self {
        let halfway = [direction[0], direction[1], direction[2] + 1.0];
        Self {
            direction,
            strength,
            halfway,
            halfway_length: dot(halfway, halfway).sqrt().max(1e-9),
        }
    }

    fn diffuse(&self, normal: [f64; 3]) -> f64 {
        self.strength * dot(normal, self.direction).max(0.0)
    }

    fn highlight(&self, normal: [f64; 3], shininess: f64) -> f64 {
        let aligned = (dot(normal, self.halfway) / self.halfway_length).max(0.0);
        self.strength * aligned.powf(shininess)
    }
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn dir(az: f64, el: f64) -> [f64; 3] {
    let (az, el) = (az.to_radians(), el.to_radians());
    [el.cos() * az.cos(), el.cos() * az.sin(), el.sin()]
}

const DRAWINGML: &[u8] = b"http://schemas.openxmlformats.org/drawingml/2006/main";
const STRICT_DRAWINGML: &[u8] = b"http://purl.oclc.org/ooxml/drawingml/main";

#[derive(Default)]
struct SurfaceLight {
    rig: Option<String>,
    direction: Option<String>,
    material: Option<String>,
    camera: Option<SceneCamera>,
    scene: bool,
    rotation: Option<RigRotation>,
}

pub(super) struct SceneCamera {
    pub preset: Option<String>,
    pub rotation: Option<[f64; 3]>,
}

#[derive(Clone, Copy, Default)]
struct RigRotation {
    lat: f64,
    lon: f64,
    rev: f64,
}

impl RigRotation {
    fn is_identity(self) -> bool {
        self.lat == 0.0 && self.lon == 0.0 && self.rev == 0.0
    }

    fn read(element: &BytesStart<'_>) -> Option<Self> {
        let angle = |name: &[u8]| {
            attribute(element, name)
                .and_then(|value| value.parse::<i32>().ok())
                .map(|value| f64::from(value.rem_euclid(21_600_000)) / 60_000.0)
        };
        Some(Self {
            lat: angle(b"lat").unwrap_or_default(),
            lon: angle(b"lon").unwrap_or_default(),
            rev: angle(b"rev")?,
        })
    }

    fn highlight_attenuation(self) -> f64 {
        // A tilted rig turned past a quarter roll places its specular
        // peak outside the single-axis fit. Fade the extrapolated energy
        // in as the camera-facing component of the roll becomes negative.
        let tilt = self
            .lat
            .to_radians()
            .sin()
            .hypot(self.lon.to_radians().sin());
        let reverse_roll = (-self.rev.to_radians().cos()).max(0.0);
        0.65 * reverse_roll * (tilt / 20.0_f64.to_radians().sin()).min(1.0)
    }

    fn to_rig(self, normal: [f64; 3]) -> [f64; 3] {
        // The rig's forward transform is orthogonal. Its transformed basis
        // gives the three coordinates of a camera-space normal in rig space.
        [
            dot(normal, self.direction(0.0, 0.0)),
            dot(normal, self.direction(90.0, 0.0)),
            dot(normal, self.direction(0.0, 90.0)),
        ]
    }

    fn direction(self, az: f64, el: f64) -> [f64; 3] {
        if self.lat == 0.0 && self.lon == 0.0 {
            return dir(az + self.rev, el);
        }
        // The DrawingML light rig tilts about the horizontal axis, then the
        // vertical axis, then spins about the viewing axis (screen y down).
        let (lat_s, lat_c) = self.lat.to_radians().sin_cos();
        let (lon_s, lon_c) = self.lon.to_radians().sin_cos();
        let (rev_s, rev_c) = self.rev.to_radians().sin_cos();
        let [x, y, z] = dir(az, el);
        let tilted_y = lat_c * y - lat_s * z;
        let tilted_z = lat_s * y + lat_c * z;
        let turned_x = lon_c * x + lon_s * tilted_z;
        let turned_z = lon_c * tilted_z - lon_s * x;
        [
            rev_c * turned_x - rev_s * tilted_y,
            rev_s * turned_x + rev_c * tilted_y,
            turned_z,
        ]
    }
}

/// The normal transformation is precomputed once for the face and its bevel.
pub(super) struct SurfaceResponse {
    basis: [[f64; 3]; 3],
    response: smooth::Response,
    weight: f64,
    highlight_attenuation: f64,
}

impl SurfaceResponse {
    pub(super) fn shade(&self, light: &Lighting, color: Rgba, normal: [f64; 3]) -> Rgba {
        let transformed = std::array::from_fn(|axis| {
            self.basis
                .iter()
                .zip(normal)
                .map(|(v, weight)| v[axis] * weight)
                .sum()
        });
        let calibrated = self
            .response
            .shade(color, transformed, self.highlight_attenuation);
        if self.weight == 1.0 {
            return calibrated;
        }
        let reference = light.shade(color, normal);
        let mix =
            |a, b| (f64::from(a) * self.weight + f64::from(b) * (1.0 - self.weight)).round() as u8;
        Rgba {
            r: mix(calibrated.r, reference.r),
            g: mix(calibrated.g, reference.g),
            b: mix(calibrated.b, reference.b),
            a: color.a,
        }
    }
}

fn attribute(element: &BytesStart<'_>, key: &[u8]) -> Option<String> {
    let value = element.try_get_attribute(key).ok()??;
    value
        .decoded_and_normalized_value(XmlVersion::Implicit1_0, element.decoder())
        .ok()
        .map(|value| value.trim().to_owned())
}

impl SurfaceLight {
    /// The model stores scene3d and sp3d as sibling fragments for lossless writing.
    fn read(raw: &str) -> Self {
        let mut reader = NsReader::from_str(raw);
        let mut light = Self::default();
        let mut depth = 0usize;
        let mut scene = false;
        let mut rig = false;
        let mut camera = false;
        while let Ok((namespace, event)) = reader.read_resolved_event() {
            let drawing = match namespace {
                ResolveResult::Bound(ns) => matches!(ns.as_ref(), DRAWINGML | STRICT_DRAWINGML),
                // Native projects created before import attached their fragments without declarations.
                ResolveResult::Unknown(prefix) => prefix == b"a",
                ResolveResult::Unbound => true,
            };
            match event {
                Event::Start(ref element) | Event::Empty(ref element) => {
                    let name = element.local_name();
                    match (depth, drawing, name.as_ref()) {
                        (0, _, _) => {
                            scene = drawing && name.as_ref() == b"scene3d";
                            light.scene |= scene;
                            if drawing && name.as_ref() == b"sp3d" {
                                light.material = attribute(element, b"prstMaterial");
                            }
                        }
                        (1, _, _) => {
                            rig = scene && drawing && name.as_ref() == b"lightRig";
                            camera = scene && drawing && name.as_ref() == b"camera";
                            if camera {
                                light.camera = Some(SceneCamera {
                                    preset: attribute(element, b"prst"),
                                    rotation: None,
                                });
                            }
                            if rig {
                                light.rig = attribute(element, b"rig");
                                light.direction = attribute(element, b"dir");
                                light.rotation = None;
                            }
                        }
                        (2, true, b"rot") if camera => {
                            if let Some(camera) = &mut light.camera {
                                camera.rotation = Some([b"lat", b"lon", b"rev"].map(|key| {
                                    attribute(element, key)
                                        .and_then(|value| value.parse::<i32>().ok())
                                        .map_or(0.0, |angle| f64::from(angle) / 60_000.0)
                                }));
                            }
                        }
                        (2, true, b"rot") if rig => {
                            light.rotation = RigRotation::read(element);
                        }
                        _ => {}
                    }
                    if matches!(event, Event::Start(_)) {
                        depth += 1;
                    }
                }
                Event::End(_) => depth = depth.saturating_sub(1),
                Event::Eof => break,
                _ => {}
            }
        }
        light
    }
}

pub(super) fn scene_camera(raw: &str) -> Option<SceneCamera> {
    SurfaceLight::read(raw).camera
}

/// The classic wireframe material is rendered as geometry edges. Legacy
/// oblique cameras shift depth while leaving the face parallel to the screen.
pub(super) fn wireframe_camera(raw: &str) -> Option<String> {
    let surface = SurfaceLight::read(raw);
    (surface.scene && surface.material.as_deref() == Some("legacyWireframe")).then(|| {
        surface
            .camera
            .and_then(|camera| camera.preset)
            .unwrap_or_else(|| "orthographicFront".into())
    })
}

#[derive(Clone, Copy)]
struct Material {
    diffuse: f64,
    ambient: f64,
    reflectance: f64,
    gloss: f64,
    lift: f64,
    flat: bool,
    preserve_gain: bool,
}

impl Material {
    fn preset(name: Option<&str>, rig: &str) -> Self {
        // Legacy materials use a multiplicative color model on their front
        // face. Calibrate against PowerPoint grayscale ramps, including
        // the distinct response of its legacy flat light rig.
        let legacy_gain = match (name, rig) {
            (Some("legacyMatte"), "legacyFlat1") => Some(1.51),
            (Some("legacyPlastic"), "legacyFlat1") => Some(2.24),
            (Some("legacyMetal"), "legacyFlat1") => Some(1.74),
            (Some("legacyMatte"), _) => Some(1.56),
            (Some("legacyPlastic"), _) => Some(1.97),
            (Some("legacyMetal"), _) => Some(1.46),
            _ => None,
        };
        if let Some(gain) = legacy_gain {
            return Self {
                diffuse: gain,
                ambient: gain,
                reflectance: 0.0,
                gloss: 1.0,
                lift: 0.0,
                flat: false,
                preserve_gain: matches!(rig, "threePt" | "legacyFlat1"),
            };
        }
        let (diffuse, ambient, reflectance, gloss) = match name {
            Some("plastic") => (1.0, 1.0, 0.45, 24.0),
            Some("metal") => (0.8, 0.9, 0.7, 40.0),
            Some("softmetal") => (0.9, 0.95, 0.35, 12.0),
            Some("powder" | "translucentPowder") => (0.85, 1.12, 0.0, 1.0),
            Some("dkEdge") => (1.12, 0.8, 0.1, 8.0),
            Some("softEdge") => (0.9, 1.08, 0.05, 6.0),
            Some("clear") => (0.9, 1.0, 0.6, 50.0),
            _ => (1.0, 1.0, 0.0, 1.0),
        };
        Self {
            diffuse,
            ambient,
            reflectance,
            gloss,
            lift: 14.7,
            flat: name == Some("flat"),
            preserve_gain: false,
        }
    }
}

/// The rig's lights as (azimuth, elevation, strength), its ambient level and tint.
type DirectionalRig = (&'static [(f64, f64, f64)], f64, [f64; 3]);

fn rig(name: &str) -> DirectionalRig {
    const WHITE: [f64; 3] = [1.0, 1.0, 1.0];
    match name {
        "balanced" => (
            &[(240.0, 40.0, 0.75), (300.0, 40.0, 0.35), (90.0, 30.0, 0.25)],
            0.47,
            WHITE,
        ),
        "soft" => (&[(270.0, 60.0, 0.6)], 0.58, WHITE),
        "harsh" => (&[(225.0, 30.0, 1.15)], 0.3, WHITE),
        "flood" => (&[(270.0, 70.0, 0.8), (240.0, 40.0, 0.35)], 0.5, WHITE),
        "contrasting" => (&[(210.0, 30.0, 1.05), (30.0, 20.0, 0.3)], 0.33, WHITE),
        "morning" => (&[(240.0, 35.0, 0.9)], 0.45, [1.0, 0.95, 0.85]),
        "sunrise" => (&[(200.0, 20.0, 0.95)], 0.42, [1.0, 0.88, 0.75]),
        "sunset" => (&[(340.0, 20.0, 0.95)], 0.42, [1.0, 0.82, 0.7]),
        "chilly" => (&[(240.0, 45.0, 0.85)], 0.45, [0.88, 0.94, 1.0]),
        "freezing" => (&[(240.0, 45.0, 0.85)], 0.45, [0.8, 0.9, 1.0]),
        "twoPt" => (&[(225.0, 45.0, 0.8), (315.0, 45.0, 0.45)], 0.42, WHITE),
        "glow" => (&[(270.0, 85.0, 0.55)], 0.68, WHITE),
        "brightRoom" => (&[(270.0, 60.0, 0.45)], 0.75, WHITE),
        // threePt and the legacy rigs.
        _ => (&[(240.0, 45.0, 1.0)], 0.453, WHITE),
    }
}

/// Per-channel response of a front-facing matte surface, fitted to PowerPoint
/// 16 grayscale ramps. Normalize before tilting, so the fitted front response
/// leaves the angular curve and the calibrated legacy-material presets intact.
fn measured_rig_gain(name: &str) -> Option<[f64; 3]> {
    Some(match name {
        "legacyFlat1" => [1.461; 3],
        "legacyFlat2" => [0.725; 3],
        "legacyFlat3" => [0.7573; 3],
        "legacyFlat4" => [0.725; 3],
        "legacyNormal1" => [1.186; 3],
        "legacyNormal2" => [0.461; 3],
        "legacyNormal3" => [0.5; 3],
        "legacyNormal4" => [0.461; 3],
        "legacyHarsh1" => [1.0635; 3],
        "legacyHarsh2" => [0.211; 3],
        "legacyHarsh3" => [0.2573; 3],
        "legacyHarsh4" => [0.211; 3],
        "threePt" => [1.039; 3],
        "balanced" => [0.9505; 3],
        "soft" => [0.9667; 3],
        "harsh" => [0.836; 3],
        "flood" => [0.8578; 3],
        "contrasting" => [1.0; 3],
        "morning" => [0.875, 0.85, 0.764],
        "sunrise" => [0.8417, 0.789, 0.664],
        "sunset" => [0.8578, 0.6938, 0.539],
        "chilly" => [1.0, 0.9927, 1.0463],
        "freezing" => [0.6713, 0.75, 0.875],
        "flat" => [1.0; 3],
        "twoPt" => [0.9828; 3],
        "glow" => [1.0; 3],
        "brightRoom" => [1.0; 3],
        _ => return None,
    })
}

/// The rig direction (`dir`) turns the lights about the view axis.
fn dir_turn(d: &str) -> f64 {
    match d {
        "tr" => 45.0,
        "r" => 90.0,
        "br" => 135.0,
        "b" => 180.0,
        "bl" => 225.0,
        "l" => 270.0,
        "tl" => 315.0,
        _ => 0.0,
    }
}

impl Lighting {
    /// The lighting of 3-D XML kept from the file; the three-point rig and warm matte material
    /// when unset.
    pub fn from_raw(raw: &str) -> Lighting {
        let surface = SurfaceLight::read(raw);
        let rig_name = surface.rig.as_deref().unwrap_or("threePt");
        let (lamps, ambient, tint) = rig(rig_name);
        let material = Material::preset(surface.material.as_deref(), rig_name);
        let matte = surface.material.as_deref() == Some("matte");
        let calibrated = surface
            .rig
            .as_deref()
            .and_then(measured_rig_gain)
            .filter(|_| !material.preserve_gain && (matte || rig_name != "threePt"));
        let unrotated = ambient
            + 0.731
                * lamps
                    .iter()
                    .map(|&(_, el, strength)| el.to_radians().sin().max(0.0) * strength)
                    .sum::<f64>();
        let (gain, tint) = calibrated.map_or((1.0, tint), |rgb| {
            let peak = rgb.into_iter().fold(0.0, f64::max);
            (peak / unrotated, rgb.map(|channel| channel / peak))
        });
        let rotation = surface.rotation.unwrap_or_else(|| RigRotation {
            rev: dir_turn(surface.direction.as_deref().unwrap_or("t")),
            ..RigRotation::default()
        });
        Lighting {
            lights: lamps
                .iter()
                .map(|&(az, el, strength)| Lamp::new(rotation.direction(az, el), strength))
                .collect(),
            ambient: ambient * material.ambient * gain,
            diffuse: 0.731 * material.diffuse * gain,
            lift: if matte && calibrated.is_some() {
                0.0
            } else {
                material.lift
            },
            tint,
            specular: material.reflectance,
            shininess: material.gloss,
            flat: rig_name == "flat" || material.flat,
        }
    }

    pub(super) fn bevel_response(raw: &str) -> Option<SurfaceResponse> {
        let surface = SurfaceLight::read(raw);
        matches!(
            surface.material.as_deref(),
            Some("legacyPlastic" | "legacyMetal")
        )
        .then(|| Self::surface_response(&surface))
        .flatten()
    }

    fn surface_response(surface: &SurfaceLight) -> Option<SurfaceResponse> {
        let rig = surface.rig.as_deref()?;
        let material = surface.material.as_deref()?;
        let camera = surface
            .camera
            .as_ref()
            .and_then(|camera| camera.preset.as_deref());
        if !(camera == Some("orthographicFront") || (rig == "threePt" && material == "warmMatte"))
            || surface.direction.as_deref().unwrap_or("t") != "t"
            || (surface.rotation.is_some() && material == "warmMatte")
        {
            return None;
        }
        let response = smooth::response(rig, material)?;
        let camera = surface.camera.as_ref().and_then(crate::camera::from_scene);
        let basis = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]].map(|normal| {
            let normal = camera.map_or(normal, |camera| {
                crate::camera::rotate(&crate::camera::Camera { rev: 0.0, ..camera }, normal)
            });
            surface
                .rotation
                .map_or(normal, |rotation| rotation.to_rig(normal))
        });
        // Blend the camera-space lobe and the lamp response when the rig
        // turns away from the measured orientation. This damps the peak
        // overshoot on both colors of the native non-axial rotation probes.
        let weight = if surface
            .rotation
            .is_some_and(|rotation| !rotation.is_identity())
        {
            0.65
        } else {
            1.0
        };
        let highlight_attenuation = surface
            .rotation
            .map_or(0.0, RigRotation::highlight_attenuation);
        Some(SurfaceResponse {
            basis,
            response,
            weight,
            highlight_attenuation,
        })
    }

    pub(super) fn smooth_face(&self, color: Rgba, raw: &str) -> Rgba {
        let surface = SurfaceLight::read(raw);
        if surface.scene {
            if surface.material.as_deref() == Some("legacyMatte")
                && let Some(gain) = surface.rig.as_deref().and_then(measured_rig_gain)
            {
                return face_channels(color, gain, 0.0);
            }
            if let Some(response) = Self::surface_response(&surface) {
                return response.shade(self, color, [0.0, 0.0, 1.0]);
            }
        }
        self.shade(color, [0.0, 0.0, 1.0])
    }

    /// The diffuse brightness factor for unit normal `n` (the three-point matte rig: 0.453 +
    /// 0.731 · max(0, n · L)).
    pub fn factor(&self, n: [f64; 3]) -> f64 {
        if self.flat {
            return 1.0;
        }
        self.ambient + self.diffuse * self.lights.iter().map(|lamp| lamp.diffuse(n)).sum::<f64>()
    }

    /// The specular highlight (0–1) for unit normal `n`, seen from the front.
    pub fn highlight(&self, n: [f64; 3]) -> f64 {
        if self.flat || self.specular <= 0.0 {
            return 0.0;
        }
        self.lights
            .iter()
            .map(|lamp| lamp.highlight(n, self.shininess))
            .sum::<f64>()
            * self.specular
    }

    /// Colour `c` lit on a surface with unit normal `n`.
    pub fn shade(&self, c: Rgba, n: [f64; 3]) -> Rgba {
        if self.flat {
            return c;
        }
        let f = self.factor(n);
        let hi = self.highlight(n) * 255.0;
        let ch = |v: u8, t: f64| {
            (f64::from(v) * f * t + self.lift + hi)
                .round()
                .clamp(0.0, 255.0) as u8
        };
        Rgba::rgba(
            ch(c.r, self.tint[0]),
            ch(c.g, self.tint[1]),
            ch(c.b, self.tint[2]),
            c.a,
        )
    }
}

fn face_channels(color: Rgba, gain: [f64; 3], lift: f64) -> Rgba {
    let channel = |v: u8, g: f64| (f64::from(v) * g + lift).round().clamp(0.0, 255.0) as u8;
    Rgba::rgba(
        channel(color.r, gain[0]),
        channel(color.g, gain[1]),
        channel(color.b, gain[2]),
        color.a,
    )
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "Test assertions"
)]
mod tests {
    use super::*;

    #[test]
    fn peak_attenuation_requires_both_tilt_and_a_reverse_roll() {
        let tilt = RigRotation {
            lat: -20.0,
            lon: 10.0,
            rev: 0.0,
        };
        assert_eq!(tilt.highlight_attenuation(), 0.0);
        let roll_only = RigRotation {
            rev: 180.0,
            ..Default::default()
        };
        assert_eq!(roll_only.highlight_attenuation(), 0.0);
        let reverse_roll = RigRotation { rev: 180.0, ..tilt };
        assert!(reverse_roll.highlight_attenuation() > 0.6);
    }

    #[test]
    fn classical_highlights_follow_the_light_rig_on_an_oblique_face() {
        let make = |rot: &str| {
            format!(
                r#"<a:scene3d><a:camera prst="orthographicFront"><a:rot lat="1080000" lon="20160000" rev="0"/></a:camera>
                <a:lightRig rig="legacyFlat2" dir="t">{rot}</a:lightRig></a:scene3d><a:sp3d prstMaterial="legacyPlastic"/>"#
            )
        };
        let fixed = make("");
        let identity = make(r#"<a:rot lat="0" lon="0" rev="0"/>"#);
        let rotated = make(r#"<a:rot lat="0" lon="0" rev="16200000"/>"#);
        let color = Rgba {
            r: 37,
            g: 120,
            b: 149,
            a: 255,
        };
        let face = |raw: &str| Lighting::from_raw(raw).smooth_face(color, raw);
        assert_eq!(face(&fixed), face(&identity));
        assert_ne!(face(&fixed), face(&rotated));
        let response = Lighting::bevel_response(&rotated);
        assert!(response.is_some());
        if let Some(response) = response {
            let light = Lighting::from_raw(&rotated);
            assert_eq!(
                response.shade(&light, color, [0.0, 0.0, 1.0]),
                face(&rotated)
            );
            assert_ne!(
                response.shade(&light, color, [0.6, 0.0, 0.8]),
                face(&rotated)
            );
        }
    }

    #[test]
    fn classic_materials_share_the_specular_response_and_keep_their_tints() {
        let draw = |material, color| {
            let raw = format!(
                r#"<a:scene3d><a:camera prst="orthographicFront"><a:rot lat="19200000" lon="1200000" rev="0"/></a:camera><a:lightRig rig="legacyFlat1" dir="t"/></a:scene3d><a:sp3d prstMaterial="{material}"/>"#
            );
            Lighting::from_raw(&raw).smooth_face(color, &raw)
        };
        let black = Rgba::rgb(0, 0, 0);
        assert_eq!(draw("legacyPlastic", black), draw("legacyMetal", black));
        assert!(draw("legacyMetal", black).r.abs_diff(35) <= 1);
        let color = Rgba::rgba(27, 57, 87, 211);
        let plastic = draw("legacyPlastic", color);
        let metal = draw("legacyMetal", color);
        assert!(plastic.r > metal.r);
        assert_eq!((plastic.a, metal.a), (211, 211));
    }

    #[test]
    fn warm_matte_face_highlight_follows_tilt_without_roll() {
        let source = Rgba::rgb(48, 80, 112);
        let face_at = |lat, rev| {
            let raw = format!(
                r#"<a:scene3d><a:camera prst="orthographicFront"><a:rot lat="{lat}" lon="1200000" rev="{rev}"/></a:camera><a:lightRig rig="threePt" dir="t"/></a:scene3d><a:sp3d prstMaterial="warmMatte"/>"#
            );
            Lighting::from_raw(&raw).smooth_face(source, &raw)
        };
        let toward = face_at(19_200_000, 0);
        let away = face_at(2_400_000, 0);
        assert!(toward.r > away.r + 50);
        assert_eq!(face_at(19_200_000, 3_000_000), toward);
    }

    #[test]
    fn three_point_matte_is_the_measured_formula() {
        let l = Lighting::from_raw(r#"<a:lightRig rig="threePt" dir="t"/>"#);
        let n = [0.0, 0.0, 1.0];
        let expect = 0.453 + 0.731 * 45f64.to_radians().sin();
        assert!((l.factor(n) - expect).abs() < 1e-9);
        assert_eq!(l.highlight(n), 0.0);
        let c = l.shade(Rgba::rgb(100, 100, 100), n);
        assert_eq!(c.r, (100.0 * expect + 14.7_f64).round() as u8);
    }

    #[test]
    fn light_and_material_attributes_are_scoped_to_the_drawingml_elements() {
        let fragment = r#"
            <d:scene3d xmlns:d='http://purl.oclc.org/ooxml/drawingml/main' xmlns:x='urn:extension'>
                <d:camera dir='t'><d:rot rev='9000000'/></d:camera>
                <x:lightRig rig='flat'/>
                <d:lightRig rig = 'two&#x50;t' dir='t'><d:rot lat='0' lon='0' rev='5400000'/></d:lightRig>
            </d:scene3d>
            <a:sp3d prstMaterial = 'metal'>
                <a:extLst><a:ext><a:sp3d prstMaterial='flat'/></a:ext></a:extLst>
            </a:sp3d>"#;
        let equivalent = r#"<a:scene3d><a:lightRig rig="twoPt" dir="r"/></a:scene3d><a:sp3d prstMaterial="metal"/>"#;
        assert_eq!(Lighting::from_raw(fragment), Lighting::from_raw(equivalent));
        let fake = r#"<a:scene3d><!-- rig="flat" --><a:camera prstMaterial="flat"/></a:scene3d>"#;
        assert_eq!(Lighting::from_raw(fake), Lighting::from_raw(""));
    }

    #[test]
    fn non_axial_light_rig_coordinates_tilt_the_face() {
        let sample = |lat, lon, rev| {
            Lighting::from_raw(&format!(
                r#"<a:scene3d><a:lightRig rig="threePt" dir="b"><a:rot lat="{lat}" lon="{lon}" rev="{rev}"/></a:lightRig></a:scene3d>"#
            ))
        };
        let face = [0.0, 0.0, 1.0];
        let reference = sample(0, 0, 0).factor(face);
        assert!(sample(1_800_000, 0, 0).factor(face) < reference);
        assert!(sample(19_800_000, 0, 0).factor(face) > reference);
        assert!(sample(0, 1_800_000, 0).factor(face) > sample(0, 19_800_000, 0).factor(face));
        assert_eq!(
            sample(1_800_000, 2_100_000, 0).factor(face),
            sample(1_800_000, 2_100_000, 4_200_000).factor(face)
        );
        let rotation = RigRotation {
            lat: 30.0,
            lon: 35.0,
            rev: 70.0,
        };
        let vector = rotation.direction(240.0, 45.0);
        assert!((dot(vector, vector) - 1.0).abs() < 1e-12);
    }

    #[test]
    fn classic_solid_materials_match_the_native_gray_ramp_on_the_face() {
        let face = [0.0, 0.0, 1.0];
        for (rig, means) in [
            ("threePt", [121, 153, 113]),
            ("legacyFlat1", [117, 174, 135]),
        ] {
            for (preset, expected) in ["legacyMatte", "legacyPlastic", "legacyMetal"]
                .into_iter()
                .zip(means)
            {
                let light = Lighting::from_raw(&format!(
                    r#"<a:scene3d><a:lightRig rig="{rig}" dir="t"/></a:scene3d><a:sp3d prstMaterial="{preset}"/>"#
                ));
                let color = light.shade(Rgba::rgba(80, 80, 80, 90), face);
                assert!(i32::from(color.r).abs_diff(expected) <= 1);
                assert_eq!(light.shade(Rgba::rgb(0, 0, 0), face), Rgba::rgb(0, 0, 0));
                assert_eq!(color.a, 90);
            }
        }
    }

    #[test]
    fn calibrated_rigs_apply_channel_gain_and_black_remains_black() {
        let face = [0.0, 0.0, 1.0];
        // PowerPoint matte exports for these rigs with an input gray of 80.
        for (rig, expected) in [
            ("legacyHarsh2", Rgba::rgb(17, 17, 17)),
            ("legacyFlat1", Rgba::rgb(117, 117, 117)),
            ("chilly", Rgba::rgb(80, 79, 84)),
            ("sunset", Rgba::rgb(69, 56, 43)),
            ("brightRoom", Rgba::rgb(80, 80, 80)),
        ] {
            let light = Lighting::from_raw(&format!(
                r#"<a:scene3d><a:lightRig rig="{rig}" dir="t"/></a:scene3d><a:sp3d prstMaterial="matte"/>"#
            ));
            assert_eq!(light.shade(Rgba::rgb(80, 80, 80), face), expected);
            assert_eq!(light.shade(Rgba::rgb(0, 0, 0), face), Rgba::rgb(0, 0, 0));
        }
    }

    #[test]
    fn rigs_and_materials_differ_as_named() {
        let face = [0.0, 0.0, 1.0];
        let f = |raw: &str| {
            Lighting::from_raw(&format!("<a:scene3d><a:lightRig {raw}/></a:scene3d>")).factor(face)
        };
        assert!((f(r#"rig="brightRoom""#) - 1.0).abs() < 1e-9);
        assert!(f(r#"rig="harsh""#) < f(r#"rig="soft""#) + 0.2);
        assert_eq!(
            Lighting::from_raw(r#"<a:scene3d><a:lightRig rig="flat"/></a:scene3d>"#)
                .shade(Rgba::rgb(10, 20, 30), face),
            Rgba::rgb(10, 20, 30)
        );
        // Metal shines where plastic shines less and matte not at all.
        let up_left = {
            let d = dir(240.0, 45.0);
            let h = [d[0], d[1], d[2] + 1.0];
            let l = (h[0] * h[0] + h[1] * h[1] + h[2] * h[2]).sqrt();
            [h[0] / l, h[1] / l, h[2] / l]
        };
        let hi = |m: &str| {
            Lighting::from_raw(&format!(r#"<a:sp3d prstMaterial="{m}"/>"#)).highlight(up_left)
        };
        assert!(hi("metal") > hi("plastic") && hi("plastic") > 0.0 && hi("matte") == 0.0);
        // Turning the rig to the right moves the key light: a right-facing surface gets brighter.
        let right = [0.7, 0.0, 0.7];
        assert!(
            Lighting::from_raw(r#"<a:scene3d><a:lightRig rig="threePt" dir="r"/></a:scene3d>"#)
                .factor(right)
                > Lighting::from_raw(
                    r#"<a:scene3d><a:lightRig rig="threePt" dir="t"/></a:scene3d>"#
                )
                .factor(right)
        );
        // Sunset is warm.
        let warm = Lighting::from_raw(r#"<a:scene3d><a:lightRig rig="sunset"/></a:scene3d>"#)
            .shade(Rgba::rgb(200, 200, 200), face);
        assert!(warm.r > warm.b);
    }
}
