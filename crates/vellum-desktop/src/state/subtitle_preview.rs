use rune::Pixels;
use std::cell::RefCell;
use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex, mpsc};
use std::time::{Duration, Instant};
use vellum_core::subtitle::{AssStyleConfig, BurnTrackMode, TranscriptSegment};

const EDIT_SETTLE: Duration = Duration::from_millis(120);
const HISTORY_LEN: usize = 24;

type Wake = Arc<Mutex<Option<Box<dyn Fn() + Send + Sync>>>>;
pub(crate) type PreviewBitmap = Result<Option<(Pixels, [i32; 4])>, ()>;

pub(crate) use crate::settings::SubtitlePreviewMode;

#[derive(PartialEq)]
pub(crate) struct PreviewContent {
    pub media: String,
    pub cue: TranscriptSegment,
    pub track: BurnTrackMode,
    pub style: AssStyleConfig,
    pub max_chars: usize,
    pub max_words: usize,
    pub size: (i32, i32),
}

impl PreviewContent {
    fn same_cue(&self, other: &Self) -> bool {
        self.media == other.media
            && self.cue.index == other.cue.index
            && self.cue.start_ms == other.cue.start_ms
            && self.cue.end_ms == other.cue.end_ms
            && self.track == other.track
            && self.size == other.size
    }
}

#[derive(Clone, PartialEq)]
struct Request {
    content: Arc<PreviewContent>,
    time_ms: i64,
}

impl Request {
    fn render(&self) -> PreviewBitmap {
        let content = &self.content;
        vellum_core::subtitle::render_ass_overlay_with_words(
            std::slice::from_ref(&content.cue),
            content.track,
            content.max_chars,
            content.max_words,
            &content.style,
            content.size,
            self.time_ms,
        )
        .map(|result| {
            result.map(|(rgba, rect)| {
                (
                    Pixels::from_rgba(rect[2] as u32, rect[3] as u32, rgba),
                    rect,
                )
            })
        })
        .map_err(|_| ())
    }
}

struct Job {
    request: Request,
    generation: u64,
    ready_at: Instant,
}

#[derive(Clone)]
struct Completed {
    request: Request,
    generation: u64,
    bitmap: PreviewBitmap,
}

#[derive(Default)]
struct Queue {
    pending: Option<Job>,
    closed: bool,
}

struct Worker {
    queue: Arc<(Mutex<Queue>, Condvar)>,
    completed: mpsc::Receiver<Completed>,
}

impl Worker {
    fn start(wake: Wake) -> std::io::Result<Self> {
        let queue = Arc::new((Mutex::new(Queue::default()), Condvar::new()));
        let thread_queue = Arc::clone(&queue);
        let (tx, completed) = mpsc::sync_channel(1);
        std::thread::Builder::new()
            .name("subtitle-preview".into())
            .spawn(move || {
                let (lock, ready) = &*thread_queue;
                loop {
                    let job = {
                        let mut queue = lock.lock().unwrap();
                        loop {
                            if queue.closed {
                                return;
                            }
                            if let Some(job) = &queue.pending {
                                let delay = job.ready_at.saturating_duration_since(Instant::now());
                                if delay.is_zero() {
                                    break queue.pending.take().unwrap();
                                }
                                queue = ready.wait_timeout(queue, delay).unwrap().0;
                            } else {
                                queue = ready.wait(queue).unwrap();
                            }
                        }
                    };
                    let bitmap = job.request.render();
                    match tx.try_send(Completed {
                        request: job.request,
                        generation: job.generation,
                        bitmap,
                    }) {
                        Ok(()) => {
                            if let Ok(wake) = wake.lock()
                                && let Some(wake) = wake.as_ref()
                            {
                                wake();
                            }
                        }
                        Err(mpsc::TrySendError::Full(_)) => {}
                        Err(mpsc::TrySendError::Disconnected(_)) => return,
                    }
                }
            })?;
        Ok(Self { queue, completed })
    }

    fn submit(&self, request: Request, generation: u64, delay: Duration) {
        let (lock, ready) = &*self.queue;
        let mut queue = lock.lock().unwrap();
        let now = Instant::now();
        let ready_at = queue
            .pending
            .as_ref()
            .filter(|job| job.request.content == request.content)
            .map_or(now + delay, |job| job.ready_at);
        queue.pending = Some(Job {
            request,
            generation,
            ready_at,
        });
        ready.notify_one();
    }

    fn cancel_queued(&self) {
        let (lock, ready) = &*self.queue;
        lock.lock().unwrap().pending = None;
        ready.notify_one();
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        let (lock, ready) = &*self.queue;
        lock.lock().unwrap().closed = true;
        ready.notify_one();
    }
}

#[derive(Default)]
struct Cache {
    current: Option<Request>,
    submitted: Option<Request>,
    frame: Option<Completed>,
    /// Recently rendered cues, so stepping back to a cue is instant instead of re-rendering.
    history: VecDeque<Completed>,
    worker: Option<Worker>,
    generation: u64,
    render_requested: bool,
}

#[derive(Default)]
pub(crate) struct SubtitlePreview {
    cache: RefCell<Cache>,
}

impl SubtitlePreview {
    pub fn invalidate(&self) {
        let mut cache = self.cache.borrow_mut();
        if cache.current.is_some() || cache.submitted.is_some() || cache.frame.is_some() {
            cache.generation += 1;
            cache.current = None;
            cache.submitted = None;
            cache.frame = None;
            cache.history.clear();
            if let Some(worker) = &cache.worker {
                worker.cancel_queued();
            }
        }
        cache.render_requested = false;
    }

    pub fn render_current(&self) {
        self.cache.borrow_mut().render_requested = true;
    }

    pub fn poll(&mut self, mode: SubtitlePreviewMode) -> bool {
        let cache = self.cache.get_mut();
        let Some(worker) = &cache.worker else {
            return false;
        };
        let Ok(frame) = worker.completed.try_recv() else {
            return false;
        };
        if frame.generation != cache.generation {
            return false;
        }
        if cache.submitted.as_ref() == Some(&frame.request) {
            cache.submitted = None;
        }
        if frame.bitmap.is_ok() {
            cache.history.retain(|old| old.request != frame.request);
            cache.history.push_back(frame.clone());
            if cache.history.len() > HISTORY_LEN {
                cache.history.pop_front();
            }
        }
        let is_current = cache.current.as_ref().is_some_and(|current| {
            if mode == SubtitlePreviewMode::Manual {
                current.content.same_cue(&frame.request.content)
            } else {
                current.content == frame.request.content
            }
        });
        if is_current {
            cache.frame = Some(frame);
        }
        true
    }

    pub fn frame(
        &self,
        content: PreviewContent,
        time_ms: i64,
        mode: SubtitlePreviewMode,
        wake: Option<&Wake>,
    ) -> PreviewBitmap {
        let mut cache = self.cache.borrow_mut();
        let request = Request {
            content: Arc::new(content),
            time_ms,
        };
        let old_content = cache.current.as_ref().map(|current| &current.content);
        let delay = if old_content
            .is_some_and(|old| old.same_cue(&request.content) && **old != *request.content)
        {
            EDIT_SETTLE
        } else {
            Duration::ZERO
        };
        let requested = std::mem::take(&mut cache.render_requested);
        if !cache
            .frame
            .as_ref()
            .is_some_and(|frame| frame.request == request)
            && let Some(hit) = cache
                .history
                .iter()
                .find(|old| old.request == request)
                .cloned()
        {
            cache.frame = Some(hit);
        }
        let cached = cache
            .frame
            .as_ref()
            .is_some_and(|frame| frame.request == request);
        let automatic = mode == SubtitlePreviewMode::Live
            && !cached
            && cache.submitted.as_ref() != Some(&request);
        cache.current = Some(request.clone());

        if requested || automatic {
            let generation = cache.generation;
            match wake {
                Some(wake) => {
                    if cache.worker.is_none() {
                        cache.worker = Worker::start(Arc::clone(wake)).ok();
                    }
                    if let Some(worker) = &cache.worker {
                        worker.submit(
                            request.clone(),
                            generation,
                            if requested { Duration::ZERO } else { delay },
                        );
                        cache.submitted = Some(request.clone());
                    } else {
                        cache.frame = Some(Completed {
                            request: request.clone(),
                            generation,
                            bitmap: Err(()),
                        });
                    }
                }
                // Offscreen snapshots render synchronously on their virtual timeline.
                None => {
                    cache.frame = Some(Completed {
                        bitmap: request.render(),
                        request: request.clone(),
                        generation,
                    });
                }
            }
        }
        cache
            .frame
            .as_ref()
            .filter(|frame| {
                frame.request.content.same_cue(&request.content)
                    && (frame.bitmap.is_ok() || frame.request.content == request.content)
            })
            .map_or(Ok(None), |frame| frame.bitmap.clone())
    }

    pub fn status(&self, mode: SubtitlePreviewMode) -> &'static str {
        let cache = self.cache.borrow();
        let Some(current) = &cache.current else {
            return "";
        };
        if cache
            .submitted
            .as_ref()
            .is_some_and(|submitted| submitted.content.same_cue(&current.content))
        {
            return "Rendering…";
        }
        if let Some(frame) = &cache.frame
            && frame.request.content.same_cue(&current.content)
        {
            if frame.request == *current && frame.bitmap.is_err() {
                return "Preview unavailable";
            }
            if frame.request != *current && mode == SubtitlePreviewMode::Manual {
                return "Preview out of date";
            }
            return "";
        }
        if mode == SubtitlePreviewMode::Manual {
            "Render the current cue"
        } else {
            ""
        }
    }
}

impl super::State {
    pub fn cycle_subtitle_preview_mode(&mut self) {
        self.settings.subtitle_preview_mode = self.settings.subtitle_preview_mode.next();
        self.subtitle_preview.invalidate();
        self.settings_dirty = true;
    }

    pub fn render_subtitle_preview(&mut self) {
        self.subtitle_preview.render_current();
    }

    pub fn subtitle_preview_status(&self) -> &'static str {
        match self.settings.subtitle_preview_mode {
            SubtitlePreviewMode::Off => "Subtitle preview off",
            mode => self.subtitle_preview.status(mode),
        }
    }
}

/// True for `--snap` runs, which draw one frame and never receive a worker wake-up.
pub(crate) fn offscreen_snapshot() -> bool {
    static SNAP: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *SNAP.get_or_init(|| std::env::args().any(|arg| arg == "--snap"))
}
