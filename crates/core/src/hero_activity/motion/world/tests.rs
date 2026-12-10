use super::*;
use crate::hero_activity::motion::effects::Effects;
use crate::hero_activity::motion::pose::Clock;
use crate::hero_activity::motion::touch::Touch;

fn scene<'a>(
    t: f32,
    fx: &'a Effects,
    touch: &'a Touch,
    moment: Option<(Moment, f32)>,
) -> Scene<'a> {
    Scene {
        clock: Clock { t, typing: 0. },
        fx,
        touch,
        moment,
        still: false,
    }
}

#[test]
fn the_three_backgrounds_always_add_up_to_a_picture() {
    let fx = Effects::STILL;
    for i in 0..270 {
        let s = sky(&scene(i as f32 / 10., &fx, &Touch::NONE, None));
        assert!(s.bg.iter().sum::<f32>() >= 0.99, "dark at {i}: {:?}", s.bg);
    }
}

#[test]
fn the_elephant_glows_with_memory_and_hearts_rise() {
    let quiet = elephant(&scene(1.5, &Effects::STILL, &Touch::NONE, None));
    let saving = Effects {
        memory: 1.,
        ..Effects::STILL
    };
    let lit = elephant(&scene(1.5, &saving, &Touch::NONE, None));
    assert!(lit.halo.a > quiet.halo.a && lit.frags[0].a >= quiet.frags[0].a);
    let hearts = sky(&scene(
        1.,
        &Effects::STILL,
        &Touch::NONE,
        Some((Moment::Memory, 1.)),
    ));
    assert!(hearts.bursts.iter().any(|p| p.kind == Kind::Heart));
    assert!(
        sky(&scene(
            1.,
            &Effects::STILL,
            &Touch::NONE,
            Some((Moment::Memory, 4.))
        ))
        .bursts
        .is_empty()
    );
}

#[test]
fn a_commit_throws_confetti_and_a_finish_throws_stars() {
    let fx = Effects::STILL;
    let commit = sky(&scene(0., &fx, &Touch::NONE, Some((Moment::Commit, 0.5))));
    assert!(
        commit
            .bursts
            .iter()
            .any(|p| matches!(p.kind, Kind::Confetti(_)))
    );
    let done = sky(&scene(0., &fx, &Touch::NONE, Some((Moment::Done, 0.5))));
    assert!(done.bursts.iter().any(|p| p.kind == Kind::Star));
}

#[test]
fn clicks_react_on_their_own_part() {
    let fx = Effects::STILL;
    let on = |target| Touch {
        poke: Some((target, 0.3)),
        ..Touch::NONE
    };
    assert!(
        !sky(&scene(0., &fx, &on(Target::Rose), None))
            .bursts
            .is_empty()
    );
    assert!(
        sky(&scene(0., &fx, &on(Target::Rose), None))
            .bursts
            .iter()
            .all(|p| p.kind == Kind::Star)
    );
    assert!(
        sky(&scene(0., &fx, &on(Target::Elephant), None))
            .bursts
            .iter()
            .all(|p| p.kind == Kind::Heart)
    );
    assert!(
        sky(&scene(0., &fx, &on(Target::Alan), None))
            .bursts
            .is_empty()
    );
    let jump = elephant(&scene(0.5, &fx, &on(Target::Elephant), None));
    assert!(jump.hop.dy < -3. && jump.trunk == 0 && jump.ear_l == 3);
}

#[test]
fn the_rose_glows_brighter_when_it_is_busy_or_touched() {
    let calm = rose(&scene(1.5, &Effects::STILL, &Touch::NONE, None));
    let busy = rose(&scene(
        1.5,
        &Effects {
            rose: 1.,
            ..Effects::STILL
        },
        &Touch::NONE,
        None,
    ));
    assert!(busy.glow.a > calm.glow.a);
    let hover = Touch {
        hover: Some(Target::Rose),
        ..Touch::NONE
    };
    assert!(rose(&scene(1.5, &Effects::STILL, &hover, None)).glow.a > calm.glow.a);
}

#[test]
fn helpers_orbit_only_when_delegating() {
    let delegating = Effects {
        orbiters: 3,
        ..Effects::STILL
    };
    assert_eq!(sky(&scene(1., &delegating, &Touch::NONE, None)).orbiters, 3);
    assert_eq!(
        sky(&scene(1., &Effects::STILL, &Touch::NONE, None)).orbiters,
        0
    );
}
