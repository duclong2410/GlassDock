//! Windows System Media Transport Controls (GlobalSystemMediaTransportControlsSessionManager).
//!
//! A dedicated MTA thread owns every WinRT object, enumerates OS media sessions once per second,
//! emits `media:state` on change, and forwards transport/seek commands directly through SMTC.
//! (Zero Liner integration, zero SendInput keyboard simulation.)

use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use once_cell::sync::OnceCell;
use serde::Serialize;
use tauri::{AppHandle, Emitter};
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession, GlobalSystemMediaTransportControlsSessionManager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as PlaybackStatus,
};
use windows::Storage::Streams::{DataReader, InputStreamOptions};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};

const COVER_REFRESH: Duration = Duration::from_secs(4);
const MAX_COVER_BYTES: usize = 8 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaCommand {
    TogglePlayPause,
    Pause,
    Play,
    Next,
    Previous,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Status {
    Playing,
    Paused,
    Stopped,
    Closed,
    Opened,
    Changing,
    #[default]
    Unknown,
}

impl Status {
    fn from_winrt(status: PlaybackStatus) -> Status {
        match status {
            PlaybackStatus::Playing => Status::Playing,
            PlaybackStatus::Paused => Status::Paused,
            PlaybackStatus::Stopped => Status::Stopped,
            PlaybackStatus::Closed => Status::Closed,
            PlaybackStatus::Opened => Status::Opened,
            PlaybackStatus::Changing => Status::Changing,
            _ => Status::Unknown,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Status::Playing => "Playing",
            Status::Paused => "Paused",
            Status::Stopped => "Stopped",
            Status::Closed => "Closed",
            Status::Opened => "Opened",
            Status::Changing => "Changing",
            Status::Unknown => "Unknown",
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MediaState {
    pub available: bool,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub status: String,
    pub source_app: String,
    /// Kept as false for frontend schema compatibility (Liner integration removed).
    pub is_liner: bool,
    pub thumbnail: Option<String>,
    pub can_next: bool,
    pub can_previous: bool,
    pub duration_ms: i64,
    pub position_ms: i64,
    pub position_at: i64,
    pub can_seek: bool,
}

struct Request {
    command: MediaCommand,
    reply: Sender<Result<(), String>>,
}

static SENDER: OnceCell<parking_lot::Mutex<Sender<Request>>> = OnceCell::new();
static LATEST: OnceCell<parking_lot::Mutex<MediaState>> = OnceCell::new();

pub fn latest() -> MediaState {
    LATEST.get().map(|m| m.lock().clone()).unwrap_or_default()
}

pub fn send(command: MediaCommand) -> Result<(), String> {
    let sender = SENDER.get().ok_or("media service not running")?.lock().clone();
    let (tx, rx) = mpsc::channel();
    sender.send(Request { command, reply: tx }).map_err(|e| e.to_string())?;
    rx.recv_timeout(Duration::from_secs(5))
        .map_err(|_| "media command timed out".to_string())?
}

pub fn session_rank(status: Status) -> u8 {
    match status {
        Status::Playing => 0,
        Status::Paused => 1,
        _ => 2,
    }
}

#[derive(Debug, Clone)]
pub struct Candidate {
    pub aumid: String,
    pub status: Status,
    pub is_current: bool,
}

pub fn pick_session(candidates: &[Candidate]) -> Option<usize> {
    candidates
        .iter()
        .enumerate()
        .min_by_key(|(index, c)| (session_rank(c.status), !c.is_current, *index))
        .map(|(index, _)| index)
}

fn session_status(session: &GlobalSystemMediaTransportControlsSession) -> Status {
    session
        .GetPlaybackInfo()
        .and_then(|info| info.PlaybackStatus())
        .map(Status::from_winrt)
        .unwrap_or_default()
}

fn session_aumid(session: &GlobalSystemMediaTransportControlsSession) -> String {
    session.SourceAppUserModelId().map(|s| s.to_string()).unwrap_or_default()
}

fn choose_session(
    manager: &GlobalSystemMediaTransportControlsSessionManager,
) -> Option<(GlobalSystemMediaTransportControlsSession, String)> {
    let current = manager.GetCurrentSession().ok().map(|s| session_aumid(&s));
    let mut sessions: Vec<GlobalSystemMediaTransportControlsSession> = Vec::new();
    if let Ok(list) = manager.GetSessions() {
        let count = list.Size().unwrap_or(0);
        for i in 0..count {
            if let Ok(session) = list.GetAt(i) {
                sessions.push(session);
            }
        }
    }
    if sessions.is_empty() {
        sessions.extend(manager.GetCurrentSession().ok());
    }
    let candidates: Vec<Candidate> = sessions
        .iter()
        .map(|s| {
            let aumid = session_aumid(s);
            let is_current = current.as_deref() == Some(aumid.as_str());
            Candidate {
                status: session_status(s),
                is_current,
                aumid,
            }
        })
        .collect();
    let index = pick_session(&candidates)?;
    let aumid = candidates[index].aumid.clone();
    Some((sessions.swap_remove(index), aumid))
}

fn read_thumbnail(session: &GlobalSystemMediaTransportControlsSession) -> Option<String> {
    let props = session.TryGetMediaPropertiesAsync().ok()?.join().ok()?;
    let reference = props.Thumbnail().ok()?;
    let stream = reference.OpenReadAsync().ok()?.join().ok()?;
    let content_type = stream.ContentType().map(|c| c.to_string()).unwrap_or_default();
    let size = stream.Size().unwrap_or(0);
    if size > MAX_COVER_BYTES as u64 {
        return None;
    }
    let input = stream.GetInputStreamAt(0).ok()?;
    let reader = DataReader::CreateDataReader(&input).ok()?;
    let mut bytes = Vec::new();
    if size > 0 {
        reader.SetInputStreamOptions(InputStreamOptions::ReadAhead).ok()?;
        let loaded = reader.LoadAsync(size as u32).ok()?.join().ok()?;
        bytes.resize(loaded as usize, 0);
        reader.ReadBytes(&mut bytes).ok()?;
    } else {
        reader.SetInputStreamOptions(InputStreamOptions::Partial).ok()?;
        loop {
            let n = reader.LoadAsync(64 * 1024).ok()?.join().ok()? as usize;
            if n == 0 {
                break;
            }
            let start = bytes.len();
            bytes.resize(start + n, 0);
            reader.ReadBytes(&mut bytes[start..]).ok()?;
            if bytes.len() > MAX_COVER_BYTES {
                return None;
            }
        }
    }
    if bytes.is_empty() {
        return None;
    }
    let mime = image_mime(&bytes)
        .map(str::to_string)
        .or_else(|| content_type.starts_with("image/").then_some(content_type))
        .unwrap_or_else(|| "image/png".to_string());
    Some(format!("data:{mime};base64,{}", STANDARD.encode(bytes)))
}

pub fn image_mime(bytes: &[u8]) -> Option<&'static str> {
    match bytes {
        [0x89, b'P', b'N', b'G', ..] => Some("image/png"),
        [0xFF, 0xD8, 0xFF, ..] => Some("image/jpeg"),
        [b'G', b'I', b'F', b'8', ..] => Some("image/gif"),
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => Some("image/webp"),
        [b'B', b'M', ..] => Some("image/bmp"),
        _ => None,
    }
}

struct Cover {
    key: String,
    data: Option<String>,
    refresh_until: Instant,
}

#[derive(Default)]
struct Poller {
    cover: Option<Cover>,
}

impl Poller {
    fn cover_for(&mut self, session: &GlobalSystemMediaTransportControlsSession, state: &MediaState) -> Option<String> {
        let now = Instant::now();
        let key = format!("{}|{}|{}|{}", state.source_app, state.title, state.artist, state.album);
        if !self.cover.as_ref().is_some_and(|c| c.key == key) {
            self.cover = Some(Cover {
                key,
                data: None,
                refresh_until: now + COVER_REFRESH,
            });
        }
        let cover = self.cover.as_mut()?;
        if cover.data.is_none() || now < cover.refresh_until {
            if let Some(fresh) = read_thumbnail(session) {
                cover.data = Some(fresh);
            }
        }
        cover.data.clone()
    }

    fn snapshot(&mut self, manager: &GlobalSystemMediaTransportControlsSessionManager) -> MediaState {
        let Some((session, aumid)) = choose_session(manager) else {
            self.cover = None;
            return MediaState::default();
        };
        let mut state = MediaState {
            available: true,
            is_liner: false,
            source_app: aumid,
            ..Default::default()
        };
        if let Ok(props) = session.TryGetMediaPropertiesAsync().and_then(|op| op.join()) {
            state.title = props.Title().map(|s| s.to_string()).unwrap_or_default();
            state.artist = props.Artist().map(|s| s.to_string()).unwrap_or_default();
            state.album = props.AlbumTitle().map(|s| s.to_string()).unwrap_or_default();
        }
        if let Ok(info) = session.GetPlaybackInfo() {
            if let Ok(status) = info.PlaybackStatus() {
                state.status = Status::from_winrt(status).name().to_string();
            }
            if let Ok(controls) = info.Controls() {
                state.can_next = controls.IsNextEnabled().unwrap_or(false);
                state.can_previous = controls.IsPreviousEnabled().unwrap_or(false);
                state.can_seek = controls.IsPlaybackPositionEnabled().unwrap_or(false);
            }
        }
        if let Ok(timeline) = session.GetTimelineProperties() {
            let start = timeline.StartTime().map(|t| t.Duration).unwrap_or(0);
            let end = timeline.EndTime().map(|t| t.Duration).unwrap_or(0);
            let position = timeline.Position().map(|t| t.Duration).unwrap_or(0);
            state.duration_ms = ((end - start) / 10_000).max(0);
            state.position_ms = ((position - start) / 10_000).clamp(0, state.duration_ms);
            state.position_at = timeline.LastUpdatedTime().map(|t| unix_ms(t.UniversalTime)).unwrap_or(0);
        }
        state.can_seek &= state.duration_ms > 0;
        state.thumbnail = self.cover_for(&session, &state);
        state
    }
}

fn unix_ms(universal_time: i64) -> i64 {
    (universal_time - 116_444_736_000_000_000) / 10_000
}

pub fn seek(position_ms: i64) -> Result<(), String> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    let manager = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()
        .and_then(|op| op.join())
        .map_err(|e| e.to_string())?;
    let (session, _) = choose_session(&manager).ok_or("nothing is playing")?;
    let start = session.GetTimelineProperties().and_then(|t| t.StartTime()).map(|t| t.Duration).unwrap_or(0);
    let accepted = session
        .TryChangePlaybackPositionAsync(start + position_ms.max(0) * 10_000)
        .and_then(|op| op.join())
        .map_err(|e| e.to_string())?;
    if accepted {
        Ok(())
    } else {
        Err("the media app does not support seeking".into())
    }
}

fn execute(manager: &GlobalSystemMediaTransportControlsSessionManager, command: MediaCommand) -> Result<(), String> {
    let (session, _) = choose_session(manager).ok_or("nothing is playing")?;
    let accepted = match command {
        MediaCommand::TogglePlayPause => session.TryTogglePlayPauseAsync(),
        MediaCommand::Pause => session.TryPauseAsync(),
        MediaCommand::Play => session.TryPlayAsync(),
        MediaCommand::Next => session.TrySkipNextAsync(),
        MediaCommand::Previous => session.TrySkipPreviousAsync(),
    }
    .and_then(|op| op.join())
    .unwrap_or(false);
    if accepted {
        Ok(())
    } else {
        Err("the media app rejected the command".into())
    }
}

fn run(app: AppHandle, rx: Receiver<Request>) {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    let mut manager: Option<GlobalSystemMediaTransportControlsSessionManager> = None;
    let mut last_sent: Option<MediaState> = None;
    let mut poller = Poller::default();
    loop {
        if manager.is_none() {
            manager = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()
                .and_then(|op| op.join())
                .ok();
        }
        match rx.recv_timeout(Duration::from_millis(1000)) {
            Ok(request) => {
                let result = match &manager {
                    Some(m) => execute(m, request.command),
                    None => Err("media service unavailable".into()),
                };
                let _ = request.reply.send(result);
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
        let state = match &manager {
            Some(m) => poller.snapshot(m),
            None => MediaState::default(),
        };
        if last_sent.as_ref() != Some(&state) {
            if let Some(latest) = LATEST.get() {
                *latest.lock() = state.clone();
            }
            let mut state = state;
            let cover_kept = state.thumbnail.is_some() && last_sent.as_ref().is_some_and(|l| l.thumbnail == state.thumbnail);
            let cover = if cover_kept { state.thumbnail.take() } else { None };
            let _ = app.emit("media:state", MediaEvent { state: &state, cover_kept });
            state.thumbnail = state.thumbnail.take().or(cover);
            last_sent = Some(state);
        }
    }
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct MediaEvent<'a> {
    #[serde(flatten)]
    state: &'a MediaState,
    cover_kept: bool,
}

pub fn start(app: AppHandle) {
    let (tx, rx) = mpsc::channel::<Request>();
    let _ = SENDER.set(parking_lot::Mutex::new(tx));
    let _ = LATEST.set(parking_lot::Mutex::new(MediaState::default()));
    std::thread::Builder::new()
        .name("lucent-media".into())
        .spawn(move || run(app, rx))
        .expect("spawn media thread");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cover_type_comes_from_its_bytes() {
        assert_eq!(image_mime(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A]), Some("image/png"));
        assert_eq!(image_mime(&[0xFF, 0xD8, 0xFF, 0xE0]), Some("image/jpeg"));
        assert_eq!(image_mime(b"RIFF\x10\x00\x00\x00WEBPVP8 "), Some("image/webp"));
        assert_eq!(image_mime(b"GIF89a"), Some("image/gif"));
        assert_eq!(image_mime(b"<svg"), None);
        assert_eq!(image_mime(&[]), None);
    }

    #[test]
    fn a_kept_cover_stays_out_of_the_media_event() {
        let state = MediaState { available: true, title: "Song".into(), ..Default::default() };
        let json = serde_json::to_value(MediaEvent { state: &state, cover_kept: true }).unwrap();
        assert_eq!(json["coverKept"], true);
        assert_eq!(json["title"], "Song");
        assert!(json["thumbnail"].is_null());
    }

    fn cand(aumid: &str, status: Status, is_current: bool) -> Candidate {
        Candidate { aumid: aumid.into(), status, is_current }
    }

    #[test]
    fn playing_beats_paused_and_current_wins_ties() {
        let sessions = [cand("chrome.exe", Status::Playing, false), cand("Spotify.exe", Status::Playing, true)];
        assert_eq!(pick_session(&sessions), Some(1));
        let paused_current = [cand("chrome.exe", Status::Playing, false), cand("Spotify.exe", Status::Paused, true)];
        assert_eq!(pick_session(&paused_current), Some(0));
    }

    #[test]
    fn winrt_time_converts_to_unix_ms() {
        assert_eq!(unix_ms(134_116_992_000_000_000), 1_767_225_600_000);
    }

    #[test]
    fn no_sessions_picks_nothing() {
        assert_eq!(pick_session(&[]), None);
    }
}
