//! Speaker notes pane height: divider geometry, drag math and the Windows cursor refresh.

/// Pane height the workspace starts with, matching the layout from before the divider was draggable.
pub(super) const NOTES_DEFAULT_HEIGHT: f32 = 58.;
/// Divider strip between the slide canvas and the notes pane; also the hover target.
pub(super) const NOTES_HANDLE_HEIGHT: f32 = 7.;
/// Space between the divider and the first notes line, and below the last one.
const NOTES_BODY_PADDING: f32 = 8.;
/// The notes text keeps at least one line.
const NOTES_MIN_TEXTAREA_HEIGHT: f32 = 36.;
/// Title bar, ribbon and status bar around the workspace.
pub(super) const WORKSPACE_CHROME_HEIGHT: f32 = 176.;
/// Chrome height the fit zoom subtracts before the notes pane.
pub(super) const FIT_CHROME_HEIGHT: f32 = 230.;
/// Fit margin the notes pane has always reserved beyond its own height.
const NOTES_FIT_MARGIN: f32 = 4.;
/// The slide canvas keeps this much height while the notes pane grows.
const NOTES_MIN_CANVAS_HEIGHT: f32 = 96.;
/// Smallest pane height that still shows the divider and one line of notes.
pub(super) const NOTES_MIN_HEIGHT: f32 =
    NOTES_HANDLE_HEIGHT + NOTES_BODY_PADDING + NOTES_MIN_TEXTAREA_HEIGHT;

/// One notes divider drag: the pointer position and pane height where it started.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct NotesDrag {
    origin_y: f32,
    origin_height: f32,
}

impl NotesDrag {
    pub(super) fn start(pointer_y: f32, height: f32) -> Self {
        Self {
            origin_y: pointer_y,
            origin_height: height,
        }
    }

    /// The divider follows the pointer, so dragging it down shrinks the pane.
    pub(super) fn height_at(&self, pointer_y: f32, viewport_height: f32) -> f32 {
        clamp_height(
            self.origin_height - (pointer_y - self.origin_y),
            viewport_height,
        )
    }
}

pub(super) fn max_height(viewport_height: f32) -> f32 {
    (viewport_height - WORKSPACE_CHROME_HEIGHT - NOTES_MIN_CANVAS_HEIGHT).max(NOTES_MIN_HEIGHT)
}

pub(super) fn clamp_height(height: f32, viewport_height: f32) -> f32 {
    let max = max_height(viewport_height);
    if height.is_finite() {
        height.clamp(NOTES_MIN_HEIGHT, max)
    } else {
        NOTES_DEFAULT_HEIGHT.min(max)
    }
}

pub(super) fn textarea_height(pane_height: f32) -> f32 {
    (pane_height - NOTES_HANDLE_HEIGHT - NOTES_BODY_PADDING).max(NOTES_MIN_TEXTAREA_HEIGHT)
}

/// Height the notes pane takes from the fit zoom, including its divider margin.
pub(super) fn fit_chrome(visible: bool, pane_height: f32) -> f32 {
    if visible {
        pane_height + NOTES_FIT_MARGIN
    } else {
        0.
    }
}

/// GPUI 0.3.12 queues the new Windows cursor and only calls `SetCursor` when a cursor appears
/// or disappears, so a resize cursor replacing the arrow waits for the next `WM_SETCURSOR`.
/// Ask the window to apply its current cursor as soon as the divider state changes, even when
/// the pointer stops on the divider.
#[cfg(target_os = "windows")]
pub(crate) mod windows_cursor {
    use gpui_kit::*;

    pub(crate) fn sync(handle: Bounds<Pixels>, dragging: bool, window: &mut Window, cx: &mut App) {
        let active = window.use_state(cx, |_, _| std::cell::Cell::new(None::<bool>));
        let sync = move |window: &Window, cx: &mut App| {
            let resize = dragging
                || (window.is_window_hovered() && handle.contains(&window.mouse_position()));
            if active.read(cx).replace(Some(resize)) != Some(resize)
                && window.is_window_hovered()
                && let Some(hwnd) = client_hwnd(window)
            {
                cx.defer(move |_| refresh_client_cursor(hwnd));
            }
        };
        sync(window, cx);
        window.on_mouse_event(move |_: &MouseMoveEvent, phase, window, cx| {
            if phase == DispatchPhase::Capture {
                sync(window, cx);
            }
        });
    }

    fn client_hwnd(window: &Window) -> Option<u64> {
        use raw_window_handle::RawWindowHandle;
        // GPUI's inherent `Window::window_handle` returns an `AnyWindowHandle`; name the trait.
        let handle = raw_window_handle::HasWindowHandle::window_handle(window).ok()?;
        match handle.as_raw() {
            RawWindowHandle::Win32(w) => Some(w.hwnd.get() as u64),
            _ => None,
        }
    }

    fn refresh_client_cursor(hwnd: u64) {
        use winsafe::{HWND, MAKEDWORD, co, msg::WndMsg, prelude::*};
        if let Some(window) = HWND::GetActiveWindow().filter(|w| w.ptr() as usize as u64 == hwnd) {
            let _ = window.PostMessage(WndMsg {
                msg_id: co::WM::SETCURSOR,
                wparam: hwnd as usize,
                lparam: MAKEDWORD(co::HT::CLIENT.raw(), co::WM::MOUSEMOVE.raw() as u16) as isize,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn divider_follows_the_pointer_within_the_pane_limits() {
        let drag = NotesDrag::start(600., NOTES_DEFAULT_HEIGHT);
        assert_eq!(drag.height_at(600., 900.), NOTES_DEFAULT_HEIGHT);
        // Dragging the divider up grows the pane, dragging it down shrinks it.
        assert_eq!(drag.height_at(500., 900.), NOTES_DEFAULT_HEIGHT + 100.);
        assert_eq!(drag.height_at(605., 900.), NOTES_DEFAULT_HEIGHT - 5.);
        // Both ends stop at the pane limits instead of squeezing the canvas or the text.
        assert_eq!(drag.height_at(5_000., 900.), NOTES_MIN_HEIGHT);
        assert_eq!(drag.height_at(-5_000., 900.), max_height(900.));
        assert_eq!(
            max_height(900.),
            900. - WORKSPACE_CHROME_HEIGHT - NOTES_MIN_CANVAS_HEIGHT
        );
    }

    #[test]
    fn small_viewports_keep_the_divider_and_one_line() {
        // Up to this viewport height the canvas reserve, not the pane, is the binding limit.
        for viewport in [
            0.,
            120.,
            233.,
            NOTES_MIN_HEIGHT + WORKSPACE_CHROME_HEIGHT + NOTES_MIN_CANVAS_HEIGHT,
        ] {
            assert_eq!(max_height(viewport), NOTES_MIN_HEIGHT);
            let height = clamp_height(4_000., viewport);
            assert_eq!(height, NOTES_MIN_HEIGHT);
            assert_eq!(textarea_height(height), NOTES_MIN_TEXTAREA_HEIGHT);
            assert_eq!(clamp_height(f32::NAN, viewport), NOTES_MIN_HEIGHT);
        }
    }

    #[test]
    fn fit_chrome_matches_the_previous_fixed_offsets() {
        assert_eq!(
            FIT_CHROME_HEIGHT + fit_chrome(true, NOTES_DEFAULT_HEIGHT),
            292.
        );
        assert_eq!(
            FIT_CHROME_HEIGHT + fit_chrome(false, NOTES_DEFAULT_HEIGHT),
            230.
        );
        assert_eq!(WORKSPACE_CHROME_HEIGHT + NOTES_DEFAULT_HEIGHT, 234.);
    }
}
