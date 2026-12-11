//! Safe Rust wrapper around the BASS audio engine.
//! Implements the `PlayerEngine` trait for the BASS backend.
#![allow(dead_code)]

use crate::core::engine_trait::{EngineState, PlayerEngine};
use crate::error::{PlayerError, Result};
use crate::bass::sys;
use std::ffi::c_void;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, Ordering};
use std::time::Duration;

struct MappedTrack {
    path: String,
    mmap: memmap2::Mmap,
    stream: u32,
    tempo_stream: u32,
}

/// Global WASAPI callback stream handle. Set by engine when starting playback.
static WASAPI_STREAM: AtomicU32 = AtomicU32::new(0);

/// Lock a mutex, recovering the inner value if a previous holder panicked.
/// Avoids `.lock().unwrap()` in production code and keeps the engine usable
/// after a panic elsewhere instead of turning one failure into a poisoned lock.
fn lock_or_recover<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// WASAPI callback — called from WASAPI output thread to fill audio buffer.
unsafe extern "system" fn wasapi_proc(buffer: *mut c_void, length: u32, _user: *mut c_void) -> u32 {
    let handle = WASAPI_STREAM.load(Ordering::SeqCst);
    if handle == 0 {
        return 0;
    }
    sys::BASS_ChannelGetData(handle, buffer, length)
}

/// The BASS player engine implementation
pub struct BassEngine {
    /// Current stream handle (HSTREAM)
    stream: Mutex<u32>,
    /// Tempo stream handle (for speed/pitch)
    tempo_stream: Mutex<u32>,
    /// Current state
    state: Mutex<EngineState>,
    /// Equalizer FX handles [10 bands]
    eq_handles: Mutex<[u32; 10]>,
    /// Reverb FX handle
    reverb_handle: Mutex<u32>,
    /// Current device index
    _device: Mutex<u32>,
    /// Volume (0-100). Atomic: read from the GUI poll path, never needs a lock.
    volume: AtomicU32,
    /// Speed multiplier (stored as f32 bits). Atomic for the same reason.
    speed: AtomicU32,
    /// Pitch shift (semitones)
    pitch: AtomicI32,
    /// Fade in/out effect
    fade_effect: AtomicBool,
    /// Fade time in milliseconds
    fade_time: AtomicU32,
    /// `SoundFont` handle (0 = not loaded)
    midi_font: Mutex<u32>,
    /// Whether current file is MIDI
    is_midi_file: AtomicBool,
    /// `ReplayGain` dB adjustment (0.0 = off), stored as f32 bits
    replaygain_db: AtomicU32,
    /// Whether WASAPI output is active
    wasapi_active: AtomicBool,
    /// Memory-mapped region for the current audio file (kept alive while stream is active).
    mmap: Mutex<Option<memmap2::Mmap>>,
    /// Preloaded next track (mmap + stream) for gapless transition.
    preload: Mutex<Option<MappedTrack>>,
}

unsafe impl Send for BassEngine {}
unsafe impl Sync for BassEngine {}

impl Default for BassEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl BassEngine {
    pub fn new() -> Self {
        Self {
            stream: Mutex::new(0),
            tempo_stream: Mutex::new(0),
            state: Mutex::new(EngineState::Stopped),
            eq_handles: Mutex::new([0; 10]),
            reverb_handle: Mutex::new(0),
            _device: Mutex::new(0),
            volume: AtomicU32::new(80),
            speed: AtomicU32::new(1.0f32.to_bits()),
            pitch: AtomicI32::new(0),
            fade_effect: AtomicBool::new(true),
            fade_time: AtomicU32::new(500),
            midi_font: Mutex::new(0),
            is_midi_file: AtomicBool::new(false),
            replaygain_db: AtomicU32::new(0.0f32.to_bits()),
            wasapi_active: AtomicBool::new(false),
            mmap: Mutex::new(None),
            preload: Mutex::new(None),
        }
    }
}

impl PlayerEngine for BassEngine {
    fn name(&self) -> &'static str {
        "BASS"
    }

    fn capabilities(&self) -> crate::core::engine_trait::EngineCapabilities {
        crate::core::engine_trait::EngineCapabilities::all()
    }

    fn init(&self) -> Result<()> {
        if !sys::is_bass_loaded() && !sys::load_bass(None, None) {
            tracing::error!("[BASS] Failed to load BASS library");
            return Err(PlayerError::BassNotLoaded(
                "Failed to load BASS library. Make sure bass.dll/bass.so is in PATH.".into()
            ));
        }
        let version = sys::BASS_GetVersion();
        tracing::info!("[BASS] v{}.{}.{} loaded",
            (version >> 24) & 0xFF, (version >> 16) & 0xFF, (version >> 8) & 0xFF);

        let cfg = crate::config::Config::load();
        let use_wasapi = cfg.play.output_mode != "directsound";
        let wasapi_exclusive = cfg.play.output_mode == "wasapi_exclusive";

        if use_wasapi {
            if sys::load_bass_wasapi(None) {
                let device = if cfg.play.wasapi_device >= 0 { cfg.play.wasapi_device } else { -1 };
                let freq = 44100u32;
                let chans = 2u32;
                let flags = if wasapi_exclusive { sys::BASS_WASAPI_EXCLUSIVE } else { 0 };
                let buffer = 0.100f32;
                let period = 0.025f32;
                match sys::BASS_WASAPI_Init(device, freq, chans, flags, buffer, period, Some(wasapi_proc as sys::WASAPIPROC), std::ptr::null_mut()) {
                    Ok(()) => {
                        tracing::info!("[BASS] WASAPI initialized (exclusive={})", wasapi_exclusive);
                        self.wasapi_active.store(true, Ordering::SeqCst);
                    }
                    Err(e) => {
                        tracing::warn!("[BASS] WASAPI_Init failed: {}, falling back to DirectSound", e);
                        self.wasapi_active.store(false, Ordering::SeqCst);
                    }
                }
            } else {
                tracing::warn!("[BASS] WASAPI not available, falling back to DirectSound");
                self.wasapi_active.store(false, Ordering::SeqCst);
            }
        }

        if !self.wasapi_active.load(Ordering::SeqCst) {
            sys::BASS_Init(-1, 44100, sys::BASS_DEVICE_CPSPEAKERS, std::ptr::null_mut(), std::ptr::null_mut())
                .map_err(|e| PlayerError::BassError(format!("BASS_Init failed: {e}")))?;
            sys::BASS_Start()
                .map_err(|e| PlayerError::BassError(format!("BASS_Start failed: {e}")))?;
            tracing::info!("[BASS] DirectSound initialized");
        }

        sys::load_bass_midi(None);

        // Load SoundFont from config
        if cfg.midi.enabled && !cfg.midi.soundfont.is_empty() && sys::is_bass_midi_loaded() {
            let sf_path_wide: Vec<u16> = cfg.midi.soundfont.encode_utf16().chain(std::iter::once(0)).collect();
            match sys::BASS_MIDI_FontInit(sf_path_wide.as_ptr(), sys::BASS_MIDI_FONT_GM) {
                Ok(font) => {
                    let _ = sys::BASS_MIDI_FontLoad(font, -1, -1);
                    *lock_or_recover(&self.midi_font) = font;
                    tracing::info!("SoundFont loaded: {}", cfg.midi.soundfont);
                }
                Err(e) => {
                    tracing::warn!("Failed to load SoundFont '{}': {}", cfg.midi.soundfont, e);
                }
            }
        }

        Ok(())
    }

    fn uninit(&self) -> Result<()> {
        self.close()?;
        // Free SoundFont
        let font = *lock_or_recover(&self.midi_font);
        if font != 0 {
            let _ = sys::BASS_MIDI_FontFree(font);
        }
        if self.wasapi_active.load(Ordering::SeqCst) {
            sys::BASS_WASAPI_Free()
                .map_err(|e| PlayerError::BassError(format!("BASS_WASAPI_Free failed: {e}")))?;
        } else {
            sys::BASS_Free()
                .map_err(|e| PlayerError::BassError(format!("BASS_Free failed: {e}")))?;
        }
        Ok(())
    }

    fn open(&self, path: &str) -> Result<()> {
        tracing::debug!("[BASS] open(\"{}\")", path);

        {
            let mut preload = lock_or_recover(&self.preload);
            if let Some(p) = preload.take() {
                if p.path == path {
                    tracing::debug!("[BASS] swapped preloaded track");
                    let old_tempo = *lock_or_recover(&self.tempo_stream);
                    let old_stream = *lock_or_recover(&self.stream);
                    if old_tempo != 0 { let _ = sys::BASS_StreamFree(old_tempo); }
                    if old_stream != 0 && old_stream != old_tempo { let _ = sys::BASS_StreamFree(old_stream); }
                    *lock_or_recover(&self.mmap) = Some(p.mmap);
                    *lock_or_recover(&self.stream) = p.stream;
                    *lock_or_recover(&self.tempo_stream) = p.tempo_stream;
                    *lock_or_recover(&self.eq_handles) = [0; 10];
                    *lock_or_recover(&self.reverb_handle) = 0;
                    let vol = self.volume.load(Ordering::SeqCst) as f32;
                    let _ = sys::BASS_ChannelSetAttribute(p.tempo_stream, sys::BASS_ATTRIB_VOL, vol / 100.0);
                    let speed = f32::from_bits(self.speed.load(Ordering::SeqCst));
                    let _ = self.apply_speed(p.tempo_stream, speed);
                    let pitch = self.pitch.load(Ordering::SeqCst);
                    let _ = self.apply_pitch(p.tempo_stream, pitch);
                    return Ok(());
                }
                let _ = sys::BASS_StreamFree(p.tempo_stream);
                if p.stream != p.tempo_stream {
                    let _ = sys::BASS_StreamFree(p.stream);
                }
            }
        }

        self.close()?;

        let is_midi = path.ends_with(".mid") || path.ends_with(".midi") || path.ends_with(".rmi")
            || path.ends_with(".MID") || path.ends_with(".MIDI") || path.ends_with(".RMI");
        let is_url = path.starts_with("http://") || path.starts_with("https://") || path.starts_with("ftp://") || path.starts_with("mms://");

        self.is_midi_file.store(is_midi && !is_url && sys::is_bass_midi_loaded(), Ordering::SeqCst);

        if self.is_midi_file.load(Ordering::SeqCst) {
            let path_wide: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
            let stream = sys::BASS_MIDI_StreamCreateFile(
                0,
                path_wide.as_ptr().cast::<c_void>(),
                0, 0,
                sys::BASS_UNICODE, // wide (UTF-16) path，否则中文路径打不开
                0, // default freq (44100)
            ).map_err(|e| PlayerError::CannotOpen(format!("Cannot open MIDI '{path}': {e}")))?;

            *lock_or_recover(&self.stream) = stream;
            *lock_or_recover(&self.tempo_stream) = stream; // same handle for MIDI

            // Set SoundFont on the stream
            let font = *lock_or_recover(&self.midi_font);
            if font != 0 {
                let midi_font = sys::BASS_MIDI_FONT { font, preset: -1, bank: -1, flags: 0 };
                let _ = sys::BASS_MIDI_StreamSetFonts(stream, &raw const midi_font, 1);
            } else {
                tracing::warn!("No SoundFont loaded for MIDI playback");
            }

            // Set volume
            let vol = self.volume.load(Ordering::SeqCst) as f32;
            let _ = sys::BASS_ChannelSetAttribute(stream, sys::BASS_ATTRIB_VOL, vol / 100.0);
        } else {
            // BASS_FX 可用时用 decode channel + tempo stream 包装（支持变速变调）；
            // BASS_FX 不可用时降级为普通可直接播放的流（decode channel 不能 BASS_ChannelPlay，会报 error 38）
            let bass_fx_available = sys::is_bass_fx_loaded();
            // 匹配原版 MusicPlayer2 的 BASS_SAMPLE_FLOAT 标志，确保流可直接播放
            let flags = if bass_fx_available {
                sys::BASS_STREAM_DECODE | sys::BASS_SAMPLE_FLOAT
            } else {
                sys::BASS_SAMPLE_FLOAT
            };

            let stream = if is_url {
                let url_bytes: Vec<u8> = path.bytes().chain(std::iter::once(0)).collect();
                sys::BASS_StreamCreateURL(
                    url_bytes.as_ptr(),
                    0,
                    flags,
                    None,
                    std::ptr::null_mut(),
                )
            } else {
                let file = std::fs::File::open(path)
                    .map_err(|e| PlayerError::CannotOpen(format!("Cannot open '{path}': {e}")))?;
                let file_len = file.metadata().map(|m| m.len()).unwrap_or(0) as usize;
                let mmap = unsafe { memmap2::Mmap::map(&file) }
                    .map_err(|e| PlayerError::CannotOpen(format!("Cannot mmap '{path}': {e}")))?;
                std::mem::drop(file);
                let ptr = mmap.as_ptr().cast::<c_void>();
                let result = sys::BASS_StreamCreateFile(
                    1,  // mem = TRUE
                    ptr,
                    0,
                    file_len as u64,
                    flags,
                );
                if result.is_ok() {
                    *lock_or_recover(&self.mmap) = Some(mmap);
                }
                result
            }.map_err(|e| PlayerError::CannotOpen(format!("Cannot open '{path}': {e}")))?;

            *lock_or_recover(&self.stream) = stream;

            // tempo stream 需要额外的 bass_fx.dll；缺失时降级直接用原 stream 播放
            let tempo = if bass_fx_available {
                let tempo_flags = sys::BASS_FX_FREESOURCE | sys::BASS_FX_TEMPO_ALGO_LINEAR;
                match sys::BASS_FX_TempoCreate(stream, tempo_flags) {
                    Ok(h) => h,
                    Err(e) => {
                tracing::warn!("[BASS] BASS_FX_TempoCreate failed ({}), using raw stream", e);
                        stream
                    }
                }
            } else {
                tracing::debug!("[BASS] BASS_FX not loaded, using raw stream (no tempo/pitch)");
                stream
            };

            *lock_or_recover(&self.tempo_stream) = tempo;

            let vol = self.volume.load(Ordering::SeqCst) as f32;
            sys::BASS_ChannelSetAttribute(tempo, sys::BASS_ATTRIB_VOL, vol / 100.0)
                .map_err(|e| PlayerError::BassError(format!("Failed to set volume: {e}")))?;

            let speed = f32::from_bits(self.speed.load(Ordering::SeqCst));
            self.apply_speed(tempo, speed)?;

            let pitch = self.pitch.load(Ordering::SeqCst);
            self.apply_pitch(tempo, pitch)?;
        }

        // Apply ReplayGain dB
        let rg_db = f32::from_bits(self.replaygain_db.load(Ordering::SeqCst));
        if rg_db != 0.0 {
            let ch = *lock_or_recover(&self.tempo_stream);
            let _ = sys::BASS_ChannelSetAttribute(ch, sys::BASS_ATTRIB_DB_GAIN, rg_db);
        }

        tracing::debug!("[BASS] Opened: {}", path);
        Ok(())
    }

    fn close(&self) -> Result<()> {
        let mut stream = lock_or_recover(&self.stream);
        let mut tempo = lock_or_recover(&self.tempo_stream);

        // Reset EQ and reverb handles (they're tied to the old stream)
        *lock_or_recover(&self.eq_handles) = [0; 10];
        *lock_or_recover(&self.reverb_handle) = 0;

        if self.wasapi_active.load(Ordering::SeqCst) {
            let _ = sys::BASS_WASAPI_Stop(1);
            WASAPI_STREAM.store(0, Ordering::SeqCst);
        }

        if *tempo != 0 {
            if !self.wasapi_active.load(Ordering::SeqCst) && self.fade_effect.load(Ordering::SeqCst) {
                let fade_ms = (self.fade_time.load(Ordering::SeqCst)).min(200);
                let _ = sys::BASS_ChannelSlideAttribute(*tempo, sys::BASS_ATTRIB_VOL, 0.0, fade_ms);
            }
            let _ = sys::BASS_StreamFree(*tempo);
            *tempo = 0;
        }
        if *stream != 0 {
            if *stream != *tempo {
                let _ = sys::BASS_StreamFree(*stream);
            }
            *stream = 0;
        }
        *lock_or_recover(&self.mmap) = None;
        *lock_or_recover(&self.state) = EngineState::Stopped;
        Ok(())
    }

    fn play(&self) -> Result<()> {
        let tempo = *lock_or_recover(&self.tempo_stream);
        if tempo == 0 {
            return Err(PlayerError::NoTrack);
        }

        if self.wasapi_active.load(Ordering::SeqCst) {
            WASAPI_STREAM.store(tempo, Ordering::SeqCst);
            sys::BASS_WASAPI_Start()
                .map_err(|e| {
                    tracing::error!("[BASS] WASAPI_Start failed: {}", e);
                    PlayerError::Playback(format!("Cannot start WASAPI: {e}"))
                })?;
        } else if self.fade_effect.load(Ordering::SeqCst) {
            let fade_ms = self.fade_time.load(Ordering::SeqCst);
            let target_vol = self.volume.load(Ordering::SeqCst) as f32 / 100.0;
            sys::BASS_ChannelSetAttribute(tempo, sys::BASS_ATTRIB_VOL, 0.0)
                .map_err(|e| PlayerError::Playback(format!("Cannot set volume: {e}")))?;
            sys::BASS_ChannelPlay(tempo, 0)
                .map_err(|e| PlayerError::Playback(format!("Cannot play: {e}")))?;
            sys::BASS_ChannelSlideAttribute(tempo, sys::BASS_ATTRIB_VOL, target_vol, fade_ms)
                .map_err(|e| PlayerError::Playback(format!("Cannot fade in: {e}")))?;
            tracing::debug!("[BASS] fade-in play ({} ms)", fade_ms);
        } else {
            sys::BASS_ChannelPlay(tempo, 0)
                .map_err(|e| {
                    tracing::error!("[BASS] ChannelPlay failed: {}", e);
                    PlayerError::Playback(format!("Cannot play: {e}"))
                })?;
        }
        *lock_or_recover(&self.state) = EngineState::Playing;
        Ok(())
    }

    fn pause(&self) -> Result<()> {
        let tempo = *lock_or_recover(&self.tempo_stream);
        if tempo == 0 {
            return Err(PlayerError::NoTrack);
        }

        // 先把状态读进局部变量再 match：若直接 `match *self.state.lock()`，
        // scrutinee 的 MutexGuard 会存活到整个 match 结束，arm 内部再次
        // state.lock() 就会同线程自死锁（UI 冻结的根因）。
        let current = *lock_or_recover(&self.state);
        match current {
            EngineState::Playing => {
                if self.wasapi_active.load(Ordering::SeqCst) {
                    sys::BASS_WASAPI_Stop(0)
                        .map_err(|e| PlayerError::Playback(format!("Cannot pause WASAPI: {e}")))?;
                } else if self.fade_effect.load(Ordering::SeqCst) {
                    let fade_ms = self.fade_time.load(Ordering::SeqCst);
                    sys::BASS_ChannelSlideAttribute(tempo, sys::BASS_ATTRIB_VOL, 0.0, fade_ms)
                        .map_err(|e| PlayerError::Playback(format!("Cannot fade out: {e}")))?;
                    sys::BASS_ChannelPause(tempo)
                        .map_err(|e| PlayerError::Playback(format!("Cannot pause: {e}")))?;
                } else {
                    sys::BASS_ChannelPause(tempo)
                        .map_err(|e| PlayerError::Playback(format!("Cannot pause: {e}")))?;
                }
                *lock_or_recover(&self.state) = EngineState::Paused;
            }
            EngineState::Paused => {
                if self.wasapi_active.load(Ordering::SeqCst) {
                    WASAPI_STREAM.store(tempo, Ordering::SeqCst);
                    sys::BASS_WASAPI_Start()
                        .map_err(|e| PlayerError::Playback(format!("Cannot resume WASAPI: {e}")))?;
                } else {
                    if self.fade_effect.load(Ordering::SeqCst) {
                        let target_vol = self.volume.load(Ordering::SeqCst) as f32 / 100.0;
                        sys::BASS_ChannelSlideAttribute(tempo, sys::BASS_ATTRIB_VOL, target_vol, self.fade_time.load(Ordering::SeqCst))
                            .ok();
                    }
                    sys::BASS_ChannelPlay(tempo, 0)
                        .map_err(|e| PlayerError::Playback(format!("Cannot resume: {e}")))?;
                }
                *lock_or_recover(&self.state) = EngineState::Playing;
            }
            _ => {}
        }
        Ok(())
    }

    fn stop(&self) -> Result<()> {
        let tempo = *lock_or_recover(&self.tempo_stream);
        if tempo != 0 {
            if self.wasapi_active.load(Ordering::SeqCst) {
                let _ = sys::BASS_WASAPI_Stop(1);
                WASAPI_STREAM.store(0, Ordering::SeqCst);
            } else if self.fade_effect.load(Ordering::SeqCst) {
                let fade_ms = self.fade_time.load(Ordering::SeqCst);
                let _ = sys::BASS_ChannelSlideAttribute(tempo, sys::BASS_ATTRIB_VOL, 0.0, fade_ms);
                let _ = sys::BASS_ChannelStop(tempo);
            } else {
                let _ = sys::BASS_ChannelStop(tempo);
            }
        }
        *lock_or_recover(&self.state) = EngineState::Stopped;
        Ok(())
    }

    fn state(&self) -> EngineState {
        let tempo = *lock_or_recover(&self.tempo_stream);
        if tempo == 0 {
            return EngineState::Stopped;
        }
        if self.wasapi_active.load(Ordering::SeqCst) {
            if sys::BASS_WASAPI_IsStarted() != 0 && sys::BASS_ChannelIsActive(tempo) == sys::BASS_ACTIVE_PLAYING {
                EngineState::Playing
            } else if sys::BASS_WASAPI_IsStarted() == 0 && sys::BASS_ChannelIsActive(tempo) == sys::BASS_ACTIVE_PLAYING {
                EngineState::Paused
            } else {
                EngineState::Stopped
            }
        } else {
            let active = sys::BASS_ChannelIsActive(tempo);
            match active {
                sys::BASS_ACTIVE_PLAYING => EngineState::Playing,
                sys::BASS_ACTIVE_PAUSED | sys::BASS_ACTIVE_PAUSED_DEVICE => EngineState::Paused,
                _ => EngineState::Stopped,
            }
        }
    }

    fn position(&self) -> Duration {
        let tempo = *lock_or_recover(&self.tempo_stream);
        if tempo == 0 {
            return Duration::ZERO;
        }
        let bytes = sys::BASS_ChannelGetPosition(tempo, sys::BASS_POS_BYTE);
        let secs = sys::BASS_ChannelBytes2Seconds(tempo, bytes);
        Duration::from_secs_f64(secs)
    }

    fn duration(&self) -> Duration {
        let tempo = *lock_or_recover(&self.tempo_stream);
        if tempo == 0 {
            return Duration::ZERO;
        }
        // Get length from the original stream
        let stream = *lock_or_recover(&self.stream);
        if stream == 0 {
            return Duration::ZERO;
        }
        let bytes = sys::BASS_ChannelGetLength(stream, sys::BASS_POS_BYTE);
        let secs = sys::BASS_ChannelBytes2Seconds(stream, bytes);
        Duration::from_secs_f64(secs)
    }

    fn seek(&self, pos: Duration) -> Result<()> {
        let tempo = *lock_or_recover(&self.tempo_stream);
        if tempo == 0 {
            return Err(PlayerError::NoTrack);
        }
        let secs = pos.as_secs_f64();
        let bytes = sys::BASS_ChannelSeconds2Bytes(tempo, secs);
        sys::BASS_ChannelSetPosition(tempo, bytes, sys::BASS_POS_BYTE)
            .map_err(|e| PlayerError::Playback(format!("Seek failed: {e}")))
    }

    fn set_volume(&self, vol: u32) -> Result<()> {
        let vol_int = vol.min(100);
        self.volume.store(vol_int, Ordering::SeqCst);
        let vol = vol_int as f32 / 100.0;
        let tempo = *lock_or_recover(&self.tempo_stream);
        if tempo != 0 {
            sys::BASS_ChannelSetAttribute(tempo, sys::BASS_ATTRIB_VOL, vol)
                .map_err(|e| PlayerError::BassError(format!("Set volume failed: {e}")))?;
        }
        Ok(())
    }

    fn volume(&self) -> u32 {
        self.volume.load(Ordering::SeqCst).min(100)
    }

    fn set_speed(&self, speed: f32) -> Result<()> {
        let speed = speed.clamp(0.1, 4.0);
        self.speed.store(speed.to_bits(), Ordering::SeqCst);
        let tempo = *lock_or_recover(&self.tempo_stream);
        if tempo != 0 {
            self.apply_speed(tempo, speed)?;
        }
        Ok(())
    }

    fn speed(&self) -> f32 {
        f32::from_bits(self.speed.load(Ordering::SeqCst))
    }

    fn set_pitch(&self, pitch: i32) -> Result<()> {
        let pitch = pitch.clamp(-12, 12);
        self.pitch.store(pitch, Ordering::SeqCst);
        let tempo = *lock_or_recover(&self.tempo_stream);
        if tempo != 0 {
            self.apply_pitch(tempo, pitch)?;
        }
        Ok(())
    }

    fn pitch(&self) -> i32 {
        self.pitch.load(Ordering::SeqCst)
    }

    fn set_equalizer(&self, band: usize, gain: i32) -> Result<()> {
        if band > 9 {
            return Err(PlayerError::BassError("Equalizer band out of range (0-9)".into()));
        }
        if self.is_midi_file.load(Ordering::SeqCst) {
            return Ok(()); // MIDI streams don't support DSP FX
        }
        // EQ 依赖 BASS_FX 的 BFX 效果类型与参数符号。若 bass_fx.dll 缺失或导出不全，
        // 这里提前给出可操作提示，而不是让 BASS_ChannelSetFX 返回 0 且不设错误码、
        // 最终报出含义空洞的 "BASS error 0: unknown error code"。
        if !sys::is_bass_fx_loaded() {
            let missing = sys::missing_bass_fx_symbols().join(", ");
            return Err(PlayerError::BassError(format!(
                "Equalizer needs BASS_FX (missing: {missing}); re-run download-bass.ps1 to fetch a matching bass_fx.dll"
            )));
        }
        let stream = *lock_or_recover(&self.stream);
        if stream == 0 {
            return Ok(()); // Silent ignore if no stream
        }

        let gain_f32 = (gain as f32).clamp(-15.0, 15.0);

        // Get or create FX handle for this band
        let mut handles = lock_or_recover(&self.eq_handles);
        if handles[band] == 0 {
            // Create a new peak EQ effect for this band
            let fx_handle = sys::BASS_ChannelSetFX(stream, sys::BASS_FX_BFX_PEAKEQ, 0).map_err(|e| {
                // BASS_ChannelSetFX 在 bass.dll 与 bass_fx.dll 版本不匹配时会返回 0 且不设
                // 错误码，只报 "unknown error code"。这里补上最可能的根因提示。
                PlayerError::BassError(format!(
                    "Cannot create EQ FX: {e} (if it says \"unknown error code\", bass.dll and bass_fx.dll versions likely mismatch — re-run download-bass.ps1)"
                ))
            })?;
            handles[band] = fx_handle;
        }

        let mut params = sys::BASS_BFX_PEAKEQ {
            lBand: band as i32,
            fBandwidth: 0.5,  // 0.5 octave
            fGain: gain_f32,
            fQ: 1.0,
            lChannel: 0,  // Both channels
        };

        sys::BASS_FXSetParameters(handles[band], (&raw mut params).cast::<c_void>())
            .map_err(|e| PlayerError::BassError(format!("Cannot set EQ parameters: {e}")))?;

        Ok(())
    }

    fn equalizer(&self) -> [i32; 10] {
        let mut gains = [0i32; 10];
        if self.is_midi_file.load(Ordering::SeqCst) {
            return gains;
        }
        let stream = *lock_or_recover(&self.stream);
        if stream == 0 {
            return gains;
        }
        let handles = lock_or_recover(&self.eq_handles);
        for (i, handle) in handles.iter().enumerate() {
            if *handle == 0 {
                continue;
            }
            let mut params = sys::BASS_BFX_PEAKEQ {
                lBand: i as i32,
                fBandwidth: 0.5,
                fGain: 0.0,
                fQ: 1.0,
                lChannel: 0,
            };
            if sys::BASS_FXGetParameters(*handle, (&raw mut params).cast::<c_void>()).is_ok() {
                gains[i] = params.fGain.round() as i32;
            }
        }
        gains
    }

    fn set_reverb(&self, mix: u32, time: u32) -> Result<()> {
        if self.is_midi_file.load(Ordering::SeqCst) {
            return Ok(());
        }
        let stream = *lock_or_recover(&self.stream);
        if stream == 0 {
            return Ok(());
        }

        let mut rev_handle = lock_or_recover(&self.reverb_handle);
        if *rev_handle == 0 {
            *rev_handle = sys::BASS_ChannelSetFX(stream, sys::BASS_DX8_REVERB, 1)
                .map_err(|e| PlayerError::BassError(format!("Cannot create reverb FX: {e}")))?;
        }

        // Convert mix (0-100) to dB (-96 to 0)
        let mix_db = if mix == 0 { -96.0 } else { (mix as f32 / 100.0) * 20.0 - 30.0 };
        let time_ms = (time as f32).clamp(1.0, 3000.0);

        let params = sys::BASS_DX8_REVERB_PARAMETERS {
            fInGain: 0.0,
            fReverbMix: mix_db,
            fReverbTime: time_ms,
            fHighFreqRTRatio: 0.001,
        };

        sys::BASS_FXSetParameters(*rev_handle, (&raw const params).cast::<c_void>())
            .map_err(|e| PlayerError::BassError(format!("Cannot set reverb parameters: {e}")))?;

        Ok(())
    }

    fn clear_reverb(&self) -> Result<()> {
        if self.is_midi_file.load(Ordering::SeqCst) {
            return Ok(());
        }
        let stream = *lock_or_recover(&self.stream);
        let rev_handle = *lock_or_recover(&self.reverb_handle);
        if stream != 0 && rev_handle != 0 {
            let _ = sys::BASS_ChannelRemoveFX(stream, rev_handle);
        }
        *lock_or_recover(&self.reverb_handle) = 0;
        Ok(())
    }

    fn fft_data(&self) -> Vec<f32> {
        self.fft_data_with_size(512)
    }

    fn fft_data_with_size(&self, fft_size: u32) -> Vec<f32> {
        let tempo = *lock_or_recover(&self.tempo_stream);
        if tempo == 0 {
            return vec![0.0; (fft_size / 2) as usize];
        }

        let flag = match fft_size {
            256 => sys::BASS_DATA_FFT256,
            1024 => sys::BASS_DATA_FFT1024,
            2048 => sys::BASS_DATA_FFT2048,
            _ => sys::BASS_DATA_FFT512,
        };
        let half = (fft_size / 2) as usize;
        let mut fft = vec![0.0f32; half];
        sys::BASS_ChannelGetData(tempo, fft.as_mut_ptr().cast::<c_void>(), flag);
        fft
    }

    fn song_is_over(&self) -> bool {
        let tempo = *lock_or_recover(&self.tempo_stream);
        tempo != 0 && sys::BASS_ChannelIsActive(tempo) == sys::BASS_ACTIVE_STOPPED
    }

    fn is_midi(&self) -> bool {
        self.is_midi_file.load(Ordering::SeqCst)
    }

    fn set_replaygain(&self, gain_db: f32) {
        BassEngine::set_replaygain(self, gain_db);
    }

    fn crossfade_out(&self, time_ms: u32) {
        let ch = *lock_or_recover(&self.tempo_stream);
        if ch == 0 { return; }
        let _ = sys::BASS_ChannelSlideAttribute(ch, sys::BASS_ATTRIB_VOL, 0.0, time_ms);
    }
}

impl BassEngine {
    /// 判断当前是否处于降级模式（没有 BASS_FX，tempo_stream 就是原 decode stream）。
    /// 降级模式下 `BASS_ATTRIB_TEMPO` / `BASS_ATTRIB_TEMPO_PITCH` 都不可用。
    fn is_fallback_mode(&self) -> bool {
        let stream = *lock_or_recover(&self.stream);
        let tempo = *lock_or_recover(&self.tempo_stream);
        stream != 0 && stream == tempo
    }

    fn apply_speed(&self, tempo: Dword, speed: f32) -> Result<()> {
        // 没有 BASS_FX 时降级用原 stream，BASS_ATTRIB_TEMPO 不可用，直接跳过
        if self.is_fallback_mode() {
            tracing::debug!("[BASS] fallback mode: skip apply_speed({})", speed);
            return Ok(());
        }
        let tempo_attr = (speed - 1.0) * 100.0; // BASS tempo: 0 = normal, -95 = 5% speed, +5000 = 50x
        sys::BASS_ChannelSetAttribute(tempo, sys::BASS_ATTRIB_TEMPO, tempo_attr)
            .map_err(|e| PlayerError::BassError(format!("Set speed failed: {e}")))
    }

    fn apply_pitch(&self, tempo: Dword, pitch: i32) -> Result<()> {
        // 没有 BASS_FX 时降级用原 stream，BASS_ATTRIB_TEMPO_PITCH 不可用，直接跳过
        if self.is_fallback_mode() {
            tracing::debug!("[BASS] fallback mode: skip apply_pitch({})", pitch);
            return Ok(());
        }
        let pitch_attr = pitch as f32;
        sys::BASS_ChannelSetAttribute(tempo, sys::BASS_ATTRIB_TEMPO_PITCH, pitch_attr)
            .map_err(|e| PlayerError::BassError(format!("Set pitch failed: {e}")))
    }

    pub fn set_fade(&self, enabled: bool, time_ms: u32) {
        self.fade_effect.store(enabled, Ordering::SeqCst);
        self.fade_time.store(time_ms, Ordering::SeqCst);
    }

    /// Set `ReplayGain` adjustment (dB). Call before or during playback.
    pub fn set_replaygain(&self, gain_db: f32) {
        self.replaygain_db.store(gain_db.to_bits(), Ordering::SeqCst);
        let ch = *lock_or_recover(&self.tempo_stream);
        if ch != 0 {
            let _ = sys::BASS_ChannelSetAttribute(ch, sys::BASS_ATTRIB_DB_GAIN, gain_db);
        }
    }

    /// Preload the next track in the background. Creates an mmap + BASS stream
    /// so the next `open()` call can skip file I/O.
    pub fn preload_next(&self, path: &str) {
        let file = match std::fs::File::open(path) {
            Ok(f) => f,
            Err(e) => { tracing::warn!("[BASS] preload_open failed for '{path}': {e}"); return; }
        };
        let file_len = match file.metadata() {
            Ok(m) => m.len() as usize,
            Err(_) => return,
        };
        let mmap = match unsafe { memmap2::Mmap::map(&file) } {
            Ok(m) => m,
            Err(e) => { tracing::warn!("[BASS] preload mmap failed for '{path}': {e}"); return; }
        };
        let ptr = mmap.as_ptr().cast::<c_void>();
        let bass_fx_available = sys::is_bass_fx_loaded();
        let flags = if bass_fx_available {
            sys::BASS_STREAM_DECODE | sys::BASS_SAMPLE_FLOAT
        } else {
            sys::BASS_SAMPLE_FLOAT
        };
        let stream = match sys::BASS_StreamCreateFile(1, ptr, 0, file_len as u64, flags) {
            Ok(s) => s,
            Err(e) => { tracing::warn!("[BASS] preload BASS_StreamCreateFile failed for '{path}': {e}"); return; }
        };
        let tempo = if bass_fx_available {
            match sys::BASS_FX_TempoCreate(stream, sys::BASS_FX_FREESOURCE | sys::BASS_FX_TEMPO_ALGO_LINEAR) {
                Ok(h) => h,
                Err(e) => {
                    tracing::warn!("[BASS] preload BASS_FX_TempoCreate failed: {e}");
                    stream
                }
            }
        } else {
            stream
        };
        let mut preload = lock_or_recover(&self.preload);
        if let Some(old) = preload.replace(MappedTrack { path: path.to_string(), mmap, stream, tempo_stream: tempo }) {
            let _ = sys::BASS_StreamFree(old.tempo_stream);
            if old.stream != old.tempo_stream {
                let _ = sys::BASS_StreamFree(old.stream);
            }
        }
    }
}

impl BassEngine {
    /// List available audio output devices
    pub fn list_devices() -> Vec<(i32, String)> {
        let mut devices = Vec::new();
        let mut info = sys::BASS_DEVICEINFO {
            name: std::ptr::null(),
            driver: std::ptr::null(),
            flags: 0,
        };
        let mut idx: u32 = 0;
        while sys::BASS_GetDeviceInfo(idx, &raw mut info) {
            if !info.name.is_null() {
                let name = String::from_utf16_lossy(
                    unsafe { std::slice::from_raw_parts(info.name, 256) }
                ).trim_matches('\0').to_string();
                devices.push((idx as i32, name));
            }
            idx += 1;
        }
        devices
    }
}

type Dword = u32;

impl Drop for BassEngine {
    fn drop(&mut self) {
        let _ = self.uninit();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bass_engine_new_defaults() {
        let engine = BassEngine::new();
        assert_eq!(*lock_or_recover(&engine.stream), 0);
        assert_eq!(*lock_or_recover(&engine.tempo_stream), 0);
        assert_eq!(engine.volume.load(Ordering::SeqCst), 80);
        assert_eq!(f32::from_bits(engine.speed.load(Ordering::SeqCst)), 1.0);
        assert_eq!(engine.pitch.load(Ordering::SeqCst), 0);
        assert_eq!(engine.fade_time.load(Ordering::SeqCst), 500);
        assert_eq!(f32::from_bits(engine.replaygain_db.load(Ordering::SeqCst)), 0.0);
    }

    #[test]
    fn bass_engine_scalar_state_roundtrip() {
        let engine = BassEngine::new();
        // 没有打开的流（tempo_stream == 0）时 setter 只更新内部状态，不会触碰音频设备。
        engine.set_volume(37).expect("set_volume must succeed without a stream");
        assert_eq!(engine.volume(), 37);

        engine.set_volume(999).expect("out-of-range volume is clamped");
        assert_eq!(engine.volume(), 100);

        engine.set_speed(1.5).expect("set_speed must succeed without a stream");
        assert!((engine.speed() - 1.5).abs() < f32::EPSILON);

        engine.set_speed(9.0).expect("out-of-range speed is clamped");
        assert!((engine.speed() - 4.0).abs() < f32::EPSILON);

        engine.set_pitch(-3).expect("set_pitch must succeed without a stream");
        assert_eq!(engine.pitch(), -3);

        engine.set_pitch(99).expect("out-of-range pitch is clamped");
        assert_eq!(engine.pitch(), 12);
    }

    #[test]
    fn bass_engine_name() {
        let engine = BassEngine::new();
        assert_eq!(engine.name(), "BASS");
    }

    #[test]
    fn bass_engine_set_fade() {
        let engine = BassEngine::new();
        engine.set_fade(false, 1000);
        assert!(!engine.fade_effect.load(Ordering::SeqCst));
        assert_eq!(engine.fade_time.load(Ordering::SeqCst), 1000);

        engine.set_fade(true, 200);
        assert!(engine.fade_effect.load(Ordering::SeqCst));
        assert_eq!(engine.fade_time.load(Ordering::SeqCst), 200);
    }

    #[test]
    fn bass_engine_set_replaygain_stores_value() {
        let engine = BassEngine::new();
        engine.set_replaygain(3.5);
        assert_eq!(f32::from_bits(engine.replaygain_db.load(Ordering::SeqCst)), 3.5);
    }

    #[test]
    fn bass_engine_is_fallback_mode_no_stream() {
        let engine = BassEngine::new();
        // No streams opened, should not be fallback mode
        assert!(!engine.is_fallback_mode());
    }

    #[test]
    fn bass_engine_default_state() {
        let engine = BassEngine::new();
        assert!(matches!(*lock_or_recover(&engine.state), EngineState::Stopped));
    }
}
