//! Integration tests for Phase C:
//! 1. Design tab built-in theme & variant application + PPTX preserving round-trip
//! 2. Expanded shape preset catalog (insert, switch, open-shape stroke, PPTX round-trip)
//! 3. Presenter View slide preview rendering
//! 4. Native / FFmpeg embedded video/audio inspection, playback, seek & slideshow compositing
#![allow(clippy::unwrap_used, clippy::expect_used)]

use joydeck_engine::{Command, ContentAction, Origin, Session};
use joydeck_model::{Fill, Geom, Presentation, SchemeSlot, ShapeId, SlideId};
use joydeck_shell::{
    Cancellation,
    playback::{Player as MediaPlayer, inspect},
    show::Player as ShowPlayer,
    show_media::{Control, Media},
};
use serde_json::json;
use std::{collections::BTreeMap, path::PathBuf, sync::Arc, time::Duration};

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf()
}

fn origins_for(p: &Presentation) -> BTreeMap<SlideId, Origin> {
    p.slides
        .iter()
        .map(|s| {
            let shapes = s.shapes.iter().map(|sh| (sh.id, sh.id)).collect();
            (
                s.id,
                Origin {
                    slide: s.id,
                    shapes,
                },
            )
        })
        .collect()
}

fn slide_bindings(p: &Presentation) -> Vec<joydeck_pptx::SlideBinding> {
    p.slides
        .iter()
        .map(|s| {
            let shapes: BTreeMap<ShapeId, ShapeId> =
                s.shapes.iter().map(|sh| (sh.id, sh.id)).collect();
            joydeck_pptx::SlideBinding {
                slide: s.id,
                source: s.id,
                shapes,
            }
        })
        .collect()
}

#[test]
fn apply_theme_and_variant_preserve_round_trip() {
    let fixture = repo_root().join("tests/fixtures/joydeck/r4-r5/independent-complex.pptx");
    let original_bytes = std::fs::read(&fixture).unwrap();
    let imported = joydeck_pptx::import(&original_bytes).unwrap();
    let mut session = Session::new(imported.clone(), origins_for(&imported), true);

    let orig_name = session.model().masters[0].theme.name.clone();
    assert_eq!(joydeck_model::theme::builtin_themes().len(), 10);
    session
        .execute(Command::Content {
            action: ContentAction::ApplyTheme {
                name: "深空科技".into(),
            },
        })
        .unwrap();
    assert_eq!(session.model().masters[0].theme.name, "深空科技");
    assert_eq!(
        session.model().masters[0].theme.colors.get(SchemeSlot::Lt1),
        joydeck_model::Rgba::rgb(0x0B, 0x11, 0x20)
    );
    assert_eq!(
        session.model().masters[0].theme.colors.get(SchemeSlot::Dk1),
        joydeck_model::Rgba::rgb(0xF8, 0xFA, 0xFC)
    );

    let bindings = slide_bindings(&imported);
    let saved =
        joydeck_pptx::export_preserving(&original_bytes, &imported, session.model(), &bindings)
            .unwrap();
    let reloaded = joydeck_pptx::import(&saved).unwrap();
    assert_eq!(reloaded.masters[0].theme.name, "深空科技");
    assert_eq!(
        reloaded.masters[0].theme.colors.get(SchemeSlot::Lt1),
        joydeck_model::Rgba::rgb(0x0B, 0x11, 0x20)
    );
    assert_eq!(
        reloaded.masters[0].theme.colors.get(SchemeSlot::Accent1),
        joydeck_model::Rgba::rgb(0x38, 0xBD, 0xF8)
    );

    // Apply dark/swapped variant (index 3 swaps Lt1 <-> Dk1)
    session
        .execute(Command::Content {
            action: ContentAction::ApplyThemeVariant { index: 3 },
        })
        .unwrap();
    assert_eq!(
        session.model().masters[0].theme.colors.get(SchemeSlot::Lt1),
        joydeck_model::Rgba::rgb(0xF8, 0xFA, 0xFC)
    );
    let saved_v =
        joydeck_pptx::export_preserving(&original_bytes, &imported, session.model(), &bindings)
            .unwrap();
    let reloaded_v = joydeck_pptx::import(&saved_v).unwrap();
    assert_eq!(
        reloaded_v.masters[0].theme.colors.get(SchemeSlot::Lt1),
        joydeck_model::Rgba::rgb(0xF8, 0xFA, 0xFC)
    );

    // Undo restores previous theme and original theme cleanly
    session.execute(Command::Undo).unwrap();
    assert_eq!(
        session.model().masters[0].theme.colors.get(SchemeSlot::Lt1),
        joydeck_model::Rgba::rgb(0x0B, 0x11, 0x20)
    );
    session.execute(Command::Undo).unwrap();
    assert_eq!(session.model().masters[0].theme.name, orig_name);

    // Invalid theme / variant index rejected
    assert!(
        session
            .execute(Command::Content {
                action: ContentAction::ApplyTheme {
                    name: "NoSuchTheme".into(),
                },
            })
            .is_err()
    );
    assert!(
        session
            .execute(Command::Content {
                action: ContentAction::ApplyThemeVariant { index: 99 },
            })
            .is_err()
    );
}

#[test]
fn expanded_shape_presets_insert_switch_and_round_trip() {
    let fixture = repo_root().join("tests/fixtures/joydeck/r4-r5/independent-complex.pptx");
    let original_bytes = std::fs::read(&fixture).unwrap();
    let imported = joydeck_pptx::import(&original_bytes).unwrap();
    let mut session = Session::new(imported.clone(), origins_for(&imported), true);

    let presets = [
        ("star5", false),
        ("rightArrow", false),
        ("flowChartDecision", false),
        ("wedgeRoundRectCallout", false),
        ("heart", false),
        ("line", true),
        ("curvedConnector3", true),
    ];

    for (preset, expect_open) in presets {
        session
            .execute(Command::InsertShape {
                preset: preset.into(),
                x: 80.0,
                y: 90.0,
                width: 180.0,
                height: 110.0,
            })
            .unwrap();
        let inserted = session.model().slides[0].shapes.last().unwrap();
        assert_eq!(inserted.geom.preset_name(), Some(preset));
        if expect_open {
            assert_eq!(inserted.fill, Some(Fill::None));
            assert!(inserted.line.is_some());
        } else {
            assert!(matches!(inserted.fill, Some(Fill::Solid { .. })));
        }
    }

    // Switch an existing closed shape's preset via ShapePreset
    let star_id = session.model().slides[0]
        .shapes
        .iter()
        .find(|s| s.geom.preset_name() == Some("star5"))
        .unwrap()
        .id;
    session
        .execute(Command::Select {
            page: 1,
            shapes: vec![star_id],
        })
        .unwrap();
    session
        .execute(Command::Content {
            action: ContentAction::ShapePreset {
                name: "cloudCallout".into(),
            },
        })
        .unwrap();
    let updated = session.model().slides[0]
        .shapes
        .iter()
        .find(|s| s.id == star_id)
        .unwrap();
    assert_eq!(updated.geom, Geom::preset("cloudCallout"));

    // Invalid presets rejected
    assert!(
        session
            .execute(Command::InsertShape {
                preset: "not-a-preset".into(),
                x: 10.0,
                y: 10.0,
                width: 100.0,
                height: 100.0,
            })
            .is_err()
    );
    assert!(
        session
            .execute(Command::InsertShape {
                preset: "textBox".into(),
                x: 10.0,
                y: 10.0,
                width: 100.0,
                height: 100.0,
            })
            .is_err()
    );

    // Preserving PPTX save & reload retains all new preset names
    let bindings = slide_bindings(&imported);
    let saved =
        joydeck_pptx::export_preserving(&original_bytes, &imported, session.model(), &bindings)
            .unwrap();
    let reloaded = joydeck_pptx::import(&saved).unwrap();
    let names: Vec<_> = reloaded.slides[0]
        .shapes
        .iter()
        .filter_map(|s| s.geom.preset_name())
        .collect();
    for expected in [
        "cloudCallout",
        "rightArrow",
        "flowChartDecision",
        "wedgeRoundRectCallout",
        "heart",
        "line",
        "curvedConnector3",
    ] {
        assert!(
            names.contains(&expected),
            "expected preset {expected} in reloaded shapes {names:?}"
        );
    }
}

#[test]
fn presenter_preview_slide_renders_valid_raster() {
    let deck_path = repo_root().join("tests/fixtures/joydeck/r6-r7/delivery-media.pptx");
    let bytes = std::fs::read(&deck_path).unwrap();
    let model = Arc::new(joydeck_pptx::import(&bytes).unwrap());
    let show = ShowPlayer::new(model, Some(0), None).unwrap();
    let cancel = Cancellation::default();

    let img0 = show.preview_slide(0, 0.5, &cancel).unwrap();
    assert!(img0.width > 100 && img0.height > 50);
    assert_eq!(img0.pixels.len(), (img0.width * img0.height * 4) as usize);

    let img1 = show.preview_slide(1, 0.5, &cancel).unwrap();
    assert!(img1.width > 100 && img1.height > 50);
    assert_eq!(img1.pixels.len(), (img1.width * img1.height * 4) as usize);

    assert!(show.preview_slide(999, 0.5, &cancel).is_err());
}

#[test]
fn embedded_video_inspect_play_seek_and_composite() {
    let mp4_path = repo_root().join("tests/fixtures/joydeck/media/original-h264-aac.mp4");
    let info = match inspect(&mp4_path) {
        Ok(v) => v,
        #[cfg(not(windows))]
        Err(e)
            if std::env::var_os("JOYDECK_REQUIRE_MEDIA").is_none()
                && (e.contains("requires ffmpeg")
                    || e.contains("requires ffprobe")
                    || e.contains("missing adapter")) =>
        {
            // Skip cleanly on environments without a built native helper or ffmpeg/ffprobe installed.
            return;
        }
        Err(e) => panic!("unexpected inspect error: {e}"),
    };
    assert_eq!(info["ready"], true);
    assert_eq!(info["video"], true);
    assert_eq!(info["audio"], true);
    assert!(info["duration"].as_f64().unwrap_or(0.0) > 0.1);
    #[cfg(windows)]
    assert_eq!(info["backend"], "Windows WPF MediaPlayer");
    #[cfg(target_os = "macos")]
    assert_eq!(info["backend"], "macOS AVFoundation");
    #[cfg(target_os = "linux")]
    assert_eq!(info["backend"], "Linux FFmpeg");

    let bytes = std::fs::read(&mp4_path).unwrap();
    let mut player = MediaPlayer::new(&bytes, "mp4").unwrap();
    let st = player
        .control(json!({"command": "volume", "value": 0.0}))
        .unwrap();
    assert_eq!(st["paused"], true);

    let st = player.control(json!({"command": "play"})).unwrap();
    assert_eq!(st["paused"], false);

    // Wait briefly for the first decoded BGRA frame.
    let mut frame = None;
    for _ in 0..30 {
        if let Some(f) = player.frame().unwrap() {
            frame = Some(f);
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let frame = frame.expect("expected at least one decoded video frame");
    assert!(frame.width > 0 && frame.width <= 640);
    assert!(frame.height > 0 && frame.height <= 360);
    assert_eq!(frame.bgra.len(), (frame.width * frame.height * 4) as usize);
    assert!(frame.bgra.iter().any(|&b| b != 0));

    let st_pause = player.control(json!({"command": "pause"})).unwrap();
    assert_eq!(st_pause["paused"], true);

    let st_seek0 = player
        .control(json!({"command": "seek", "seconds": 0.0}))
        .unwrap();
    assert!(st_seek0["seconds"].as_f64().unwrap_or(1.0) <= 0.1);
    let frame_at_start = player
        .frame()
        .unwrap()
        .expect("expected decoded frame at 0.0s");

    let st_seek = player
        .control(json!({"command": "seek", "seconds": 1.0}))
        .unwrap();
    assert!(st_seek["seconds"].as_f64().unwrap_or(0.0) >= 0.9);
    // WPF can report the new position before it updates the paused video texture.
    // Read subsequent frames without issuing another seek or resuming playback.
    let deadline = std::time::Instant::now() + Duration::from_secs(3);
    loop {
        let current = player.frame().unwrap();
        if let Some(frame) = &current
            && frame.seconds >= 0.9
            && frame.bgra != frame_at_start.bgra
        {
            assert_eq!(
                (frame.width, frame.height),
                (frame_at_start.width, frame_at_start.height)
            );
            break;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "expected new pixels after seek to 1s, last frame time: {:?}",
            current.map(|frame| frame.seconds)
        );
        std::thread::sleep(Duration::from_millis(50));
    }
    drop(player);

    // Corrupt embedded bytes must fail cleanly rather than hanging or panicking.
    assert!(MediaPlayer::new(b"not a valid mp4 payload", "mp4").is_err());

    // Also test audio-only fixtures (MP3, WAV, M4A)
    for (fixture, expect_audio) in [
        ("original-tone.mp3", true),
        ("original-tone.wav", true),
        ("original-tone.m4a", true),
    ] {
        let audio_path = repo_root()
            .join("tests/fixtures/joydeck/media")
            .join(fixture);
        let audio_info = match inspect(&audio_path) {
            Ok(info) => info,
            #[cfg(windows)]
            Err(error)
                if matches!(
                    std::env::var("RUNNER_ENVIRONMENT").as_deref(),
                    Ok("github-hosted")
                ) && error.contains("0xC00D11BA") =>
            {
                // A hosted Windows VM can lack the endpoint WPF needs for audio-only files.
                eprintln!("{fixture}: WPF sound device unavailable on hosted Windows: {error}");
                continue;
            }
            Err(error) => panic!("{fixture}: {error}"),
        };
        assert_eq!(audio_info["ready"], true, "{fixture}");
        assert_eq!(audio_info["audio"], expect_audio, "{fixture}");
        assert_eq!(audio_info["video"], false, "{fixture}");
    }

    // End-to-end slideshow Media::composite on delivery-media.pptx slide 0
    assert!(!Control::default().muted);
    let deck_path = repo_root().join("tests/fixtures/joydeck/r6-r7/delivery-media.pptx");
    let deck_bytes = std::fs::read(&deck_path).unwrap();
    let model = Arc::new(joydeck_pptx::import(&deck_bytes).unwrap());
    let show = ShowPlayer::new(model, Some(0), None).unwrap();
    let cancel = Cancellation::default();
    let mut raster = show.frame(0.5, &cancel).unwrap();
    let control = Control {
        enabled: Some(true),
        muted: true,
        seek: None,
    };
    let mut media = Media::default();
    let mut status = json!(null);
    for _ in 0..30 {
        status = media.composite(&show, &control, &mut raster).unwrap();
        if status["frame_seconds"].is_f64() {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    assert_eq!(status["ready"], true);
    assert!(
        status["frame_seconds"].is_f64(),
        "expected composited video frame_seconds in {status}"
    );
}
