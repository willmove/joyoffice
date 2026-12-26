use super::show::*;
use crate::Cancellation;
use joydeck_model::Animation;
use std::sync::Arc;

#[test]
fn pause_and_large_tick_sample_real_entrance_pixels() {
    let mut session = joydeck_engine::Session::new(
        joydeck_model::Presentation::default(),
        Default::default(),
        true,
    );
    session
        .execute(joydeck_engine::Command::InsertRect {
            x: 100.,
            y: 100.,
            width: 120.,
            height: 80.,
        })
        .unwrap();
    let mut model = (*session.snapshot().model).clone();
    let id = model.slides[0].shapes.last().unwrap().id;
    Arc::make_mut(&mut model.slides[0])
        .animations
        .push(Animation {
            shape: id,
            duration_ms: 1000,
            ..Default::default()
        });
    let model = Arc::new(model);
    let mut p = Player::new(model.clone(), None, None).unwrap();
    let cancel = Cancellation::default();
    let before = p.frame(0.25, &cancel).unwrap();
    p.navigate("next", None).unwrap();
    p.advance(0.5).unwrap();
    let middle = p.frame(0.25, &cancel).unwrap();
    assert_ne!(before.pixels, middle.pixels);
    let elapsed = p.elapsed;
    p.navigate("pause", None).unwrap();
    p.advance(2.).unwrap();
    assert_eq!(p.elapsed, elapsed);
    p.navigate("pause", None).unwrap();
    p.advance(5.).unwrap();
    assert_eq!(p.state.step, 1);
    let after = p.frame(0.25, &cancel).unwrap();
    assert_ne!(middle.pixels, after.pixels);
    p.navigate("black", None).unwrap();
    let blank = p.frame(0.1, &cancel).unwrap();
    assert!(
        blank
            .pixels
            .as_chunks::<4>()
            .0
            .iter()
            .all(|p| *p == [0, 0, 0, 255])
    );
    assert!(p.advance(f64::NAN).is_err());
    assert_eq!(model.slides[0].animations[0].shape, id);
}

#[test]
fn explicit_custom_show_reports_actual_order_and_skips_hidden_page() {
    let mut session = joydeck_engine::Session::new(
        joydeck_model::Presentation::default(),
        Default::default(),
        true,
    );
    session.execute(joydeck_engine::Command::NewSlide).unwrap();
    session.execute(joydeck_engine::Command::NewSlide).unwrap();
    let mut model = (*session.snapshot().model).clone();
    Arc::make_mut(&mut model.slides[1]).hidden = true;
    model.custom_shows.push(joydeck_model::CustomShow {
        name: "reverse".into(),
        slides: vec![model.slides[2].id, model.slides[1].id, model.slides[0].id],
    });
    let mut player = Player::new(Arc::new(model), None, Some("reverse")).unwrap();
    assert_eq!(player.status()["order"], serde_json::json!([3, 1]));
    assert_eq!(player.state.slide, 2);
    player.navigate("next", None).unwrap();
    assert_eq!(player.state.slide, 0);
}

#[test]
fn viewport_targets_use_physical_pixels_and_keep_the_existing_allocation_budget() {
    use crate::show_render::RenderTarget;
    for (dpi, width, height) in [
        (1., 960, 540),
        (1.5, 1440, 810),
        (2., 1920, 1080),
        (4., 3840, 2160),
    ] {
        let target = RenderTarget::fit((960., 540.), (960., 540.), dpi).unwrap();
        assert_eq!((target.width, target.height), (width, height));
    }
    assert_eq!(
        RenderTarget::fit((960., 540.), (1920., 1080.), 1.).unwrap(),
        RenderTarget::fit((960., 540.), (960., 540.), 2.).unwrap()
    );
    for slide in [(960., 540.), (4096., 1.), (1., 4096.), (4096., 4096.)] {
        let target = RenderTarget::fit(slide, (16384., 16384.), 4.).unwrap();
        assert!(target.width <= 8192 && target.height <= 8192);
        assert!(u64::from(target.width) * u64::from(target.height) <= 16_000_000);
        assert!(target.scale() <= 8.);
    }
    for bad in [0., -1., f64::NAN, f64::INFINITY] {
        assert!(RenderTarget::fit((960., 540.), (1920., 1080.), bad).is_err());
        assert!(RenderTarget::fit((bad, 540.), (1920., 1080.), 1.).is_err());
        assert!(RenderTarget::fit((960., 540.), (bad, 1080.), 1.).is_err());
    }
    assert!(RenderTarget::new(4096., 4096., 1.).is_err());
    assert!(RenderTarget::new(960., 540., f64::NAN).is_err());
}

#[test]
fn high_dpi_small_slides_render_above_four_times_and_cache_invalidation_keeps_pixels() {
    use crate::show_render::{RasterCache, RenderTarget};
    let mut model = joydeck_model::Presentation {
        slide_size: joydeck_geom::Size::new(720., 405.),
        ..Default::default()
    };
    Arc::make_mut(&mut model.slides[0]).shapes.clear();
    let mut player = Player::new(Arc::new(model), None, None).unwrap();
    let cancel = Cancellation::default();
    let mut cache = RasterCache::default();
    let target = RenderTarget::fit((720., 405.), (1920., 1080.), 2.).unwrap();
    assert!(target.scale() > 4.);
    let mut first = cache.render(&player, target, true, &cancel).unwrap();
    assert_eq!((first.width, first.height), (3840, 2160));
    first.pixels[0] = 17; // A media overlay must not contaminate the retained page raster.
    player.advance(0.5).unwrap();
    let second = cache.render(&player, target, true, &cancel).unwrap();
    assert_ne!(second.pixels[0], 17);
    assert_eq!((cache.renders, cache.hits), (1, 1));
    let low = RenderTarget::fit((720., 405.), (960., 540.), 1.).unwrap();
    let resized = cache.render(&player, low, true, &cancel).unwrap();
    assert_eq!((resized.width, resized.height), (960, 540));
    player.navigate("black", None).unwrap();
    let black = cache.render(&player, low, true, &cancel).unwrap();
    assert!(
        black
            .pixels
            .as_chunks::<4>()
            .0
            .iter()
            .all(|p| *p == [0, 0, 0, 255])
    );
    assert_eq!(cache.renders, 3);
    cancel.cancel();
    assert!(cache.render(&player, low, true, &cancel).is_err());
}

#[test]
fn animation_and_transition_frames_bypass_static_media_cache() {
    use crate::show_render::{RasterCache, RenderTarget};
    let mut session = joydeck_engine::Session::new(
        joydeck_model::Presentation::default(),
        Default::default(),
        true,
    );
    session
        .execute(joydeck_engine::Command::InsertRect {
            x: 100.,
            y: 100.,
            width: 120.,
            height: 80.,
        })
        .unwrap();
    let mut model = (*session.snapshot().model).clone();
    let slide = Arc::make_mut(&mut model.slides[0]);
    let id = slide.shapes.last().unwrap().id;
    slide.animations.push(Animation {
        shape: id,
        duration_ms: 1000,
        ..Default::default()
    });
    let mut player = Player::new(Arc::new(model), None, None).unwrap();
    let target = RenderTarget::new(960., 540., 0.25).unwrap();
    let cancel = Cancellation::default();
    let mut cache = RasterCache::default();
    player.navigate("next", None).unwrap();
    let start = cache.render(&player, target, true, &cancel).unwrap();
    player.advance(0.5).unwrap();
    let middle = cache.render(&player, target, true, &cancel).unwrap();
    assert_ne!(start.pixels, middle.pixels);
    assert_eq!(
        middle.pixels,
        player.frame(target.scale(), &cancel).unwrap().pixels
    );
    assert_eq!((cache.renders, cache.hits), (2, 0));
    let mut model = (*player.model).clone();
    let slide = Arc::make_mut(&mut model.slides[0]);
    slide.animations.clear();
    slide.transition = Some(joydeck_model::Transition {
        kind: "fade".into(),
        duration_ms: 1000,
        ..Default::default()
    });
    let mut transition = Player::new(Arc::new(model), None, None).unwrap();
    let start = cache.render(&transition, target, true, &cancel).unwrap();
    transition.advance(0.5).unwrap();
    let middle = cache.render(&transition, target, true, &cancel).unwrap();
    assert_ne!(start.pixels, middle.pixels);
    assert_eq!(
        middle.pixels,
        transition.frame(target.scale(), &cancel).unwrap().pixels
    );
    assert_eq!((cache.renders, cache.hits), (4, 0));
}

#[test]
fn automatic_hold_begins_after_transition_and_final_animation() {
    use joydeck_model::{AnimStart, Transition};

    let mut model = joydeck_model::Presentation::default();
    let slide = Arc::make_mut(&mut model.slides[0]);
    let id = slide.shapes[0].id;
    slide.transition = Some(Transition {
        kind: "fade".into(),
        duration_ms: 1600,
        advance_after_ms: Some(767),
        ..Default::default()
    });
    slide.animations.push(Animation {
        shape: id,
        start: AnimStart::AfterPrevious,
        duration_ms: 600,
        ..Default::default()
    });
    let mut p = Player::new(Arc::new(model), None, None).unwrap();
    p.advance(0.8).unwrap();
    assert!(!p.state.ended && p.state.playing);
    p.navigate("pause", None).unwrap();
    p.advance(5.).unwrap();
    p.navigate("pause", None).unwrap();
    p.advance(1.9).unwrap();
    assert_eq!(p.state.step, 1);
    assert!(!p.state.ended);
    p.advance(0.266).unwrap();
    assert!(!p.state.ended);
    p.advance(0.002).unwrap();
    assert!(p.state.ended);
}

fn timed_slides(count: usize, hold_ms: u32) -> joydeck_model::Presentation {
    let mut model = joydeck_model::Presentation::default();
    let template = model.slides[0].as_ref().clone();
    model.slides = (0..count)
        .map(|i| {
            let mut slide = template.clone();
            slide.id = joydeck_model::SlideId(100 + i as u32);
            slide.transition = Some(joydeck_model::Transition {
                kind: "none".into(),
                advance_after_ms: Some(hold_ms),
                ..Default::default()
            });
            Arc::new(slide)
        })
        .collect();
    model
}

#[test]
fn long_tick_matches_substeps_and_stops_at_end() -> Result<(), String> {
    let model = Arc::new(timed_slides(4, 2000));
    for (n, dt) in [(1, 4.5), (6, 0.75), (9, 0.5), (270, 1. / 60.)] {
        let mut p = Player::new(model.clone(), None, None)?;
        for _ in 0..n {
            p.advance(dt)?;
        }
        assert_eq!((p.previous, p.state.slide), (Some(1), 2));
        assert!((p.slide_elapsed - 0.5).abs() < 1e-9);
        p.navigate("pause", None)?;
        p.advance(20.)?;
        assert!((p.total - 4.5).abs() < 1e-9);
        p.navigate("pause", None)?;
        p.advance(4.)?;
        assert!(p.state.ended && p.state.slide == 3);
        assert!((p.total - 8.).abs() < 1e-9);
        assert!((p.slide_elapsed - 2.).abs() < 1e-9);
    }
    Ok(())
}

#[test]
fn long_tick_observes_transitions_animation_steps_and_disabled_timings() -> Result<(), String> {
    let mut model = timed_slides(3, 500);
    let middle = Arc::make_mut(&mut model.slides[1]);
    let transition = middle.transition.as_mut().ok_or("missing transition")?;
    transition.kind = "fade".into();
    transition.duration_ms = 750;
    for start in [joydeck_model::AnimStart::AfterPrevious, Default::default()] {
        middle.animations.push(Animation {
            shape: middle.shapes[0].id,
            start,
            duration_ms: 250,
            ..Default::default()
        });
    }
    let mut p = Player::new(Arc::new(model.clone()), None, None)?;
    p.advance(2.125)?;
    assert_eq!((p.state.slide, p.state.step, p.elapsed), (1, 1, 0.125));
    assert!(p.state.playing);
    p.advance(0.75)?;
    assert_eq!((p.state.slide, p.slide_elapsed), (2, 0.125));
    model.show.use_timings = false;
    let mut p = Player::new(Arc::new(model), None, None)?;
    p.advance(10.)?;
    assert_eq!((p.state.slide, p.slide_elapsed), (0, 10.));
    Ok(())
}

#[test]
fn trigger_and_main_run_in_parallel_before_automatic_hold() -> Result<(), String> {
    let mut model = timed_slides(2, 500);
    let first = Arc::make_mut(&mut model.slides[0]);
    let id = first.shapes[0].id;
    first.animations.push(Animation {
        shape: id,
        start: joydeck_model::AnimStart::AfterPrevious,
        duration_ms: 250,
        ..Default::default()
    });
    first.animations.push(Animation {
        shape: first.shapes[1].id,
        trigger: Some(id),
        duration_ms: 1000,
        ..Default::default()
    });
    let mut p = Player::new(Arc::new(model), None, None)?;
    let timeline = joydeck_anim::ShowState::timeline(&p.model, 0);
    let hit = joydeck_anim::HitShape {
        id,
        parent: None,
        is_group: false,
        link: None,
        under_pointer: true,
    };
    p.state
        .click(&p.model, &timeline, &[hit], &|_| true, 0., None);
    assert!(p.state.trigger_playing());
    p.advance(0.375)?;
    p.navigate("pause", None)?;
    p.advance(3.)?;
    p.navigate("pause", None)?;
    p.advance(1.25)?;
    assert_eq!((p.state.slide, p.slide_elapsed, p.total), (1, 0.125, 1.625));
    Ok(())
}

#[test]
fn loop_skips_hidden_slides_and_zero_duration_cycle_is_bounded() -> Result<(), String> {
    let mut model = timed_slides(3, 500);
    model.show.loop_until_esc = true;
    Arc::make_mut(&mut model.slides[1]).hidden = true;
    let mut p = Player::new(Arc::new(model), None, None)?;
    p.advance(3.75)?;
    assert_eq!(
        (p.previous, p.state.slide, p.slide_elapsed),
        (Some(0), 2, 0.25)
    );
    let mut model = timed_slides(2, 0);
    model.show.loop_until_esc = true;
    let mut p = Player::new(Arc::new(model), None, None)?;
    assert!(
        p.advance(1.)
            .is_err_and(|message| message.contains("zero-duration"))
    );
    assert!(p.paused);
    Ok(())
}
