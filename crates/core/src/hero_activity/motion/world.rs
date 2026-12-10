//! The rose, the Engram elephant and the sky around them.

use super::curves::{decay, keyframes as kf, lerp, nearest, phase};
use super::particles::{self, Kind, Particle};
use super::pose::Scene;
use super::touch::Target;
use super::xf::Xf;
use crate::hero_activity::Moment;

/// Where the rose blooms and where the elephant's head is, in scene units.
pub const ROSE_AT: (f32, f32) = (456., 146.);
pub const ELEPHANT_AT: (f32, f32) = (112., 196.);
/// The elephant group's scale in the scene.
const EG: f32 = 0.66;
/// Ear and trunk steps (degrees) the sprites are baked at.
pub const EAR_STOPS: [f32; 4] = [0., 6., 12., 18.];
pub const TRUNK_STOPS: [f32; 4] = [-16., -8., 0., 7.];
pub const PETAL_DELAYS: [f32; 6] = [0., 1.2, 2.4, 1.8, 3.6, 4.2];
pub const PETAL_DRIFT: [(f32, f32); 6] = [
    (-58., -34.),
    (56., -48.),
    (-46., 46.),
    (-30., -62.),
    (40., 30.),
    (-52., 6.),
];
pub const FRAG_DELAYS: [f32; 5] = [0., 1.2, 2.4, 0.6, 1.8];
pub const SPARK_DELAYS: [f32; 6] = [0., 0.8, 1.6, 2.4, 3.2, 4.];
pub const DUST_DELAYS: [f32; 16] = [
    0., 1.1, 2.2, 3.3, 4.4, 5.5, 6.6, 7.7, 1.7, 2.9, 0.5, 3.9, 5., 6.1, 7.1, 8.3,
];
pub const DUST_DRIFT: [f32; 16] = [
    -11., 12., -8., 10., -14., 8., 13., -10., -12., 9., -6., 7., -9., 11., -13., 5.,
];

#[derive(Debug, Clone, PartialEq)]
pub struct RosePose {
    pub glow: Xf,
    pub bloom: Xf,
    pub ring: Xf,
    pub unfurl: Xf,
    pub shimmer: f32,
    pub stemlight: f32,
    /// Offsets from each petal's own spot.
    pub petals: [Xf; 6],
}

#[derive(Debug, Clone, PartialEq)]
pub struct ElephantPose {
    /// The whole elephant (the sprites' own scale is already in the scene).
    pub hop: Xf,
    pub head: Xf,
    /// Indexes into [`EAR_STOPS`] and [`TRUNK_STOPS`].
    pub ear_l: usize,
    pub ear_r: usize,
    pub trunk: usize,
    /// How closed the eyelid is.
    pub lid: f32,
    pub halo: Xf,
    pub frags: [Xf; 5],
}

#[derive(Debug, Clone, PartialEq)]
pub struct SkyPose {
    /// Opacity of the three backgrounds.
    pub bg: [f32; 3],
    pub drift: Xf,
    pub beam: Xf,
    pub sparks: [Xf; 6],
    pub dust: [Xf; 16],
    /// How far the helpers have orbited, in turns.
    pub orbit: f32,
    pub orbiters: u8,
    /// One-shot bursts: confetti, hearts, stars.
    pub bursts: Vec<Particle>,
}

fn hovered(s: &Scene, target: Target) -> bool {
    s.touch.hover == Some(target)
}

/// How much a poke on `target` still matters, `0..1`, for `len` seconds.
fn poked(s: &Scene, target: Target, len: f32) -> f32 {
    match s.touch.poke {
        Some((t, age)) if t == target => decay(age, 0., len),
        _ => 0.,
    }
}

fn moment(s: &Scene, which: Moment, len: f32) -> Option<f32> {
    match s.moment {
        Some((m, age)) if m == which && age < len => Some(age),
        _ => None,
    }
}

pub fn rose(s: &Scene) -> RosePose {
    let t = s.clock.t;
    let level =
        s.fx.rose + 0.35 * f32::from(hovered(s, Target::Rose)) + 0.6 * poked(s, Target::Rose, 1.6);
    let pulse = |period: f32, a: [(f32, f32); 3]| {
        kf(
            phase(t, period, 0.),
            &[(0., a[0].0), (50., a[1].0), (100., a[2].0)],
        ) + 0. * a[0].1
    };
    let halo = pulse(3., [(0.45, 0.9), (1., 1.12), (0.45, 0.9)]);
    let halo_s = pulse(3., [(0.9, 0.), (1.12, 0.), (0.9, 0.)]);
    let breath = pulse(4.5, [(0.95, 0.), (1., 0.), (0.95, 0.)]);
    let breath_s = pulse(4.5, [(1., 0.), (1.05, 0.), (1., 0.)]);
    let ring = phase(t, 5., 0.);
    let unfurl = pulse(9., [(0.18, 0.), (0.62, 0.), (0.18, 0.)]);
    let unfurl_s = pulse(9., [(0.95, 0.), (1.07, 0.), (0.95, 0.)]);
    let petal_amp = 0.35 + 0.65 * level.min(1.);
    let petals = std::array::from_fn(|i| {
        let k = phase(t, 3., PETAL_DELAYS[i]);
        let a = kf(k, &[(0., 0.), (14., 1.), (100., 0.)]) * petal_amp;
        let (x, y) = PETAL_DRIFT[i];
        Xf::new(x * k, y * k, lerp(0.45, 1.35, k), lerp(0.45, 1.35, k), a)
    });
    RosePose {
        glow: Xf::grow(
            halo_s * (0.9 + 0.2 * level.min(1.5)),
            (halo * level).min(1.),
        ),
        bloom: Xf::grow(breath_s, breath),
        ring: Xf::grow(
            lerp(0.88, 1.45, ring),
            kf(ring, &[(0., 0.55), (70., 0.12), (100., 0.)]) * level.min(1.),
        ),
        unfurl: Xf::grow(unfurl_s, unfurl),
        shimmer: kf(
            phase(t, 5., 0.),
            &[(0., 0.12), (40., 0.9), (70., 0.3), (100., 0.12)],
        ) * level.min(1.),
        stemlight: kf(phase(t, 4.5, 0.), &[(0., 0.), (50., 1.), (100., 0.)]) * level.min(1.),
        petals,
    }
}

pub fn elephant(s: &Scene) -> ElephantPose {
    let (t, fx) = (s.clock.t, s.fx);
    let memory = fx
        .memory
        .max(moment(s, Moment::Memory, 3.2).map_or(0., |a| decay(a, 0., 3.2)));
    let poke = poked(s, Target::Elephant, 1.6);
    let hover = f32::from(hovered(s, Target::Elephant));
    let h = phase(t, 4.5, 0.);
    let amp = 0.55 + 0.45 * fx.energy;
    let hop_y = kf(
        h,
        &[
            (0., 0.),
            (16., -10.),
            (34., -2.),
            (42., 1.8),
            (52., 0.),
            (72., -4.5),
            (88., 0.),
            (100., 0.),
        ],
    );
    let hop_sx = kf(
        h,
        &[
            (0., 1.),
            (16., 0.97),
            (34., 1.),
            (42., 1.06),
            (52., 1.),
            (72., 0.99),
            (100., 1.),
        ],
    );
    let hop_sy = kf(
        h,
        &[
            (0., 1.),
            (16., 1.05),
            (34., 1.),
            (42., 0.94),
            (52., 1.),
            (72., 1.02),
            (100., 1.),
        ],
    );
    let bounce = match s.touch.poke {
        Some((Target::Elephant, age)) => (age * 7.).sin().abs() * 16. * decay(age, 0., 1.6),
        _ => 0.,
    };
    let hop = Xf::new(0., (hop_y * amp - bounce) * EG, hop_sx, hop_sy, 1.);
    let head_deg = kf(
        phase(t, 6., 0.),
        &[(0., 0.), (30., 8.), (52., 3.), (74., 9.), (100., 0.)],
    );
    let flap = (hover * 0.5 + poke).min(1.) * (t * 9.).sin().abs() * 18.;
    let ear_l = kf(
        phase(t, 3., 0.),
        &[(0., 0.), (34., 18.), (62., 6.), (80., 15.), (100., 0.)],
    )
    .max(flap);
    let ear_r = kf(
        phase(t, 3., 0.),
        &[(0., 0.), (34., 16.), (62., 5.), (80., 13.), (100., 0.)],
    )
    .max(flap);
    let trunk = kf(
        phase(t, 3., 0.),
        &[(0., 0.), (34., -16.), (58., 7.), (78., -9.), (100., 0.)],
    ) + 0.5
        * kf(
            phase(t, 2.6, 0.),
            &[(0., 0.), (40., 14.), (64., -10.), (100., 0.)],
        );
    let trunk = if poke > 0. { -16. } else { trunk };
    let blink = kf(
        phase(t, 5., 0.),
        &[
            (0., 0.),
            (62., 0.),
            (66., 1.),
            (72., 1.),
            (78., 0.),
            (100., 0.),
        ],
    );
    let glow = (memory + 0.35 * hover + 0.5 * poke).min(1.4);
    let halo_k = phase(t, 3., 0.);
    let halo = kf(halo_k, &[(0., 0.38), (50., 1.), (100., 0.38)]);
    let halo_s = kf(halo_k, &[(0., 0.86), (50., 1.16), (100., 0.86)]);
    let frags = std::array::from_fn(|i| {
        let k = phase(t, 3., FRAG_DELAYS[i]);
        let a =
            kf(k, &[(0., 0.), (18., 1.), (70., 0.7), (100., 0.)]) * (0.25 + 0.75 * glow.min(1.));
        Xf::new(0., -40. * k * EG, lerp(0.4, 1.3, k), lerp(0.4, 1.3, k), a)
    });
    ElephantPose {
        hop,
        head: Xf::at((head_deg.to_radians().sin() * 10. * EG).round(), 0.),
        ear_l: nearest(ear_l, &EAR_STOPS),
        ear_r: nearest(ear_r, &EAR_STOPS),
        trunk: nearest(trunk, &TRUNK_STOPS),
        lid: blink,
        halo: Xf::grow(
            halo_s * (1. + 0.35 * glow),
            (halo * (0.6 + 0.6 * glow)).min(1.),
        ),
        frags,
    }
}

pub fn sky(s: &Scene) -> SkyPose {
    let (t, fx) = (s.clock.t, s.fx);
    let cycle = phase(t, 27., 0.);
    let bg = [
        kf(
            cycle,
            &[(0., 1.), (29., 1.), (33.4, 0.), (95.9, 0.), (100., 1.)],
        ),
        kf(
            cycle,
            &[
                (0., 0.),
                (29., 0.),
                (33.4, 1.),
                (62.3, 1.),
                (66.7, 0.),
                (100., 0.),
            ],
        ),
        kf(
            cycle,
            &[(0., 0.), (62.3, 0.), (66.7, 1.), (95.9, 1.), (100., 0.)],
        ),
    ];
    let d = phase(t, 9., 0.);
    let drift = Xf::new(
        kf(d, &[(0., 0.), (50., -9.), (100., 0.)]),
        kf(d, &[(0., 0.), (50., 5.), (100., 0.)]),
        kf(d, &[(0., 1.05), (50., 1.09), (100., 1.05)]),
        kf(d, &[(0., 1.05), (50., 1.09), (100., 1.05)]),
        1.,
    );
    let b = phase(t, 7., 0.);
    let beam = Xf::new(
        kf(b, &[(0., -160.), (100., 520.)]) + 160.,
        0.,
        1.,
        1.,
        kf(
            b,
            &[(0., 0.), (12., 0.5), (50., 0.32), (88., 0.55), (100., 0.)],
        ) * (0.5 + 0.5 * fx.energy.max(0.3)),
    );
    let sparks = std::array::from_fn(|i| {
        let k = phase(t, 2.5, SPARK_DELAYS[i]);
        let v = kf(k, &[(0., 0.), (50., 1.), (100., 0.)]);
        Xf::grow(lerp(0.45, 1.4, v), lerp(0.15, 1., v))
    });
    let dust = std::array::from_fn(|i| {
        let k = phase(t, 9., DUST_DELAYS[i]);
        let a = kf(k, &[(0., 0.), (12., 0.95), (80., 0.6), (100., 0.)]);
        Xf::new(
            DUST_DRIFT[i] * k,
            -150. * k,
            lerp(0.6, 1.45, k),
            lerp(0.6, 1.45, k),
            a,
        )
    });
    let mut bursts = Vec::new();
    if let Some(age) = moment(s, Moment::Commit, 2.6) {
        bursts.extend(particles::confetti(600., 36, age / 2.6));
    }
    if let Some(age) = moment(s, Moment::Memory, 3.2) {
        bursts.extend(particles::hearts(
            ELEPHANT_AT.0,
            ELEPHANT_AT.1 - 6.,
            7,
            age / 3.2,
        ));
    }
    if let Some(age) = moment(s, Moment::Done, 2.8) {
        bursts.extend(particles::burst(Kind::Star, 300., 70., 90., 12, age / 2.8));
    }
    if let Some((target, age)) = s.touch.poke {
        let k = age / 1.6;
        match target {
            Target::Rose => bursts.extend(particles::burst(
                Kind::Star,
                ROSE_AT.0,
                ROSE_AT.1,
                80.,
                16,
                k,
            )),
            Target::Elephant => {
                bursts.extend(particles::hearts(ELEPHANT_AT.0, ELEPHANT_AT.1 - 6., 6, k))
            }
            Target::Alan | Target::Monitor => {}
        }
    }
    SkyPose {
        bg,
        drift,
        beam,
        sparks,
        dust,
        orbit: phase(t, 8.5, 0.),
        orbiters: fx.orbiters,
        bursts,
    }
}

#[cfg(test)]
mod tests;
