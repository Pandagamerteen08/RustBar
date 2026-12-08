//! Windows SMTC (System Media Transport Controls) media transport.
//!
//! Gives the notch and the bar's media chip the currently playing title,
//! artist, app and transport buttons without a media player SDK.
//!
//! WinRT returns async operations; RustBar drives them to completion with a
//! tiny blocking executor on the UI thread. The operations used here resolve in
//! milliseconds, and blocking keeps the notch free of a second thread.

use std::future::{Future, IntoFuture};
use std::pin::pin;
use std::sync::Arc;
use std::task::{Context, Poll, Wake, Waker};
use std::time::Duration;

use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession, GlobalSystemMediaTransportControlsSessionManager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus,
};

/// A waker that unparks the calling thread.
struct ThreadWaker(std::thread::Thread);

impl Wake for ThreadWaker {
    fn wake(self: Arc<Self>) {
        self.0.unpark();
    }
}

/// Block the current thread until a WinRT async operation completes.
fn block_on<T>(
    operation: impl IntoFuture<Output = windows::core::Result<T>>,
) -> windows::core::Result<T> {
    let waker = Waker::from(Arc::new(ThreadWaker(std::thread::current())));
    let mut context = Context::from_waker(&waker);
    let mut future = pin!(operation.into_future());
    loop {
        match future.as_mut().poll(&mut context) {
            Poll::Ready(result) => return result,
            Poll::Pending => std::thread::park_timeout(Duration::from_millis(5)),
        }
    }
}

/// A snapshot of what is currently playing.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NowPlaying {
    pub title: String,
    pub artist: String,
    pub app: String,
    pub playing: bool,
}

fn manager() -> Option<GlobalSystemMediaTransportControlsSessionManager> {
    let operation = GlobalSystemMediaTransportControlsSessionManager::RequestAsync().ok()?;
    block_on(operation).ok()
}

fn current_session() -> Option<GlobalSystemMediaTransportControlsSession> {
    manager()?.GetCurrentSession().ok()
}

/// Read the current session, or `None` when nothing is playing.
pub fn now_playing() -> Option<NowPlaying> {
    let session = current_session()?;
    let media = block_on(session.TryGetMediaPropertiesAsync().ok()?).ok()?;
    let title = media
        .Title()
        .map(|s| s.to_string_lossy())
        .unwrap_or_default();
    if title.trim().is_empty() {
        return None;
    }
    let artist = media
        .Artist()
        .map(|s| s.to_string_lossy())
        .unwrap_or_default();
    let app = session
        .SourceAppUserModelId()
        .map(|s| s.to_string_lossy())
        .unwrap_or_default();
    let playing = session
        .GetPlaybackInfo()
        .ok()
        .and_then(|info| info.PlaybackStatus().ok())
        .map(|status| status == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing)
        .unwrap_or(false);
    Some(NowPlaying {
        title,
        artist,
        app,
        playing,
    })
}

/// Play/pause the current session.
pub fn toggle_play_pause() -> bool {
    current_session()
        .and_then(|session| block_on(session.TryTogglePlayPauseAsync().ok()?).ok())
        .unwrap_or(false)
}

/// Skip to the next track.
pub fn next() -> bool {
    current_session()
        .and_then(|session| block_on(session.TrySkipNextAsync().ok()?).ok())
        .unwrap_or(false)
}

/// Skip to the previous track.
pub fn previous() -> bool {
    current_session()
        .and_then(|session| block_on(session.TrySkipPreviousAsync().ok()?).ok())
        .unwrap_or(false)
}

/// True when a media session exists at all.
pub fn has_session() -> bool {
    current_session().is_some()
}
