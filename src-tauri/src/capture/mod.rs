//! Capture engine (rg.capture-engine).
//!
//! Captures the monitor under the source rectangle through Windows.Graphics.Capture
//! (via the `windows-capture` crate), crops the rectangle out of each frame and keeps
//! only the newest crop in memory. Pixels never touch the disk and never leave the
//! process. Scaling is left to the glass window's canvas: the engine hands over the
//! source pixels at 1:1 and the frontend draws them at the chosen zoom.
//!
//! Coordinates are physical pixels in the virtual-desktop space, which is what
//! `GetCursorPos` and `GetMonitorInfoW` return for a per-monitor-DPI-aware process
//! (tao declares PerMonitorV2 awareness).

pub mod pane;
pub mod track;

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use parking_lot::Mutex;
use windows::Win32::Foundation::POINT;
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromPoint, HMONITOR, MONITORINFO, MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;
use windows_capture::capture::{CaptureControl, Context, GraphicsCaptureApiHandler};
use windows_capture::frame::Frame;
use windows_capture::graphics_capture_api::InternalCaptureControl;
use windows_capture::monitor::Monitor;
use windows_capture::settings::{
    ColorFormat, CursorCaptureSettings, DirtyRegionSettings, DrawBorderSettings,
    MinimumUpdateIntervalSettings, SecondaryWindowSettings, Settings,
};

pub use pane::Pane;

/// Zoom bounds from the spec (section 6.3, capture-engine): above roughly 400 %
/// bitmap scaling visibly degrades, so higher factors are not offered.
pub const ZOOM_MIN: f32 = 1.5;
pub const ZOOM_MAX: f32 = 4.0;

/// Frame delivery cap while the source is changing. Idle cost is governed by
/// Windows.Graphics.Capture itself, which delivers nothing while the screen is static.
const MAX_FPS: u64 = 30;

/// Height of the band scanned for pane boundaries, centred on the cursor. Tall enough
/// that a block of indented code rarely fills it, short enough to stay cheap.
const PANE_BAND: i32 = 400;
/// Pane detection runs at most this often while the cursor moves (adr.rg.017) …
const PANE_SCAN_EVERY: Duration = Duration::from_millis(250);
/// … and this often while it rests: the layout under a resting cursor changes when
/// the user switches applications, which a second's delay does not hurt.
const PANE_SCAN_RESTING: Duration = Duration::from_millis(1000);
/// A pane whose edges moved less than this is the same pane: the scan is not allowed
/// to nudge the picture by a pixel or two between frames.
const PANE_JITTER: i32 = 8;
/// After a menu over the glass closes, publishing waits this long: the compositor
/// may still deliver a frame composed while the menu was up, and a still taken from
/// the menu must not carry the menu (the frame after the grace is forced through).
const HOLD_GRACE: Duration = Duration::from_millis(120);

/// A rectangle in virtual-desktop physical pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SourceRect {
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
}

impl SourceRect {
    fn centered_on(cx: i32, cy: i32, w: u32, h: u32) -> Self {
        Self {
            x: cx - (w / 2) as i32,
            y: cy - (h / 2) as i32,
            w,
            h,
        }
    }
}

/// A pane the glass is locked to by a click (adr.rg.026), as the Claude app reports it:
/// `[left, right) × [top, bottom)` in virtual-desktop physical pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct PaneFrame {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl PaneFrame {
    pub fn width(&self) -> i32 {
        self.right - self.left
    }

    pub fn height(&self) -> i32 {
        self.bottom - self.top
    }
}

/// The newest cropped frame. `seq` increases only when the pixels changed, so a
/// consumer polling with its last seen `seq` can skip redraws on a static source.
#[derive(Default)]
pub struct FrameData {
    pub seq: u64,
    pub width: u32,
    pub height: u32,
    /// RGBA8, tightly packed, `width * height * 4` bytes.
    pub rgba: Vec<u8>,
}

#[derive(Clone, Copy, Debug)]
struct MonitorGeom {
    handle: isize,
    /// The monitor's rectangle in virtual-desktop coordinates: `[left, right) × [top,
    /// bottom)`.
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

/// State shared between the capture thread and the command handlers.
struct Shared {
    /// The ticket of the capture whose frames count (`Slot`): one that was stopped or
    /// replaced publishes nothing, however late it ends. Changed with `latest` locked.
    current: AtomicU64,
    /// A buffer handed back by the reader, reused by the capture thread so a frame
    /// costs no allocation and no copy beyond the one the crop itself needs.
    spare: Mutex<Vec<u8>>,
    /// The rectangle to crop, in virtual-desktop coordinates.
    source: Mutex<SourceRect>,
    /// The monitor the running capture is attached to.
    monitor: Mutex<Option<MonitorGeom>>,
    latest: Mutex<FrameData>,
    seq: AtomicU64,
    last_hash: AtomicU64,
    /// The rectangle the last published crop came from. A rectangle that moved is new
    /// content even when the compositor reports nothing dirty inside it.
    last_rect: Mutex<Option<SourceRect>>,
    /// Frozen: hold the picture. No frame is published until this clears, so the glass
    /// keeps showing what it showed at the moment of freezing — a still, not a live
    /// view of a locked region. That is what lets a captured instruction survive the
    /// user switching to another application underneath it.
    still: AtomicBool,
    /// Set when a freeze was asked for with no frame in hand (a still restored from
    /// disk, or the glass switched on straight into Still): the next published frame
    /// becomes the still.
    freeze_after_publish: AtomicBool,
    /// A menu is open over the glass: no frame is published and the source rectangle
    /// holds, so what the user right-clicked on is what the menu's pick applies to.
    held: AtomicBool,
    /// After a hold is released, no frame is published before this instant.
    resume_at: Mutex<Option<Instant>>,
    /// `seq` at the last attach: a frame is in hand once `seq` has gone past it.
    attached_seq: AtomicU64,
    /// Follow mode with the pane lock on: the handler scans for the pane under the
    /// cursor. Off in every other state, so the scan costs nothing there.
    want_pane: AtomicBool,
    /// The cursor is over the dock. Reaching for the dock is not reading: Follow
    /// holds its source rectangle and scans nothing, as it does while the pointer is
    /// over the glass itself. Both recordings had every leap to a wide "column" with
    /// the cursor on the dock or the strip beside it.
    over_dock: AtomicBool,
    /// The lock was switched off: the column tracker forgets its column on the next
    /// scan. A pause (hover, a menu, the dock) keeps the memory, which ages by itself.
    tracker_reset: AtomicBool,
    /// The pane a click locked the glass to (adr.rg.026). While there is one, Follow's
    /// box stays inside it and the pixel detector is not consulted.
    frame: Mutex<Option<PaneFrame>>,
    /// Another application's window covers the box: the glass holds its last picture.
    covered: AtomicBool,
    /// The cursor is over a window of the Claude app with no frame locked: no pixel is
    /// guessed at there (adr.rg.026); Follow follows the cursor until a click locks.
    in_app: AtomicBool,
    /// The pane under the cursor in virtual-desktop coordinates, or none found.
    pane: Mutex<Option<Pane>>,
    /// Bumped whenever `pane` changes, so a consumer can notice without comparing.
    pane_seq: AtomicU64,
}

struct Handler {
    shared: Arc<Shared>,
    /// This capture's own ticket.
    ticket: u64,
    scratch: Vec<u8>,
    band: Vec<u8>,
    last_pane_scan: Instant,
    last_pane_cursor: (i32, i32),
    /// What the band cannot see: the furthest line over time and a lost column held
    /// (see `track`).
    tracker: track::ColumnTracker,
}

impl Handler {
    /// Scan a band around the cursor for the pane it is in (adr.rg.017). One crop of
    /// full width and `PANE_BAND` height, at most four times a second; the band is
    /// classified and dropped.
    fn scan_pane(&mut self, frame: &mut Frame, mon: MonitorGeom) {
        if self.shared.tracker_reset.swap(false, Ordering::Relaxed) {
            self.tracker.reset();
        }
        if !self.shared.want_pane.load(Ordering::Relaxed) {
            return;
        }
        let (cx, cy) = cursor_pos();
        let due = if (cx, cy) == self.last_pane_cursor {
            PANE_SCAN_RESTING
        } else {
            PANE_SCAN_EVERY
        };
        if self.last_pane_scan.elapsed() < due {
            return;
        }
        self.last_pane_scan = Instant::now();
        self.last_pane_cursor = (cx, cy);
        let fw = frame.width() as i32;
        let fh = frame.height() as i32;
        let lx = cx - mon.left;
        let ly = cy - mon.top;
        if lx < 0 || lx >= fw || ly < 0 || ly >= fh {
            return; // the cursor is on another monitor; the capture re-attaches there
        }
        // The band keeps its full height at the screen's edges by sliding onto the
        // screen rather than being cut: near the top the rows below the cursor are
        // the pane, and a clipped band would be mostly toolbar.
        let y0 = (ly - PANE_BAND / 2).max(0);
        let y1 = (y0 + PANE_BAND).min(fh);
        let y0 = (y1 - PANE_BAND).max(0);
        if y1 - y0 < 8 {
            return;
        }
        let t0 = Instant::now();
        let found = frame
            .buffer_crop(0, y0 as u32, fw as u32, y1 as u32)
            .ok()
            .and_then(|b| {
                let w = b.width() as usize;
                let h = b.height() as usize;
                let bytes = b.as_nopadding_buffer(&mut self.band);
                crate::stall::crop(t0.elapsed(), "band", w as u32, h as u32);
                pane::detect(bytes, w, h, lx, ly - y0)
            })
            .map(|p| Pane {
                x0: p.x0 + mon.left,
                x1: p.x1 + mon.left,
            });
        // The band's reading, then what the lock holds: the furthest line in memory
        // for the right edge, and a lost column held for a moment.
        let held = self.tracker.observe(found, Instant::now());
        let mut current = self.shared.pane.lock();
        let changed = match (*current, held) {
            (Some(a), Some(b)) => {
                (a.x0 - b.x0).abs() > PANE_JITTER || (a.x1 - b.x1).abs() > PANE_JITTER
            }
            (None, None) => false,
            _ => true,
        };
        if changed {
            *current = held;
            self.shared.pane_seq.fetch_add(1, Ordering::Relaxed);
        }
    }
}

impl GraphicsCaptureApiHandler for Handler {
    type Flags = (Arc<Shared>, u64);
    type Error = CaptureError;

    fn new(ctx: Context<Self::Flags>) -> Result<Self, Self::Error> {
        let (shared, ticket) = ctx.flags;
        Ok(Self {
            shared,
            ticket,
            scratch: Vec::new(),
            band: Vec::new(),
            last_pane_scan: Instant::now() - PANE_SCAN_RESTING,
            last_pane_cursor: (i32::MIN, i32::MIN),
            tracker: track::ColumnTracker::new(),
        })
    }

    fn on_frame_arrived(
        &mut self,
        frame: &mut Frame,
        _control: InternalCaptureControl,
    ) -> Result<(), Self::Error> {
        if self.shared.current.load(Ordering::Relaxed) != self.ticket {
            return Ok(());
        }
        crate::stall::frame_arrived(frame.timestamp().ok().and_then(|t| since_made(t.Duration)));
        if self.shared.still.load(Ordering::Relaxed)
            || self.shared.held.load(Ordering::Relaxed)
            || self.shared.covered.load(Ordering::Relaxed)
        {
            return Ok(());
        }
        {
            let mut resume_at = self.shared.resume_at.lock();
            if let Some(t) = *resume_at {
                if Instant::now() < t {
                    return Ok(());
                }
                *resume_at = None;
            }
        }
        let Some(mon) = *self.shared.monitor.lock() else {
            return Ok(());
        };
        self.scan_pane(frame, mon);
        let src = *self.shared.source.lock();

        // Monitor-local crop box, clamped to the frame so a rectangle hanging off the
        // edge still yields whatever part of it is on screen.
        let fw = frame.width() as i32;
        let fh = frame.height() as i32;
        let x0 = (src.x - mon.left).clamp(0, fw);
        let y0 = (src.y - mon.top).clamp(0, fh);
        let x1 = (src.x - mon.left + src.w as i32).clamp(0, fw);
        let y1 = (src.y - mon.top + src.h as i32).clamp(0, fh);
        if x1 - x0 < 2 || y1 - y0 < 2 {
            return Ok(());
        }

        // Skip the crop entirely when the compositor tells us nothing inside our box
        // changed. Cropping allocates a staging texture and copies through it, which is
        // by far the most expensive thing this handler does, and a magnifier parked over
        // a still region would otherwise pay it thirty times a second for no new pixels.
        // An empty list means "the whole frame is dirty" as far as we are concerned: the
        // API reports no regions when it cannot track them, and skipping on that would
        // freeze the glass.
        // Only while the rectangle itself has not moved: a rectangle that moved shows
        // different pixels regardless of what changed on screen, and skipping there is
        // what made the picture lag behind the cursor.
        let moved = *self.shared.last_rect.lock() != Some(src);
        if !moved {
            if let Ok(regions) = frame.dirty_regions() {
                if !regions.is_empty()
                    && !regions
                        .iter()
                        .any(|r| r.x < x1 && r.x + r.width > x0 && r.y < y1 && r.y + r.height > y0)
                {
                    return Ok(());
                }
            }
        }

        let t0 = Instant::now();
        let buffer = frame
            .buffer_crop(x0 as u32, y0 as u32, x1 as u32, y1 as u32)
            .map_err(|_| CaptureError::Frame)?;
        let w = buffer.width();
        let h = buffer.height();
        let bytes = buffer.as_nopadding_buffer(&mut self.scratch);

        // Skip the publish when nothing changed: a hash of every byte of the crop. The
        // stall log counts it in with the crop.
        let hash = crop_hash(bytes);
        crate::stall::crop(t0.elapsed(), "box", w, h);
        if !moved && hash == self.shared.last_hash.load(Ordering::Relaxed) {
            return Ok(());
        }
        // Asked again with the picture locked: this capture may have been stopped or
        // replaced while it cropped.
        let mut latest = self.shared.latest.lock();
        if self.shared.current.load(Ordering::Relaxed) != self.ticket {
            return Ok(());
        }
        self.shared.last_hash.store(hash, Ordering::Relaxed);
        *self.shared.last_rect.lock() = Some(src);

        let seq = self.shared.seq.fetch_add(1, Ordering::Relaxed) + 1;
        if self
            .shared
            .freeze_after_publish
            .swap(false, Ordering::Relaxed)
        {
            self.shared.still.store(true, Ordering::Relaxed);
        }
        latest.seq = seq;
        latest.width = w;
        latest.height = h;
        latest.rgba.clear();
        latest.rgba.extend_from_slice(bytes);
        crate::stall::frame_published();
        Ok(())
    }
}

/// How long ago the compositor made a frame whose `SystemRelativeTime` is `made`
/// (100 ns units on the performance counter's clock); none when the clock cannot be read
/// or the timestamp is ahead of it.
fn since_made(made: i64) -> Option<Duration> {
    use windows::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};
    let (mut now, mut freq) = (0i64, 0i64);
    // SAFETY: both fill a plain integer and have no other preconditions.
    unsafe {
        QueryPerformanceCounter(&mut now).ok()?;
        QueryPerformanceFrequency(&mut freq).ok()?;
    }
    if freq <= 0 {
        return None;
    }
    let now_100ns = (now as i128 * 10_000_000 / freq as i128) as i64;
    let ahead = now_100ns.checked_sub(made)?;
    (ahead >= 0).then(|| Duration::from_nanos(ahead as u64 * 100))
}

/// A hash of every byte of a crop, eight at a time. Each step is a bijection of the
/// state (xor, multiply by an odd constant, rotate), so a crop that differs from the
/// last in one place always hashes differently.
///
/// It used to sample 4096 bytes of the crop, one byte in 250 for a crop of a megabyte.
/// A typed character changes only its inked pixels, a hundred-odd bytes, and those
/// often held no sampled byte: in an 8x16 cell a quarter inked, about two samples fall
/// in the cell and each lands on ink one time in four, so about half the characters
/// went unseen. The frame that showed such a character was never published, and the
/// glass caught up only when a later change touched a sampled byte. That was the
/// owner's report of 29.9.2026: text typed into Claude's input appears in the glass in
/// bursts while the input shows it at once; the stall log had every stage fast and
/// `published` far below `arrived`. A whole pass over a crop of a megabyte is a
/// fraction of a millisecond.
fn crop_hash(bytes: &[u8]) -> u64 {
    const K: u64 = 0x0100_0000_01b3;
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut words = bytes.chunks_exact(8);
    for c in &mut words {
        let mut a = [0u8; 8];
        a.copy_from_slice(c);
        h = (h ^ u64::from_le_bytes(a)).wrapping_mul(K).rotate_left(29);
    }
    for b in words.remainder() {
        h = (h ^ *b as u64).wrapping_mul(K).rotate_left(29);
    }
    h ^ bytes.len() as u64
}

#[derive(Debug)]
pub enum CaptureError {
    /// Windows.Graphics.Capture could not be started on the target monitor.
    Start(String),
    /// A frame could not be read.
    Frame,
    /// No monitor contains the requested point.
    NoMonitor,
}

impl std::fmt::Display for CaptureError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Start(e) => write!(f, "capture could not start: {e}"),
            Self::Frame => f.write_str("frame could not be read"),
            Self::NoMonitor => f.write_str("no monitor at that position"),
        }
    }
}

/// How the source rectangle is chosen each tick.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "mode", rename_all = "lowercase")]
pub enum Mode {
    /// The window stays put; the source rectangle follows the cursor.
    Follow,
    /// The window stays put; the rectangle is locked and wheel scrolling moves it.
    Frozen,
    /// The window itself rides on the cursor, showing what is under it — the classic
    /// magnifier lens. Clicks pass through to whatever is beneath.
    Lens,
}

/// The engine: owns the running capture and the shared state.
pub struct Engine {
    shared: Arc<Shared>,
    /// False while the glass is hidden. A hidden magnifier has nothing to show, so it
    /// holds no capture session and reads no pixels.
    enabled: Mutex<bool>,
    slot: Arc<Mutex<Slot<Capture>>>,
    view: Mutex<View>,
    /// The last start of a capture: when, and why it failed if it did.
    attempt: Arc<Mutex<Attempt>>,
}

/// How long the main thread waits for a capture to end. It takes milliseconds; one that
/// takes longer (a graphics driver that does not answer) ends in its own time, and the
/// app does not hang with it.
const STOP_WAIT: Duration = Duration::from_secs(1);
/// A capture that ended by itself or would not start is started again this often.
const ATTACH_RETRY: Duration = Duration::from_secs(2);
/// A start that takes longer than this leaves a line.
const START_SLOW: Duration = Duration::from_secs(1);
/// A start that has not answered in this long is said to the user; it is waited for all
/// the same, since a second one would wait behind the same driver.
const START_ANSWER: Duration = Duration::from_secs(5);

type Capture = CaptureControl<Handler, CaptureError>;

#[derive(Default)]
struct Attempt {
    at: Option<Instant>,
    /// Why the last start that answered failed. It stands until one succeeds, so the
    /// glass's message does not blink at every retry.
    failed: Option<String>,
    /// The start going on has been written down as not answering.
    told: bool,
}

/// The capture's life, one at a time. Starting one takes 80-100 ms, or as long as a
/// graphics driver likes, and runs on a thread of its own; the main thread only moves
/// this machine:
///
/// ```text
///   Idle     -- begin  --> Starting
///   Starting -- landed --> Running
///   Starting -- failed --> Idle
///   Running  -- begin  --> Starting  (another monitor, or it ended by itself: the old
///                                     one goes to the starting thread, which ends it
///                                     first)
///   any      -- stop   --> Idle
/// ```
///
/// - A `begin` while one is starting does nothing: it lands, and the next tick sees
///   whether it is on the right monitor.
/// - A `stop` while one is starting waits for nothing. Every `begin` and `stop` takes a
///   new ticket, so the start that lands later finds its ticket gone and ends itself;
///   until then its frames are not published (`Shared::current`).
/// - Switched on again meanwhile, a new start runs beside the abandoned one, under its
///   own ticket.
struct Slot<C> {
    ticket: u64,
    state: SlotState<C>,
}

enum SlotState<C> {
    Idle,
    Starting(Instant),
    Running(C),
}

impl<C> Slot<C> {
    fn new() -> Self {
        Self {
            ticket: 0,
            state: SlotState::Idle,
        }
    }

    /// Start one: its ticket, and the running one it replaces. None while one starts.
    fn begin(&mut self, now: Instant) -> Option<(u64, Option<C>)> {
        if self.starting().is_some() {
            return None;
        }
        self.ticket += 1;
        match std::mem::replace(&mut self.state, SlotState::Starting(now)) {
            SlotState::Running(old) => Some((self.ticket, Some(old))),
            _ => Some((self.ticket, None)),
        }
    }

    /// The start with `ticket` succeeded. Handed back when nobody waits for it any more:
    /// the caller ends it.
    fn landed(&mut self, ticket: u64, c: C) -> Option<C> {
        if self.ticket != ticket {
            return Some(c);
        }
        self.state = SlotState::Running(c);
        None
    }

    /// The start with `ticket` failed; whether anyone still waited for it.
    fn failed(&mut self, ticket: u64) -> bool {
        let ours = self.ticket == ticket;
        if ours {
            self.state = SlotState::Idle;
        }
        ours
    }

    /// Nothing runs from here on: the running one, for the caller to end.
    fn stop(&mut self) -> Option<C> {
        self.ticket += 1;
        match std::mem::replace(&mut self.state, SlotState::Idle) {
            SlotState::Running(c) => Some(c),
            _ => None,
        }
    }

    fn starting(&self) -> Option<Instant> {
        match self.state {
            SlotState::Starting(since) => Some(since),
            _ => None,
        }
    }

    fn running(&self) -> Option<&C> {
        match &self.state {
            SlotState::Running(c) => Some(c),
            _ => None,
        }
    }
}

/// The starting thread: end the capture this one replaces, start it, hand it over.
fn start_capture(
    shared: Arc<Shared>,
    slot: Arc<Mutex<Slot<Capture>>>,
    attempt: Arc<Mutex<Attempt>>,
    (ticket, old): (u64, Option<Capture>),
    monitor: isize,
) {
    if let Some(old) = old {
        end_capture(old);
    }
    let current = slot.lock().ticket;
    if current != ticket {
        return; // switched off meanwhile
    }
    let t0 = Instant::now();
    let settings = Settings::new(
        Monitor::from_raw_hmonitor(monitor as *mut std::ffi::c_void),
        CursorCaptureSettings::WithoutCursor,
        DrawBorderSettings::WithoutBorder,
        SecondaryWindowSettings::Default,
        MinimumUpdateIntervalSettings::Custom(Duration::from_millis(1000 / MAX_FPS)),
        DirtyRegionSettings::ReportOnly,
        ColorFormat::Rgba8,
        (Arc::clone(&shared), ticket),
    );
    let started = Handler::start_free_threaded(settings);
    if t0.elapsed() >= START_SLOW {
        crate::stall::note("capture", format!("start ms={}", t0.elapsed().as_millis()));
    }
    let unwanted = {
        let mut slot = slot.lock();
        match started {
            Ok(c) => {
                let unwanted = slot.landed(ticket, c);
                if unwanted.is_none() {
                    attempt.lock().failed = None;
                }
                unwanted
            }
            Err(e) => {
                if slot.failed(ticket) {
                    *shared.monitor.lock() = None;
                    attempt.lock().failed = Some(format!("{e:?}"));
                }
                None
            }
        }
    };
    if let Some(c) = unwanted {
        end_capture(c);
    }
}

/// What a tick does about the capture.
#[derive(Debug, PartialEq, Eq)]
enum Due {
    /// It runs on the right monitor.
    No,
    Now,
    /// It is broken and was started a moment ago: not again yet.
    Wait,
}

/// `broken`: the capture ended by itself (a frame could not be read, the monitor went)
/// or the last start failed. Without this the glass kept its last picture for good, with
/// nothing to say so, until it was switched off and on.
fn attach_due(
    running: Option<isize>,
    wanted: isize,
    broken: bool,
    since_attempt: Option<Duration>,
) -> Due {
    if !broken {
        if running == Some(wanted) {
            Due::No
        } else {
            Due::Now
        }
    } else if since_attempt.is_some_and(|d| d < ATTACH_RETRY) {
        Due::Wait
    } else {
        Due::Now
    }
}

/// End a capture, waiting for its thread no longer than `STOP_WAIT`. It publishes
/// nothing from here on, whether or not its thread has ended.
fn end_capture(c: Capture) {
    c.halt_handle().store(true, Ordering::Relaxed);
    let (tx, rx) = std::sync::mpsc::channel();
    let spawned = std::thread::Builder::new()
        .name("reviewglass-capture-stop".into())
        .spawn(move || {
            let _ = c.stop();
            let _ = tx.send(());
        });
    if spawned.is_ok() && rx.recv_timeout(STOP_WAIT).is_err() {
        crate::stall::note("capture", format!("stop ms=>{}", STOP_WAIT.as_millis()));
    }
}

/// What the glass wants to show: its own size in physical pixels and the zoom.
#[derive(Clone, Copy, Debug)]
struct View {
    width_px: u32,
    height_px: u32,
    zoom: f32,
    mode: Mode,
    /// Origin of the frozen rectangle (only meaningful in `Mode::Frozen`).
    frozen_origin: (i32, i32),
    /// The pointer is over the glass. While following, the source holds still so the
    /// picture does not jump to "what is under the glass" the moment the user reaches
    /// for a control.
    hovered: bool,
    /// Follow tracks the cursor vertically only and holds the detected pane
    /// horizontally (adr.rg.017).
    pane_lock: bool,
}

impl Default for Engine {
    fn default() -> Self {
        Self::new()
    }
}

impl Engine {
    pub fn new() -> Self {
        Self {
            // Off until the glass is shown: a page that is up before `setup` runs asks
            // for frames, and must not start a capture for a hidden glass.
            enabled: Mutex::new(false),
            shared: Arc::new(Shared {
                current: AtomicU64::new(0),
                spare: Mutex::new(Vec::new()),
                last_rect: Mutex::new(None),
                still: AtomicBool::new(false),
                freeze_after_publish: AtomicBool::new(false),
                held: AtomicBool::new(false),
                resume_at: Mutex::new(None),
                attached_seq: AtomicU64::new(0),
                want_pane: AtomicBool::new(false),
                over_dock: AtomicBool::new(false),
                tracker_reset: AtomicBool::new(false),
                frame: Mutex::new(None),
                covered: AtomicBool::new(false),
                in_app: AtomicBool::new(false),
                pane: Mutex::new(None),
                pane_seq: AtomicU64::new(0),
                source: Mutex::new(SourceRect {
                    x: 0,
                    y: 0,
                    w: 2,
                    h: 2,
                }),
                monitor: Mutex::new(None),
                latest: Mutex::new(FrameData::default()),
                seq: AtomicU64::new(0),
                last_hash: AtomicU64::new(0),
            }),
            slot: Arc::new(Mutex::new(Slot::new())),
            attempt: Arc::new(Mutex::new(Attempt::default())),
            view: Mutex::new(View {
                width_px: 640,
                height_px: 240,
                zoom: 2.0,
                mode: Mode::Follow,
                frozen_origin: (0, 0),
                hovered: false,
                pane_lock: false,
            }),
        }
    }

    /// Update the glass geometry and zoom. Zoom is clamped, never rejected.
    pub fn set_view(&self, width_px: u32, height_px: u32, zoom: f32) -> f32 {
        let zoom = if zoom.is_finite() {
            zoom.clamp(ZOOM_MIN, ZOOM_MAX)
        } else {
            2.0
        };
        let mut v = self.view.lock();
        v.width_px = width_px.max(2);
        v.height_px = height_px.max(2);
        v.zoom = zoom;
        zoom
    }

    /// The glass page is loading again after its process died: back to the user's own
    /// zoom, and no pointer known over the glass.
    pub fn reset_page(&self, zoom: f32) {
        let mut v = self.view.lock();
        v.zoom = zoom.clamp(ZOOM_MIN, ZOOM_MAX);
        v.hovered = false;
    }

    pub fn zoom(&self) -> f32 {
        self.view.lock().zoom
    }

    pub fn mode(&self) -> Mode {
        self.view.lock().mode
    }

    /// Freeze on the current source rectangle, or resume following the cursor. A still
    /// that holds its picture stays that picture when Still is asked for again: the
    /// dock's button on a glass that was switched off brings the captured still back, as
    /// the RG mark does, and never replaces it with a new one (adr.rg.012).
    pub fn set_mode(&self, mode: Mode) {
        let mut v = self.view.lock();
        if mode == Mode::Frozen && v.mode == Mode::Frozen && self.is_still() {
            return;
        }
        if mode == Mode::Frozen && v.mode != Mode::Frozen {
            let s = *self.shared.source.lock();
            v.frozen_origin = (s.x, s.y);
        }
        v.mode = mode;
        drop(v);
        if mode == Mode::Frozen {
            self.freeze();
        } else {
            // Leaving a still forces the next frame through, whatever the dirty
            // regions say, so the picture goes live again immediately. A freeze that
            // was still waiting for its frame is cancelled with it, or the next frame
            // to arrive would freeze a glass that is following.
            self.shared.still.store(false, Ordering::Relaxed);
            self.shared
                .freeze_after_publish
                .store(false, Ordering::Relaxed);
            *self.shared.last_rect.lock() = None;
        }
    }

    /// Become a still. With a frame of the running capture in hand the picture holds
    /// at once: it is the picture the user is looking at. Without one (the glass
    /// switched on straight into Still from the dock, or a still restored from disk)
    /// holding at once would hold nothing and the glass would stay black, so one frame
    /// is let through and the hold starts after it.
    fn freeze(&self) {
        if self.frame_in_hand() {
            self.shared.still.store(true, Ordering::Relaxed);
            self.shared
                .freeze_after_publish
                .store(false, Ordering::Relaxed);
        } else {
            self.shared.still.store(false, Ordering::Relaxed);
            self.shared
                .freeze_after_publish
                .store(true, Ordering::Relaxed);
        }
    }

    /// The capture is running and has published at least one frame since it attached.
    fn frame_in_hand(&self) -> bool {
        self.shared.monitor.lock().is_some()
            && self.shared.seq.load(Ordering::Relaxed)
                > self.shared.attached_seq.load(Ordering::Relaxed)
    }

    pub fn is_still(&self) -> bool {
        self.shared.still.load(Ordering::Relaxed)
    }

    /// Restore a frozen rectangle from persisted state.
    pub fn freeze_at(&self, x: i32, y: i32) {
        let mut v = self.view.lock();
        v.mode = Mode::Frozen;
        v.frozen_origin = (x, y);
        drop(v);
        self.freeze();
    }

    /// A menu opened over the glass (or the dock). Until it closes no frame is
    /// published, the source rectangle holds and the lens does not ride: what the
    /// user right-clicked on is what the menu's pick applies to, and the menu stays
    /// where it opened instead of having to be chased.
    pub fn hold(&self) {
        self.shared.held.store(true, Ordering::Relaxed);
    }

    /// The menu closed. Publishing resumes after `HOLD_GRACE`, and the frame after it
    /// is forced through: the picture may have changed under the menu. A freeze picked
    /// from the menu lands before the grace is over and keeps the frame from before
    /// the menu opened.
    pub fn release(&self) {
        *self.shared.resume_at.lock() = Some(Instant::now() + HOLD_GRACE);
        *self.shared.last_rect.lock() = None;
        self.shared.held.store(false, Ordering::Relaxed);
    }

    pub fn is_held(&self) -> bool {
        self.shared.held.load(Ordering::Relaxed)
    }

    pub fn set_hovered(&self, hovered: bool) {
        self.view.lock().hovered = hovered;
    }

    /// The cursor entered or left the dock (reported by the rider thread, which
    /// watches the cursor anyway).
    pub fn set_over_dock(&self, over: bool) {
        self.shared.over_dock.store(over, Ordering::Relaxed);
    }

    pub fn set_pane_lock(&self, lock: bool) {
        self.view.lock().pane_lock = lock;
        if !lock {
            // A lock switched off forgets its pane: the next lock starts from a scan.
            self.shared.tracker_reset.store(true, Ordering::Relaxed);
            let mut p = self.shared.pane.lock();
            if p.take().is_some() {
                self.shared.pane_seq.fetch_add(1, Ordering::Relaxed);
            }
        }
    }

    /// Lock Follow to a pane (adr.rg.026), or release it. The pane's columns become the
    /// engine's pane, so Fit and the finder follow it as they follow a detected one; a
    /// release forgets the pane and lets the detector start afresh.
    pub fn set_frame(&self, frame: Option<PaneFrame>) {
        let before = std::mem::replace(&mut *self.shared.frame.lock(), frame);
        if before == frame {
            return;
        }
        if frame.is_none() {
            self.shared.covered.store(false, Ordering::Relaxed);
            self.shared.tracker_reset.store(true, Ordering::Relaxed);
        }
        let pane = frame.map(|f| Pane {
            x0: f.left,
            x1: f.right,
        });
        let mut p = self.shared.pane.lock();
        if *p != pane {
            *p = pane;
            self.shared.pane_seq.fetch_add(1, Ordering::Relaxed);
        }
    }

    /// The pane a click locked the glass to, if any.
    pub fn frame(&self) -> Option<PaneFrame> {
        *self.shared.frame.lock()
    }

    /// Another application's window covers the box (or the app is minimised): hold.
    pub fn set_covered(&self, covered: bool) {
        self.shared.covered.store(covered, Ordering::Relaxed);
    }

    pub fn is_covered(&self) -> bool {
        self.shared.covered.load(Ordering::Relaxed)
    }

    /// The cursor is over a window of the Claude app (and no frame is locked).
    pub fn set_in_app(&self, in_app: bool) {
        self.shared.in_app.store(in_app, Ordering::Relaxed);
    }

    /// The pane under the cursor, virtual-desktop coordinates; none when the lock is
    /// off or nothing was found.
    pub fn pane(&self) -> Option<Pane> {
        *self.shared.pane.lock()
    }

    /// Changes whenever `pane()` would answer differently.
    pub fn pane_seq(&self) -> u64 {
        self.shared.pane_seq.load(Ordering::Relaxed)
    }

    /// Scroll the frozen rectangle by a delta in source pixels. No-op while following.
    pub fn scroll(&self, dx: i32, dy: i32) {
        let mut v = self.view.lock();
        if v.mode == Mode::Frozen {
            v.frozen_origin.0 += dx;
            v.frozen_origin.1 += dy;
        }
    }

    pub fn source(&self) -> SourceRect {
        *self.shared.source.lock()
    }

    /// Turn capture on or off. Turning it off releases the capture session; the next
    /// tick after it is turned back on attaches a fresh one.
    pub fn set_enabled(&self, enabled: bool) {
        let changed = {
            let mut e = self.enabled.lock();
            let changed = *e != enabled;
            *e = enabled;
            changed
        };
        if changed && !enabled {
            self.stop();
        }
    }

    pub fn is_enabled(&self) -> bool {
        *self.enabled.lock()
    }

    /// Recompute the source rectangle and (re)attach the capture to the monitor
    /// under it. Called from the glass's poll loop, so it runs a few times a second.
    /// A no-op while disabled. The capture itself starts on a thread of its own (`Slot`);
    /// a failure is the answer of a later tick.
    pub fn tick(&self) -> Result<(), CaptureError> {
        // On its way out the app has stopped the capture for good: a poll still in the
        // queue must not start another, with nobody left to end it before the exit.
        if !self.is_enabled() || crate::shutting_down() {
            return Ok(());
        }
        let v = *self.view.lock();
        let src_w = ((v.width_px as f32 / v.zoom).round() as u32).max(2);
        let src_h = ((v.height_px as f32 / v.zoom).round() as u32).max(2);

        let held = self.shared.held.load(Ordering::Relaxed);
        let over_dock = self.shared.over_dock.load(Ordering::Relaxed);
        let frame = if v.mode == Mode::Follow {
            self.frame()
        } else {
            None
        };
        // Follow holds while the pointer is over the glass or the dock; every mode holds
        // while a menu is open. A window of another application over the box does not
        // hold the box, only the picture (nothing is published while covered): a held
        // box never left the window that covered it, and the glass stayed stuck (the
        // live check of 28.9.2026, the taskbar under a box held at the click).
        let hold = held || (v.mode == Mode::Follow && (v.hovered || over_dock));
        // Inside the Claude app the pane comes from the app, never from pixels.
        let in_app = self.shared.in_app.load(Ordering::Relaxed);
        let want_pane =
            v.mode == Mode::Follow && v.pane_lock && !hold && frame.is_none() && !in_app;
        self.shared.want_pane.store(want_pane, Ordering::Relaxed);
        let pane = if want_pane { self.pane() } else { None };

        let rect = match v.mode {
            Mode::Follow | Mode::Lens if hold => {
                // Hold the last rectangle; only its size may change (zoom).
                let s = *self.shared.source.lock();
                SourceRect {
                    x: s.x + (s.w as i32 - src_w as i32) / 2,
                    y: s.y + (s.h as i32 - src_h as i32) / 2,
                    w: src_w,
                    h: src_h,
                }
            }
            Mode::Follow if frame.is_some() => {
                // Locked to a pane by a click: the box follows the cursor and stays
                // inside the pane's frame.
                let f = frame.unwrap_or(PaneFrame {
                    left: 0,
                    top: 0,
                    right: 0,
                    bottom: 0,
                });
                inside(f, cursor_pos(), src_w, src_h)
            }
            Mode::Follow if pane.is_some() => {
                // Locked to the pane: the cursor sets the row, the pane sets the
                // column. A pane wider than the source shows its left part, where a
                // line of code begins; a narrower one sits centred.
                let p = pane.unwrap_or(Pane { x0: 0, x1: 0 });
                let (_, cy) = cursor_pos();
                pane_rect(p, cy, src_w, src_h)
            }
            Mode::Follow | Mode::Lens => {
                let (cx, cy) = cursor_pos();
                SourceRect::centered_on(cx, cy, src_w, src_h)
            }
            Mode::Frozen => SourceRect {
                x: v.frozen_origin.0,
                y: v.frozen_origin.1,
                w: src_w,
                h: src_h,
            },
        };
        let center = (rect.x + (rect.w / 2) as i32, rect.y + (rect.h / 2) as i32);
        let geom = monitor_at(center).ok_or(CaptureError::NoMonitor)?;
        // On its monitor, whole: a box hanging off the edge was cropped to what was on
        // screen, and the smaller picture was drawn stretched over the whole glass.
        let rect = if v.mode == Mode::Frozen {
            rect
        } else {
            onto_monitor(rect, geom)
        };
        *self.shared.source.lock() = rect;

        let running = {
            let mut on = self.shared.monitor.lock();
            // The same monitor may have moved or changed size (another one unplugged).
            if let Some(m) = on.as_mut().filter(|m| m.handle == geom.handle) {
                *m = geom;
            }
            on.map(|m| m.handle)
        };
        let (starting, ended) = {
            let slot = self.slot.lock();
            let ended = slot.running().is_some_and(|c| c.is_finished());
            (slot.starting(), ended)
        };
        if let Some(since) = starting {
            return self.while_starting(since.elapsed());
        }
        let (since, failed) = {
            let a = self.attempt.lock();
            (a.at.map(|t| t.elapsed()), a.failed.clone())
        };
        match attach_due(running, geom.handle, ended || failed.is_some(), since) {
            Due::No => Ok(()),
            Due::Now => {
                if ended {
                    crate::stall::note("capture", "ended by itself; starting it again");
                }
                self.attach(geom);
                self.while_starting(Duration::ZERO)
            }
            Due::Wait => Err(CaptureError::Start(
                failed.unwrap_or_else(|| "it ended; trying again".into()),
            )),
        }
    }

    /// What the glass is told while a capture starts: why the start before it failed, or
    /// that this one does not answer. Neither, and it goes on waiting for its picture.
    fn while_starting(&self, waited: Duration) -> Result<(), CaptureError> {
        let mut a = self.attempt.lock();
        if waited >= START_ANSWER {
            if !std::mem::replace(&mut a.told, true) {
                crate::stall::note("capture", format!("start ms=>{}", START_ANSWER.as_millis()));
            }
            return Err(CaptureError::Start(
                "the graphics driver does not answer; still waiting".into(),
            ));
        }
        match &a.failed {
            Some(why) => Err(CaptureError::Start(why.clone())),
            None => Ok(()),
        }
    }

    /// Start a capture of `geom`, in place of the one running if any. Nothing here waits:
    /// see `Slot` for what may happen before it runs.
    fn attach(&self, geom: MonitorGeom) {
        let begun = {
            let mut slot = self.slot.lock();
            let Some(begun) = slot.begin(Instant::now()) else {
                return;
            };
            // With the picture locked: a frame of the capture before is published wholly
            // before this, or not at all.
            let _latest = self.shared.latest.lock();
            self.shared.current.store(begun.0, Ordering::Relaxed);
            *self.shared.monitor.lock() = Some(geom);
            self.shared.last_hash.store(0, Ordering::Relaxed);
            *self.shared.last_rect.lock() = None;
            self.shared
                .attached_seq
                .store(self.shared.seq.load(Ordering::Relaxed), Ordering::Relaxed);
            begun
        };
        {
            let mut a = self.attempt.lock();
            a.at = Some(Instant::now());
            a.told = false;
        }
        let ticket = begun.0;
        let (shared, slot, attempt) = (
            Arc::clone(&self.shared),
            Arc::clone(&self.slot),
            Arc::clone(&self.attempt),
        );
        let spawned = std::thread::Builder::new()
            .name("reviewglass-capture-start".into())
            .spawn(move || start_capture(shared, slot, attempt, begun, geom.handle));
        if let Err(e) = spawned {
            let waited_for = self.slot.lock().failed(ticket);
            if waited_for {
                *self.shared.monitor.lock() = None;
                self.attempt.lock().failed = Some(e.to_string());
            }
        }
    }

    /// Take the newest frame if it is newer than `since`; `None` when unchanged.
    ///
    /// The pixel buffer is moved out rather than copied, and the reader's previous
    /// allocation is left behind for the capture thread to refill, so a frame costs no
    /// copy beyond the crop itself. A frame the reader took is gone from the engine until
    /// it is handed back (`recycle`): a second call meanwhile yields `None`, which the
    /// glass treats as "unchanged" and leaves its canvas alone.
    pub fn frame_since(&self, since: u64) -> Option<(u64, u32, u32, Vec<u8>)> {
        let mut latest = self.shared.latest.lock();
        if latest.seq == 0 || latest.seq == since || latest.rgba.is_empty() {
            return None;
        }
        let mut taken = std::mem::take(&mut *self.shared.spare.lock());
        taken.clear();
        std::mem::swap(&mut latest.rgba, &mut taken);
        Some((latest.seq, latest.width, latest.height, taken))
    }

    /// Hand a frame's buffer back, its pixels untouched. While no newer frame has come it
    /// is the newest one still, and is kept as that: a page that asks from the start (it
    /// was reloaded, see `revive`) gets the picture again, which a still or a screen
    /// where nothing changes would never send a second time. Otherwise the capture
    /// thread refills it; keeping the larger of the two allocations is what makes a
    /// steady stream of frames allocation-free.
    pub fn recycle(&self, mut buf: Vec<u8>) {
        {
            let mut latest = self.shared.latest.lock();
            if latest.rgba.is_empty() && buf.len() == (latest.width * latest.height * 4) as usize {
                std::mem::swap(&mut latest.rgba, &mut buf);
            }
        }
        let mut spare = self.shared.spare.lock();
        if spare.capacity() < buf.capacity() {
            *spare = buf;
        }
    }

    pub fn stop(&self) {
        let running = {
            let mut slot = self.slot.lock();
            let running = slot.stop();
            let _latest = self.shared.latest.lock();
            self.shared.current.store(slot.ticket, Ordering::Relaxed);
            running
        };
        if let Some(c) = running {
            end_capture(c);
        }
        *self.shared.monitor.lock() = None;
        // Switched on again, it starts at once.
        *self.attempt.lock() = Attempt::default();
    }
}

/// A source rectangle moved (not cut) onto its monitor, so every pixel it asks for is
/// on screen. Larger than the monitor on an axis, it starts at the monitor's edge there.
fn onto_monitor(r: SourceRect, m: MonitorGeom) -> SourceRect {
    let axis = |v: i32, len: u32, lo: i32, hi: i32| {
        if len as i32 >= hi - lo {
            lo
        } else {
            v.clamp(lo, hi - len as i32)
        }
    };
    SourceRect {
        x: axis(r.x, r.w, m.left, m.right),
        y: axis(r.y, r.h, m.top, m.bottom),
        w: r.w,
        h: r.h,
    }
}

/// The box for a Follow locked to a frame (adr.rg.026): centred on the cursor and
/// clamped inside the frame, so a cursor outside leaves the box at the nearest edge.
/// A box wider (or taller) than the frame sits centred on it on that axis.
fn inside(f: PaneFrame, (cx, cy): (i32, i32), w: u32, h: u32) -> SourceRect {
    let axis = |c: i32, lo: i32, hi: i32, len: u32| {
        let len = len as i32;
        if len >= hi - lo {
            lo - (len - (hi - lo)) / 2
        } else {
            (c - len / 2).clamp(lo, hi - len)
        }
    };
    SourceRect {
        x: axis(cx, f.left, f.right, w),
        y: axis(cy, f.top, f.bottom, h),
        w,
        h,
    }
}

/// The source rectangle for a pane-locked Follow: row from the cursor, column from
/// the pane. A pane wider than the source shows its left part, where a line begins;
/// a narrower one sits centred in the source.
fn pane_rect(p: Pane, cy: i32, src_w: u32, src_h: u32) -> SourceRect {
    let pw = p.width() as i32;
    let x = if pw >= src_w as i32 {
        p.x0
    } else {
        p.x0 - (src_w as i32 - pw) / 2
    };
    SourceRect {
        x,
        y: cy - (src_h / 2) as i32,
        w: src_w,
        h: src_h,
    }
}

/// The cursor in virtual-desktop physical pixels.
pub fn cursor_pos() -> (i32, i32) {
    let mut p = POINT::default();
    // SAFETY: GetCursorPos writes into a valid POINT.
    unsafe {
        let _ = GetCursorPos(&mut p);
    }
    (p.x, p.y)
}

fn monitor_at((x, y): (i32, i32)) -> Option<MonitorGeom> {
    // SAFETY: plain Win32 queries with valid out-pointers; DEFAULTTONEAREST never
    // returns a null handle while at least one monitor exists.
    unsafe {
        let h: HMONITOR = MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST);
        if h.is_invalid() {
            return None;
        }
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !GetMonitorInfoW(h, &mut info).as_bool() {
            return None;
        }
        let r = info.rcMonitor;
        Some(MonitorGeom {
            handle: h.0 as isize,
            left: r.left,
            top: r.top,
            right: r.right,
            bottom: r.bottom,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disabled_engine_does_not_tick() {
        let e = Engine::new();
        // Off from the start: a page up before `setup` starts no capture.
        assert!(!e.is_enabled());
        // Disabled, tick is a no-op and never reports "no monitor at that position".
        assert!(e.tick().is_ok());
    }

    #[test]
    fn a_broken_capture_is_started_again_but_not_at_every_poll() {
        let ago = |ms| Some(Duration::from_millis(ms));
        assert_eq!(attach_due(Some(1), 1, false, ago(10)), Due::No);
        // First start, and another monitor: at once.
        assert_eq!(attach_due(None, 1, false, None), Due::Now);
        assert_eq!(attach_due(Some(1), 2, false, ago(10)), Due::Now);
        // Ended or failed: once now, then only after the wait.
        assert_eq!(attach_due(Some(1), 1, true, ago(60_000)), Due::Now);
        assert_eq!(attach_due(Some(1), 1, true, ago(100)), Due::Wait);
        assert_eq!(attach_due(None, 1, true, ago(100)), Due::Wait);
        assert_eq!(attach_due(None, 1, true, ago(2_000)), Due::Now);
    }

    #[test]
    fn one_capture_starts_at_a_time() {
        let (mut s, t) = (Slot::new(), Instant::now());
        let (first, old) = s.begin(t).expect("idle: it starts");
        assert_eq!(old, None);
        // Every tick asks until it lands.
        assert!(s.begin(t).is_none());
        assert_eq!(s.starting(), Some(t));
        assert_eq!(s.landed(first, "a"), None);
        assert_eq!((s.running(), s.starting()), (Some(&"a"), None));
        // Another monitor: the running one goes to the start, which ends it.
        let (second, old) = s.begin(t).unwrap();
        assert_eq!(old, Some("a"));
        assert_ne!(first, second);
        assert_eq!(s.running(), None);
    }

    #[test]
    fn a_stop_during_a_start_leaves_nothing_running() {
        let (mut s, t) = (Slot::new(), Instant::now());
        let (ticket, _) = s.begin(t).unwrap();
        assert_eq!(s.stop(), None, "nothing to wait for");
        assert_ne!(s.ticket, ticket, "its frames do not count");
        assert_eq!(s.landed(ticket, "late"), Some("late"), "to be ended");
        assert!(s.running().is_none() && s.starting().is_none());
    }

    #[test]
    fn off_and_on_during_a_start_keeps_the_newer_one() {
        let (mut s, t) = (Slot::new(), Instant::now());
        let (one, _) = s.begin(t).unwrap();
        s.stop();
        let (two, _) = s.begin(t).expect("switched on again, it starts at once");
        // The abandoned one lands or fails first, and changes nothing.
        assert_eq!(s.landed(one, "one"), Some("one"));
        assert!(!s.failed(one));
        assert_eq!(s.starting(), Some(t));
        assert_eq!(s.landed(two, "two"), None);
        // Or last.
        assert_eq!(s.landed(one, "one"), Some("one"));
        assert_eq!(s.running(), Some(&"two"));
        assert_eq!(s.stop(), Some("two"));
    }

    #[test]
    fn a_failed_start_may_be_tried_again() {
        let (mut s, t) = (Slot::<()>::new(), Instant::now());
        let (ticket, _) = s.begin(t).unwrap();
        assert!(s.failed(ticket));
        assert!(s.starting().is_none());
        assert!(s.begin(t).is_some());
    }

    #[test]
    fn a_retry_keeps_saying_why_the_last_start_failed() {
        let e = Engine::new();
        assert!(e.while_starting(Duration::ZERO).is_ok());
        e.attempt.lock().failed = Some("no".into());
        assert!(e.while_starting(Duration::ZERO).is_err());
        // Switched off and on: a clean start.
        e.stop();
        assert!(e.while_starting(Duration::ZERO).is_ok());
    }

    #[test]
    fn frame_is_taken_once() {
        let e = Engine::new();
        {
            let mut latest = e.shared.latest.lock();
            latest.seq = 4;
            latest.width = 2;
            latest.height = 1;
            latest.rgba = vec![9; 8];
        }
        let (seq, w, h, px) = e.frame_since(0).expect("a newer frame is available");
        assert_eq!((seq, w, h, px.len()), (4, 2, 1, 8));
        // The pixels moved out; asking again for the same seq yields nothing rather
        // than an empty frame the glass would draw as a black rectangle.
        assert!(e.frame_since(0).is_none());
        // Handed back, it is unchanged for the page that has it, and there for a page
        // that starts over.
        e.recycle(px);
        assert!(e.frame_since(4).is_none());
        let (seq, _, _, px) = e.frame_since(0).expect("the picture, for a reloaded page");
        assert_eq!((seq, &px[..]), (4, &[9u8; 8][..]));
        // A newer frame came meanwhile: the old buffer is only an allocation.
        {
            let mut latest = e.shared.latest.lock();
            latest.seq = 5;
            latest.rgba = vec![7; 8];
        }
        e.recycle(px);
        assert!(e.shared.spare.lock().capacity() >= 8);
        assert_eq!(e.frame_since(4).expect("the newer frame").3, vec![7; 8]);
    }

    #[test]
    fn zoom_is_clamped_not_rejected() {
        let e = Engine::new();
        assert_eq!(e.set_view(100, 100, 0.5), ZOOM_MIN);
        assert_eq!(e.set_view(100, 100, 9.0), ZOOM_MAX);
        assert_eq!(e.set_view(100, 100, f32::NAN), 2.0);
        assert_eq!(e.set_view(100, 100, 2.5), 2.5);
    }

    fn pretend_running(e: &Engine, frames_published: u64) {
        *e.shared.monitor.lock() = Some(MonitorGeom {
            handle: 1,
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1080,
        });
        e.shared.attached_seq.store(0, Ordering::Relaxed);
        e.shared.seq.store(frames_published, Ordering::Relaxed);
    }

    #[test]
    fn freeze_without_a_frame_in_hand_waits_for_one() {
        // The glass switched on straight into Still: the capture has not attached.
        let e = Engine::new();
        e.set_mode(Mode::Frozen);
        assert!(!e.is_still(), "a hold with no frame would hold nothing");
        assert!(e.shared.freeze_after_publish.load(Ordering::Relaxed));
        // Attached, nothing published yet: still waiting.
        let e = Engine::new();
        pretend_running(&e, 0);
        e.set_mode(Mode::Frozen);
        assert!(!e.is_still());
        assert!(e.shared.freeze_after_publish.load(Ordering::Relaxed));
    }

    #[test]
    fn freeze_with_a_frame_in_hand_holds_at_once() {
        let e = Engine::new();
        pretend_running(&e, 3);
        e.set_mode(Mode::Frozen);
        assert!(e.is_still());
        assert!(!e.shared.freeze_after_publish.load(Ordering::Relaxed));
    }

    fn looking_at(e: &Engine, x: i32, y: i32) {
        *e.shared.source.lock() = SourceRect {
            x,
            y,
            w: 264,
            h: 120,
        };
    }

    #[test]
    fn a_still_switched_off_and_on_is_the_same_still() {
        let e = Engine::new();
        pretend_running(&e, 3);
        looking_at(&e, 640, 480);
        e.set_enabled(true);
        e.set_mode(Mode::Frozen);
        assert!(e.is_still(), "the picture in hand is held at once");

        // Off ends the capture; Still pressed again must not photograph the place anew.
        e.set_enabled(false);
        e.set_enabled(true);
        e.set_mode(Mode::Frozen);
        assert!(e.is_still(), "the captured picture is kept");
        assert!(!e.shared.freeze_after_publish.load(Ordering::Relaxed));
        assert_eq!(e.view.lock().frozen_origin, (640, 480));
    }

    /// Still from the dock with the glass off in Follow: the place the glass last
    /// looked at, not the dock the cursor is on at the click.
    #[test]
    fn a_still_from_off_is_a_new_picture_of_the_last_place() {
        let e = Engine::new();
        pretend_running(&e, 3);
        looking_at(&e, 640, 480);
        e.set_enabled(true);
        e.set_enabled(false);
        e.set_enabled(true);
        e.set_mode(Mode::Frozen);
        assert_eq!(e.view.lock().frozen_origin, (640, 480));
        assert!(!e.is_still(), "one new frame is let through, then held");
        assert!(e.shared.freeze_after_publish.load(Ordering::Relaxed));
    }

    #[test]
    fn leaving_a_still_cancels_a_pending_freeze() {
        let e = Engine::new();
        e.set_mode(Mode::Frozen);
        assert!(e.shared.freeze_after_publish.load(Ordering::Relaxed));
        e.set_mode(Mode::Follow);
        assert!(!e.is_still());
        assert!(!e.shared.freeze_after_publish.load(Ordering::Relaxed));
        assert_eq!(*e.shared.last_rect.lock(), None);
    }

    #[test]
    fn a_hold_pauses_and_a_release_forces_the_next_frame() {
        let e = Engine::new();
        pretend_running(&e, 5);
        *e.shared.last_rect.lock() = Some(e.source());
        e.hold();
        assert!(e.is_held());
        e.release();
        assert!(!e.is_held());
        let resume_at = e.shared.resume_at.lock().expect("a grace period is set");
        assert!(resume_at > Instant::now());
        assert_eq!(
            *e.shared.last_rect.lock(),
            None,
            "the frame after the grace goes through"
        );
        // A freeze picked from the menu still counts the pre-menu frame as in hand.
        e.set_mode(Mode::Frozen);
        assert!(e.is_still());
    }

    #[test]
    fn scroll_only_moves_a_frozen_rect() {
        let e = Engine::new();
        e.scroll(10, 10);
        assert_eq!(e.view.lock().frozen_origin, (0, 0));
        e.freeze_at(5, 5);
        e.scroll(10, -3);
        assert_eq!(e.view.lock().frozen_origin, (15, 2));
    }

    #[test]
    fn crop_hash_distinguishes_length_and_content() {
        assert_ne!(crop_hash(&[0; 16]), crop_hash(&[0; 32]));
        assert_ne!(crop_hash(&[0; 16]), crop_hash(&[1; 16]));
        assert_eq!(crop_hash(&[7; 100]), crop_hash(&[7; 100]));
        assert_ne!(
            crop_hash(&[0; 13]),
            crop_hash(&[0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1])
        );
    }

    /// The owner's report of 29.9.2026, as a test: a character typed anywhere in a
    /// crop the size of a pane's box changes the hash, down to one changed pixel. The
    /// sampled hash it replaced read one byte in 250 and missed 78 of these 79.
    #[test]
    fn a_typed_character_anywhere_changes_the_hash() {
        let (w, h) = (640usize, 400usize);
        let blank = vec![0x20u8; w * h * 4];
        let before = crop_hash(&blank);
        for x0 in (0..w - 8).step_by(8) {
            let mut typed = blank.clone();
            // An 8x16 glyph's worth of pixels, one bright dot in its middle.
            let (x, y) = (x0 + 3, 200 + 7);
            typed[(y * w + x) * 4] = 0xe0;
            assert_ne!(
                crop_hash(&typed),
                before,
                "a character at x={x0} went unseen"
            );
        }
    }

    /// Every byte is read, at every place in a word and in the tail of a crop whose
    /// length is no multiple of a word. Nothing here is timed: a busy machine cannot
    /// fail it. What the reading costs is `hashing_a_megabyte_crop`, below.
    #[test]
    fn every_byte_of_a_crop_is_in_the_hash() {
        for len in [1, 7, 8, 9, 64, 4096, 4099] {
            let mut crop: Vec<u8> = (0..len).map(|i| (i % 251) as u8).collect();
            let before = crop_hash(&crop);
            for i in 0..len {
                crop[i] ^= 1;
                assert_ne!(crop_hash(&crop), before, "byte {i} of {len} went unread");
                crop[i] ^= 1;
            }
        }
        // A whole crop's size: its ends, and places a prime step apart.
        let mut crop: Vec<u8> = (0..1_048_576u32).map(|i| (i % 251) as u8).collect();
        let before = crop_hash(&crop);
        let last = crop.len() - 1;
        for i in (0..last).step_by(65_537).chain([last]) {
            crop[i] ^= 1;
            assert_ne!(crop_hash(&crop), before, "byte {i} went unread");
            crop[i] ^= 1;
        }
    }

    /// The hash runs on every frame, so it must stay cheap: a measurement to read, not a
    /// check, because wall time on a shared machine says as much about the machine.
    /// `cargo test --release --lib hashing_a_megabyte -- --ignored --nocapture`
    #[test]
    #[ignore = "a measurement, not a check"]
    fn hashing_a_megabyte_crop() {
        let crop: Vec<u8> = (0..1_048_576u32).map(|i| (i % 251) as u8).collect();
        let t0 = Instant::now();
        let mut acc = 0u64;
        for _ in 0..100 {
            acc ^= crop_hash(std::hint::black_box(&crop));
        }
        let per = t0.elapsed() / 100;
        std::hint::black_box(acc);
        println!("{per:?} per megabyte");
    }

    #[test]
    fn pane_rect_left_aligns_a_wide_pane_and_centres_a_narrow_one() {
        let wide = Pane { x0: 100, x1: 1100 };
        let r = pane_rect(wide, 500, 600, 200);
        assert_eq!((r.x, r.y, r.w, r.h), (100, 400, 600, 200));
        let narrow = Pane { x0: 100, x1: 300 };
        let r = pane_rect(narrow, 500, 600, 200);
        assert_eq!((r.x, r.y), (-100, 400));
    }

    #[test]
    fn a_framed_box_follows_the_cursor_and_never_leaves_the_frame() {
        let f = PaneFrame {
            left: 936,
            top: 175,
            right: 1465,
            bottom: 1305,
        };
        // Inside: centred on the cursor.
        assert_eq!(
            inside(f, (1200, 600), 264, 120),
            SourceRect {
                x: 1068,
                y: 540,
                w: 264,
                h: 120
            }
        );
        // The cursor left of the frame, and below it: the box at the nearest edges.
        let r = inside(f, (200, 1400), 264, 120);
        assert_eq!((r.x, r.y), (936, 1305 - 120));
        // Right of it, above it.
        let r = inside(f, (2400, 0), 264, 120);
        assert_eq!((r.x, r.y), (1465 - 264, 175));
        // A box wider than the frame sits centred on it.
        let r = inside(f, (1200, 600), 629, 120);
        assert_eq!(r.x, 936 - 50);
    }

    #[test]
    fn a_box_off_the_screen_is_moved_onto_it_not_cut() {
        let m = MonitorGeom {
            handle: 0,
            left: 0,
            top: 0,
            right: 2560,
            bottom: 1440,
        };
        let r = |x, y| SourceRect {
            x,
            y,
            w: 795,
            h: 286,
        };
        // The box the live check found: 11 px off the left edge.
        assert_eq!(onto_monitor(r(-11, 1141), m), r(0, 1141));
        // Off the bottom and the right.
        assert_eq!(onto_monitor(r(2000, 1300), m), r(2560 - 795, 1440 - 286));
        // Inside: untouched.
        assert_eq!(onto_monitor(r(135, 600), m), r(135, 600));
        // A second monitor to the left, at negative x.
        let left = MonitorGeom {
            handle: 1,
            left: -1920,
            top: 0,
            right: 0,
            bottom: 1080,
        };
        assert_eq!(onto_monitor(r(-400, 100), left), r(-795, 100));
    }

    #[test]
    fn a_frame_becomes_the_pane_and_a_release_forgets_both() {
        let e = Engine::new();
        let f = PaneFrame {
            left: 409,
            top: 175,
            right: 937,
            bottom: 1305,
        };
        let seq = e.pane_seq();
        e.set_frame(Some(f));
        assert_eq!(e.frame(), Some(f));
        assert_eq!(e.pane(), Some(Pane { x0: 409, x1: 937 }));
        assert!(e.pane_seq() > seq);
        e.set_covered(true);
        assert!(e.is_covered());
        e.set_frame(None);
        assert_eq!(e.frame(), None);
        assert_eq!(e.pane(), None);
        assert!(!e.is_covered(), "a release uncovers");
    }

    #[test]
    fn pane_lock_off_forgets_the_pane() {
        let e = Engine::new();
        *e.shared.pane.lock() = Some(Pane { x0: 0, x1: 500 });
        let seq = e.pane_seq();
        e.set_pane_lock(false);
        assert_eq!(e.pane(), None);
        assert_ne!(e.pane_seq(), seq);
    }

    #[test]
    fn a_frames_lateness_is_read_on_the_performance_counters_clock() {
        use windows::Win32::System::Performance::{
            QueryPerformanceCounter, QueryPerformanceFrequency,
        };
        let (mut now, mut freq) = (0i64, 0i64);
        // SAFETY: both fill a plain integer.
        unsafe {
            QueryPerformanceCounter(&mut now).unwrap();
            QueryPerformanceFrequency(&mut freq).unwrap();
        }
        let now_100ns = (now as i128 * 10_000_000 / freq as i128) as i64;
        let fresh = since_made(now_100ns).unwrap();
        assert!(fresh < Duration::from_millis(50), "{fresh:?}");
        let old = since_made(now_100ns - 10_000_000).unwrap();
        assert!(
            old >= Duration::from_secs(1) && old < Duration::from_millis(1050),
            "{old:?}"
        );
        // A timestamp ahead of the clock is no reading, not a negative lateness.
        assert_eq!(since_made(now_100ns + 100_000_000), None);
    }

    #[test]
    fn centered_rect_is_centered() {
        let r = SourceRect::centered_on(100, 50, 20, 10);
        assert_eq!((r.x, r.y, r.w, r.h), (90, 45, 20, 10));
    }
}
