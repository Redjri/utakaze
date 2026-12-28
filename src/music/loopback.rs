//! Mendengarkan suara yang keluar dari komputer untuk mencari beat.
//! Suaranya hanya dianalisis saat itu juga: tidak direkam ke berkas atau dikirim.
use super::beat::{BassMeter, BeatTracker};
use crate::ai::Resampler;
use std::{sync::{atomic::{AtomicBool, Ordering}, Arc}, thread, time::{Duration, Instant}};
use windows::{
    core::Result,
    Win32::{
        Media::Audio::*,
        System::Com::*,
    },
};

pub enum Heard {
    Beat(f32),
    Working(bool),
    /// Suara 16 kHz selama seperempat detik, untuk Lirik AI.
    Sound(Vec<f32>),
}

/// Lirik AI sedang membutuhkan suaranya.
pub static SOUND: AtomicBool = AtomicBool::new(false);

/// Berhenti sendiri saat `wanted` menjadi false.
pub fn listen(wanted: Arc<AtomicBool>, send: impl Fn(Heard) + Send + 'static) {
    thread::spawn(move || {
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        while wanted.load(Ordering::Relaxed) {
            if unsafe { capture(&wanted, &send) }.is_err() {
                send(Heard::Working(false));
                thread::sleep(Duration::from_secs(3));
            }
        }
    });
}

unsafe fn capture(wanted: &AtomicBool, send: &impl Fn(Heard)) -> Result<()> {
    let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
    let current = || -> Result<(IMMDevice, String)> {
        let device = devices.GetDefaultAudioEndpoint(eRender, eConsole)?;
        let id = device.GetId()?;
        let name = id.to_string().unwrap_or_default();
        CoTaskMemFree(Some(id.0 as _));
        Ok((device, name))
    };
    let (device, name) = current()?;
    let client: IAudioClient = device.Activate(CLSCTX_ALL, None)?;
    let format = client.GetMixFormat()?;
    let (rate, channels, bits) = ((*format).nSamplesPerSec as f64, (*format).nChannels.max(1) as usize, (*format).wBitsPerSample);
    let started = client.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK, 2_000_000, 0, format, None);
    CoTaskMemFree(Some(format as _));
    started?;
    let reader: IAudioCaptureClient = client.GetService()?;
    client.Start()?;
    send(Heard::Working(true));

    let (mut meter, mut tracker) = (BassMeter::new(rate), BeatTracker::default());
    let (mut resampler, mut sound) = (Resampler::new(rate), Vec::new());
    let clock = Instant::now();
    let mut checked = Instant::now();
    while wanted.load(Ordering::Relaxed) {
        thread::sleep(Duration::from_millis(10));
        // Perangkat suara berganti, misalnya memasang headphone: sambungkan lagi
        if checked.elapsed() > Duration::from_secs(2) {
            checked = Instant::now();
            if current()?.1 != name {
                break;
            }
        }
        while reader.GetNextPacketSize()? > 0 {
            let (mut data, mut frames, mut flags) = (std::ptr::null_mut(), 0, 0);
            reader.GetBuffer(&mut data, &mut frames, &mut flags, None, None)?;
            let count = frames as usize * channels;
            let silent = flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0;
            let now = clock.elapsed().as_secs_f64();
            let wants_sound = SOUND.load(Ordering::Relaxed);
            for frame in 0..frames as usize {
                let sample = if silent || data.is_null() {
                    0.0
                } else if bits == 16 {
                    let samples = std::slice::from_raw_parts(data as *const i16, count);
                    samples[frame * channels..][..channels].iter().map(|s| *s as f64 / 32768.0).sum::<f64>()
                } else {
                    let samples = std::slice::from_raw_parts(data as *const f32, count);
                    samples[frame * channels..][..channels].iter().map(|s| *s as f64).sum::<f64>()
                };
                if wants_sound {
                    resampler.push((sample / channels as f64) as f32, &mut sound);
                }
                if let Some(level) = meter.push(sample / channels as f64) {
                    let time = now - (frames as usize - frame) as f64 / rate;
                    if let Some(strength) = tracker.process(level, time) {
                        send(Heard::Beat(strength));
                    }
                }
            }
            reader.ReleaseBuffer(frames)?;
            if !wants_sound {
                sound.clear();
            } else if sound.len() >= 4000 {
                send(Heard::Sound(std::mem::take(&mut sound)));
            }
        }
    }
    client.Stop()
}
