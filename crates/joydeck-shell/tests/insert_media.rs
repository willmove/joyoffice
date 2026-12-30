//! Exercise the same explicit local-file import used by the native picker and CLI.
#![allow(clippy::unwrap_used, clippy::expect_used, reason = "Test assertions")]
use joydeck_engine::{Command, MAX_CLIP_BYTES};
use joydeck_model::{Presentation, Shape, ShapeKind, text::Action};
use joydeck_shell::{
    Cancellation, Document,
    editor::Editor,
    helpers::Scratch,
    insert_media::{Kind, command},
    show::Player,
    show_media::{Control, Media},
};
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
    sync::Arc,
};

fn sample(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/joydeck/media")
        .join(name)
}

fn clip_shapes(p: &Presentation) -> Vec<&Shape> {
    p.slides[0]
        .shapes
        .iter()
        .filter(|s| matches!(s.kind, ShapeKind::Media(_)))
        .collect()
}

fn check_clip(p: &Presentation, shape: &Shape, source: &str) {
    let ShapeKind::Media(clip) = &shape.kind else {
        return;
    };
    let item = p.media(clip.media).unwrap();
    assert!(item.link.is_none());
    assert_eq!(fs::read(sample(source)).unwrap(), *item.data);
    assert_eq!(clip.video, source.ends_with(".mp4"));
    assert!(matches!(
        shape.click.as_ref().map(|h| &h.action),
        Some(Action::PlayMedia)
    ));
    let poster = p.media(clip.poster.unwrap()).unwrap();
    assert_eq!(poster.content_type, "image/png");
    let pixels = image::load_from_memory(&poster.data).unwrap().into_rgba8();
    assert!(pixels.width() > 1 && pixels.height() > 1);
    assert!(pixels.pixels().any(|p| p[3] != 0));
    let frame = shape.xfrm.as_ref().unwrap();
    assert!(
        frame.x >= 0.
            && frame.y >= 0.
            && frame.x + frame.w <= p.slide_size.width
            && frame.y + frame.h <= p.slide_size.height
    );
    assert!(
        p.slides[0]
            .animations
            .iter()
            .any(|a| a.shape == shape.id && a.trigger == Some(shape.id))
    );
}

fn click(show: &mut Player, shape: &Shape) {
    let frame = shape.xfrm.as_ref().unwrap();
    let result = show
        .click_with_media(frame.x + frame.w * 0.5, frame.y + frame.h * 0.5)
        .unwrap();
    assert_eq!(result, (None, true));
    assert_eq!(show.media_target, Some(shape.id));
    assert!(!show.state.ended);
}

// A single model MediaId can represent both roles. PowerPoint requires distinct
// physical parts for an audio object and a transition, even across different slides.
#[test]
fn isolate_transition_wav_from_media_clip_in_either_insertion_order() {
    for clip_first in [true, false] {
        let root = Scratch::new().unwrap();
        let wav = sample("original-tone.wav");
        let clip = command(&wav, Kind::Audio).unwrap();
        let sound = joydeck_shell::platform::transition_sound_command(&wav).unwrap();
        let (first, last) = if clip_first {
            (clip, sound)
        } else {
            (sound, clip)
        };
        let mut initial = Editor::new(root.0.join("recovery")).unwrap();
        initial.session.execute(first).unwrap();
        let source = root.0.join("first.pptx");
        initial.save_job(source.clone()).unwrap().run().unwrap();
        let reopened = Editor::open(&source, root.0.join("source")).unwrap();
        for (variant, mut e) in [("new", initial), ("preserved", reopened)] {
            e.session.execute(last.clone()).unwrap();
            let path = root.0.join(format!("{variant}.pptx"));
            e.save_job(path.clone()).unwrap().run().unwrap();
            let p = Document::open(&path, &Cancellation::default())
                .unwrap()
                .presentation;
            let ShapeKind::Media(media) = &clip_shapes(&p)[0].kind else {
                unreachable!()
            };
            let sound = p.slides[0].transition.as_ref().unwrap().sound.unwrap();
            assert_ne!(media.media, sound);
            assert_eq!(
                p.media(media.media).unwrap().data,
                p.media(sound).unwrap().data
            );
            assert_eq!(p.media.len(), 3);
        }
    }
}

#[test]
fn audio_insert_is_one_undo_unit_and_preserves_repeated_embeds() {
    let root = Scratch::new().unwrap();
    let mut editor = Editor::new(root.0.join("recovery")).unwrap();
    let wav = "original-tone.wav";
    let before = editor.session.snapshot();
    let add = || command(&sample(wav), Kind::Audio).unwrap();
    assert!(editor.session.execute(add()).unwrap());
    let inserted = editor.session.snapshot();
    assert_eq!(inserted.model.media.len(), before.model.media.len() + 2);
    let shape = clip_shapes(&inserted.model)[0];
    check_clip(&inserted.model, shape, wav);
    assert_eq!(inserted.selection.shapes, [shape.id]);
    assert!(editor.session.execute(Command::Undo).unwrap());
    assert_eq!(editor.session.model(), before.model.as_ref());
    assert_eq!(editor.session.selection(), &before.selection);
    assert!(!editor.session.dirty());
    assert!(editor.session.execute(Command::Redo).unwrap());
    assert_eq!(editor.session.model(), inserted.model.as_ref());
    assert_eq!(editor.session.selection(), &inserted.selection);
    let mut bad = add();
    if let Command::InsertMedia { clip } = &mut bad {
        clip.data.truncate(16);
    }
    let revision = editor.session.revision();
    assert!(editor.session.execute(bad).is_err());
    let mut damaged_poster = add();
    if let Command::InsertMedia { clip } = &mut damaged_poster {
        clip.poster_png.truncate(24);
    }
    assert!(editor.session.execute(damaged_poster).is_err());
    assert_eq!(editor.session.revision(), revision);
    let source = root.0.join("initial.pptx");
    editor.save_job(source.clone()).unwrap().run().unwrap();
    let mut reopened = Editor::open(&source, root.0.join("next")).unwrap();
    reopened.session.execute(add()).unwrap();
    for ext in ["joydeck", "pptx"] {
        let output = root.0.join(format!("both.{ext}"));
        reopened.save_job(output.clone()).unwrap().run().unwrap();
        let p = Document::open(&output, &Cancellation::default())
            .unwrap()
            .presentation;
        assert_eq!(p.media.len(), 2, "retain one WAV and one poster");
        let shapes = clip_shapes(&p);
        assert_eq!(shapes.len(), 2);
        let mut show = Player::new(Arc::new(p.clone()), Some(0), None).unwrap();
        for shape in shapes {
            check_clip(&p, shape, wav);
            click(&mut show, shape);
        }
        show.navigate("goto", Some(0)).unwrap();
        assert_eq!(show.media_target, None);
        if ext == "pptx" {
            let mut archive = zip::ZipArchive::new(fs::File::open(output).unwrap()).unwrap();
            let mut xml = String::new();
            archive
                .by_name("ppt/slides/slide1.xml")
                .unwrap()
                .read_to_string(&mut xml)
                .unwrap();
            let doc = joydeck_pptx::parse_xml(xml.as_bytes()).unwrap();
            let mut clocks = vec![];
            doc.root.find_all("cTn", &mut clocks);
            let ids: std::collections::BTreeSet<_> =
                clocks.iter().filter_map(|c| c.u32("id")).collect();
            assert_eq!(ids.len(), clocks.len());
            for tag in ["audioFile", "media", "cMediaNode", "cmd"] {
                let mut nodes = vec![];
                doc.root.find_all(tag, &mut nodes);
                assert_eq!(nodes.len(), 2, "{tag}");
            }
        }
    }
}

#[test]
fn reject_mislabeled_external_and_unbounded_media_before_probing() {
    let root = Scratch::new().unwrap();
    assert!(command(&sample("original-tone.wav"), Kind::Video).is_err());
    assert!(command(&sample("original-h264.mp4"), Kind::Audio).is_err());
    let path = root.0.join("bad.mp4");
    for payload in [
        vec![],
        b"#EXTM3U\n".to_vec(),
        fs::read(sample("original-tone.m4a")).unwrap(),
    ] {
        fs::write(&path, payload).unwrap();
        assert!(command(&path, Kind::Video).is_err());
    }
    let mut mp4 = fs::read(sample("original-h264.mp4")).unwrap();
    for size in [8, 27, 35, 40, mp4.len() - 1] {
        fs::write(&path, &mp4[..size]).unwrap();
        assert!(command(&path, Kind::Video).is_err());
    }
    let offset = mp4.windows(4).position(|b| b == b"url ").unwrap();
    mp4[offset + 7] = 0;
    fs::write(&path, mp4).unwrap();
    assert!(
        command(&path, Kind::Video)
            .unwrap_err()
            .contains("external")
    );
    fs::File::create(&path)
        .unwrap()
        .set_len(MAX_CLIP_BYTES as u64 + 1)
        .unwrap();
    assert!(command(&path, Kind::Video).unwrap_err().contains("32 MiB"));
    assert!(
        serde_json::from_str::<Command>(r#"{"command":"insert-media","path":"local.wav"}"#)
            .is_err()
    );
}

#[test]
fn compressed_audio_and_video_preflight_checks_stream_types_and_lengths() {
    use joydeck_engine::MediaFormat;
    let audio = fs::read(sample("original-tone.m4a")).unwrap();
    let mp3 = fs::read(sample("original-tone.mp3")).unwrap();
    let video = fs::read(sample("original-h264.mp4")).unwrap();
    assert!(MediaFormat::M4a.validate_container(&audio).is_ok());
    assert!(MediaFormat::Mp3.validate_container(&mp3).is_ok());
    assert!(MediaFormat::Mp4.validate_container(&video).is_ok());
    assert!(MediaFormat::M4a.validate_container(&video).is_err());
    assert!(MediaFormat::Mp4.validate_container(&audio).is_err());
    assert!(MediaFormat::Mp3.validate_container(&audio).is_err());
    assert!(
        MediaFormat::Mp3
            .validate_container(b"ID3\x04\0\0\x7f\x7f\x7f\x7f")
            .is_err()
    );
    let mut truncated = video;
    truncated[36..44].fill(0xff);
    assert!(MediaFormat::Mp4.validate_container(&truncated).is_err());
}

#[test]
fn video_poster_targets_the_second_clip_and_plays_after_reopening() {
    let root = Scratch::new().unwrap();
    let audio = "original-tone.wav";
    let video = "original-h264-aac.mp4";
    let add = match command(&sample(video), Kind::Video) {
        #[cfg(not(windows))]
        Err(e)
            if std::env::var_os("JOYDECK_REQUIRE_MEDIA").is_none()
                && (e.contains("requires ffmpeg")
                    || e.contains("requires ffprobe")
                    || e.contains("missing adapter")) =>
        {
            return;
        }
        result => result.unwrap(),
    };
    let mut editor = Editor::new(root.0.join("recovery")).unwrap();
    editor
        .session
        .execute(command(&sample(audio), Kind::Audio).unwrap())
        .unwrap();
    let base = root.0.join("base.pptx");
    editor.save_job(base.clone()).unwrap().run().unwrap();
    let mut editor = Editor::open(&base, root.0.join("edited")).unwrap();
    editor.session.execute(add).unwrap();
    for ext in ["joydeck", "pptx"] {
        let output = root.0.join(format!("combined.{ext}"));
        editor.save_job(output.clone()).unwrap().run().unwrap();
        let p = Arc::new(
            Document::open(&output, &Cancellation::default())
                .unwrap()
                .presentation,
        );
        let shapes = clip_shapes(&p);
        assert_eq!(shapes.len(), 2);
        check_clip(&p, shapes[0], audio);
        check_clip(&p, shapes[1], video);
        let frame = shapes[1].xfrm.as_ref().unwrap();
        assert!((frame.w / frame.h - 16. / 9.).abs() < 0.001);
        let mut show = Player::new(p.clone(), Some(0), None).unwrap();
        click(&mut show, shapes[1]);
        if ext == "pptx" {
            let control = Control {
                enabled: Some(true),
                muted: true,
                seek: Some((1, 0.15)),
            };
            let mut media = Media::default();
            let mut raster = show.frame(0.5, &Cancellation::default()).unwrap();
            let before = raster.pixels.clone();
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
            let status = loop {
                let status = media.composite(&show, &control, &mut raster).unwrap();
                if status["frame_seconds"].as_f64().is_some_and(|t| t >= 0.1)
                    && raster.pixels != before
                {
                    break status;
                }
                assert!(
                    std::time::Instant::now() < deadline,
                    "no new decoded pixels: {status}"
                );
                std::thread::sleep(std::time::Duration::from_millis(50));
            };
            assert_eq!(status["metadata"]["video"], true);
            assert_eq!(status["metadata"]["audio"], true);
        }
    }
}
