//! Transition sounds and in-slide clips are independent. The presentation clock records
//! each slide entry, even if several automatic transitions occur between display frames.
use crate::{Cancellation, playback, show};
use joydeck_model::{MediaId, Transition};
use serde_json::json;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Cue {
    serial: u64,
    media: MediaId,
    repeat: bool,
}

pub(crate) fn enter(
    previous: Option<Cue>,
    transition: Option<&Transition>,
    serial: u64,
) -> Option<Cue> {
    if let Some(t) = transition {
        if t.stop_sound {
            return None;
        }
        if let Some(media) = t.sound {
            return Some(Cue {
                serial,
                media,
                repeat: t.sound_loop,
            });
        }
    }
    previous.filter(|c| c.repeat)
}

/// Owned by the audience window. Its worker never blocks the show clock or raster preparation.
#[derive(Default)]
pub struct Soundtrack {
    cue: Option<Cue>,
    player: Option<playback::Player>,
    paused: bool,
    muted: bool,
}

impl Soundtrack {
    pub fn update(
        &mut self,
        show: &show::Player,
        muted: bool,
        cancel: &Cancellation,
    ) -> Result<(), String> {
        let cue = show.sound.filter(|_| !show.state.ended);
        if cue != self.cue {
            self.player = None;
            self.cue = cue;
            if let Some(active) = cue {
                let media = show
                    .model
                    .media(active.media)
                    .ok_or("missing transition audio")?;
                if media.link.is_some() || media.data.len() > 16 << 20 {
                    return Err("linked or oversized transition sound cannot play".into());
                }
                joydeck_engine::validate_pcm_wav(&media.data)?;
                cancel.check()?;
                let mut player = playback::Player::new(&media.data, "wav")?;
                cancel.check()?;
                player.control(json!({"command":"volume","value":if muted {0.0}else{1.0}}))?;
                self.paused = true;
                self.muted = muted;
                self.player = Some(player);
            }
        }
        // Take ownership before sending commands. On errors the helper is dropped once
        // and a later tick cannot retrigger it until the next slide entrance.
        let Some(mut player) = self.player.take() else {
            return Ok(());
        };
        cancel.check()?;
        if self.sync_controls(show.paused, muted, cancel, |cmd| player.control(cmd))? {
            self.player = Some(player);
        }
        Ok(())
    }

    /// Returns whether to keep this player alive for the next tick.
    fn sync_controls(
        &mut self,
        paused: bool,
        muted: bool,
        cancel: &Cancellation,
        mut control: impl FnMut(serde_json::Value) -> Result<serde_json::Value, String>,
    ) -> Result<bool, String> {
        if muted != self.muted {
            control(json!({"command":"volume","value":if muted {0.0}else{1.0}}))?;
            self.muted = muted;
        }
        if self.paused != paused {
            control(json!({"command":if paused{"pause"}else{"play"}}))?;
            self.paused = paused;
        } else if !paused && control(json!({"command":"status"}))?["paused"] == true {
            if !self.cue.is_some_and(|c| c.repeat) {
                return Ok(false);
            }
            control(json!({"command":"seek","seconds":0.0}))?;
            cancel.check()?;
            control(json!({"command":"play"}))?;
        }
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transition_sound_controls_without_an_audio_endpoint() -> Result<(), String> {
        let mut sound = Soundtrack {
            cue: Some(Cue {
                serial: 1,
                media: MediaId(1),
                repeat: true,
            }),
            ..Default::default()
        };
        let cancel = Cancellation::default();
        let mut commands = Vec::new();
        let mut control = |cmd| {
            commands.push(cmd);
            Ok(json!({"paused": true}))
        };
        assert!(sound.sync_controls(true, true, &cancel, &mut control)?);
        assert!(sound.sync_controls(false, true, &cancel, &mut control)?);
        assert!(sound.sync_controls(false, true, &cancel, &mut control)?);
        sound.cue.as_mut().ok_or("missing cue")?.repeat = false;
        assert!(!sound.sync_controls(false, true, &cancel, &mut control)?);
        assert_eq!(
            commands,
            [
                json!({"command":"volume","value":0.0}),
                json!({"command":"pause"}),
                json!({"command":"play"}),
                json!({"command":"status"}),
                json!({"command":"seek","seconds":0.0}),
                json!({"command":"play"}),
                json!({"command":"status"}),
            ]
        );
        Ok(())
    }

    #[test]
    fn transition_sound_native_pause_repeat_stop() -> Result<(), String> {
        use joydeck_engine::{Command, ContentAction, Session};
        use std::sync::Arc;
        let mut session = Session::new(
            joydeck_model::Presentation::default(),
            Default::default(),
            true,
        );
        session.execute(Command::Content {
            action: ContentAction::TransitionSound {
                name: "clock.wav".into(),
                wav: include_bytes!("../../../tests/fixtures/joydeck/media/original-tone.wav")
                    .to_vec(),
                loop_play: true,
            },
        })?;
        session.execute(Command::NewSlide)?;
        session.execute(Command::NewSlide)?;
        session.execute(Command::Content {
            action: ContentAction::ClearTransitionSound {
                stop_previous: true,
            },
        })?;
        let mut model = session.snapshot().model.clone();
        Arc::make_mut(&mut Arc::make_mut(&mut model).slides[1]).transition = None;
        let mut show = show::Player::new(model, None, None)?;
        let mut sound = Soundtrack::default();
        let cancel = Cancellation::default();
        if let Err(error) = sound.update(&show, true, &cancel) {
            // Local headless builds need not ship a decoder. Desktop CI requires one.
            if !cfg!(windows)
                && std::env::var_os("JOYDECK_REQUIRE_MEDIA").is_none()
                && (error.contains("requires ffmpeg")
                    || error.contains("requires ffprobe")
                    || error.contains("missing adapter"))
            {
                eprintln!("Transition playback backend unavailable: {error}");
                return Ok(());
            }
            // Match the existing WPF audio-only probe in tests/playback_phase_c.rs.
            // A hosted VM can lack a sound device even for muted playback.
            if !cfg!(windows)
                || std::env::var("RUNNER_ENVIRONMENT").as_deref() != Ok("github-hosted")
                || !error.contains("0xC00D11BA")
            {
                return Err(error);
            }
            eprintln!("WPF sound device unavailable on hosted Windows: {error}");
            assert!(sound.cue.is_some() && sound.player.is_none());
            // A missing device must not retrigger the error every tick or block slide advance.
            sound.update(&show, true, &cancel)?;
            show.navigate("next", None)?;
            sound.update(&show, true, &cancel)?;
            assert!(sound.player.is_none() && sound.cue.is_some());
            show.navigate("next", None)?;
            sound.update(&show, true, &cancel)?;
            assert!(sound.player.is_none() && sound.cue.is_none());
            return Ok(());
        }
        let info = &sound
            .player
            .as_ref()
            .ok_or("missing playback backend")?
            .info;
        assert_eq!(info["audio"], true);
        #[cfg(target_os = "macos")]
        assert_eq!(info["backend"], "macOS AVFoundation");
        #[cfg(target_os = "linux")]
        assert_eq!(info["backend"], "Linux FFmpeg");
        #[cfg(windows)]
        assert_eq!(info["backend"], "Windows WPF MediaPlayer");
        let status = |s: &mut Soundtrack| {
            s.player
                .as_mut()
                .ok_or("no sound")?
                .control(json!({"command":"status"}))
        };
        assert_eq!(status(&mut sound)?["paused"], false);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(4);
        while status(&mut sound)?["seconds"]
            .as_f64()
            .ok_or("missing audio clock")?
            < 0.1
        {
            assert!(std::time::Instant::now() < deadline, "sound clock stalled");
            std::thread::sleep(std::time::Duration::from_millis(40));
        }
        show.navigate("pause", None)?;
        sound.update(&show, true, &cancel)?;
        assert_eq!(status(&mut sound)?["paused"], true);
        show.navigate("pause", None)?;
        sound.update(&show, true, &cancel)?;
        let cue = sound.cue;
        show.navigate("next", None)?;
        sound.update(&show, true, &cancel)?;
        assert_eq!(cue, sound.cue);
        // Cross the real end of the stream rather than injecting a paused state.
        let p = sound.player.as_mut().ok_or("lost loop")?;
        p.control(json!({"command":"seek","seconds":4.6}))?;
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while status(&mut sound)?["paused"] != true {
            assert!(std::time::Instant::now() < deadline, "sound failed to end");
            std::thread::sleep(std::time::Duration::from_millis(40));
        }
        sound.update(&show, true, &cancel)?;
        let state = status(&mut sound)?;
        assert_eq!(state["paused"], false);
        assert!(state["seconds"].as_f64().is_some_and(|t| t < 4.9));
        show.navigate("next", None)?;
        sound.update(&show, true, &cancel)?;
        assert!(sound.player.is_none());
        Ok(())
    }

    #[test]
    fn loop_crosses_silent_pages_but_stops_on_end_and_restarts_on_reentry() {
        let mut tr = Transition {
            sound: Some(MediaId(1)),
            ..Default::default()
        };
        let once = enter(None, Some(&tr), 0);
        assert!(once.is_some());
        assert_eq!(enter(once, None, 1), None);
        tr.sound_loop = true;
        let repeating = enter(None, Some(&tr), 2);
        assert_eq!(enter(repeating, None, 3), repeating);
        assert_eq!(enter(repeating, Some(&Transition::default()), 4), repeating);
        assert_ne!(enter(repeating, Some(&tr), 5), repeating);
        tr.stop_sound = true;
        assert_eq!(enter(repeating, Some(&tr), 6), None);
    }
}
