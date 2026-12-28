//! Merekam video MP4 (H.264 dan AAC) dengan penyandi bawaan Windows. Berjalan di thread sendiri,
//! jadi gambar di layar tidak ikut melambat. Suara hanya dibaca selama merekam.
use super::{core::Message, wide, Mailbox};
use crate::{film::{nv12, Mixer, RATE}, settings::Sound};
use std::{path::PathBuf, sync::mpsc::{Receiver, RecvTimeoutError, Sender}, thread::JoinHandle, time::{Duration, Instant}};
use windows::{
    core::{Result, GUID, PCWSTR},
    Win32::{Media::{Audio::*, MediaFoundation::*}, System::Com::*},
};

const FRAMES: u32 = 30;
/// Satuan waktu Media Foundation: 100 nanodetik.
const SECOND: f64 = 1e7;

pub struct Shot {
    pub pixels: Vec<u32>,
    pub time: Instant,
}

/// Satu video. Selesai saat pengirim gambarnya dilepas.
pub struct Job {
    pub file: PathBuf,
    pub size: (usize, usize),
    pub sound: Sound,
    pub shots: Receiver<Shot>,
    /// Memori gambar yang sudah ditulis, untuk dipakai lagi.
    pub used: Sender<Vec<u32>>,
}

pub fn record(mut job: Job, mailbox: Mailbox) -> JoinHandle<()> {
    std::thread::spawn(move || {
        let done = unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            MFStartup(MF_VERSION, MFSTARTUP_FULL).and_then(|_| {
                let done = write(&mut job, &mailbox);
                let _ = MFShutdown();
                done
            })
        };
        if done.is_err() {
            let _ = std::fs::remove_file(&job.file); // Berkasnya belum lengkap, jadi tidak bisa diputar
        }
        mailbox.send(Message::Recorded(done.map_err(|error| error.code().0)));
    })
}

struct Writer {
    writer: IMFSinkWriter,
    video: u32,
    audio: Option<u32>,
}

unsafe fn kind(major: &GUID, sub: &GUID, numbers: &[(&GUID, u32)], pairs: &[(&GUID, u32, u32)]) -> Result<IMFMediaType> {
    let kind = MFCreateMediaType()?;
    kind.SetGUID(&MF_MT_MAJOR_TYPE, major)?;
    kind.SetGUID(&MF_MT_SUBTYPE, sub)?;
    for (key, value) in numbers {
        kind.SetUINT32(*key, *value)?;
    }
    for (key, a, b) in pairs {
        kind.SetUINT64(*key, (*a as u64) << 32 | *b as u64)?;
    }
    Ok(kind)
}

/// `hardware` = memakai penyandi di kartu grafis, `colors` = menuliskan jenis warnanya dengan lengkap.
unsafe fn open(job: &Job, hardware: bool, colors: bool) -> Result<Writer> {
    let mut options = None;
    MFCreateAttributes(&mut options, 2)?;
    let options = options.unwrap();
    options.SetUINT32(&MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, hardware as u32)?;
    options.SetGUID(&MF_TRANSCODE_CONTAINERTYPE, &MFTranscodeContainerType_MPEG4)?;
    let file = wide(&job.file.to_string_lossy());
    let writer = MFCreateSinkWriterFromURL(PCWSTR(file.as_ptr()), None, &options)?;

    let (width, height) = (job.size.0 as u32, job.size.1 as u32);
    let pairs = [(&MF_MT_FRAME_SIZE, width, height), (&MF_MT_FRAME_RATE, FRAMES, 1), (&MF_MT_PIXEL_ASPECT_RATIO, 1, 1)];
    let mut basic = vec![(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)];
    if colors {
        basic.extend([(&MF_MT_YUV_MATRIX, MFVideoTransferMatrix_BT709.0 as u32), (&MF_MT_VIDEO_NOMINAL_RANGE, MFNominalRange_16_235.0 as u32), (&MF_MT_VIDEO_PRIMARIES, MFVideoPrimaries_BT709.0 as u32), (&MF_MT_TRANSFER_FUNCTION, MFVideoTransFunc_709.0 as u32)]);
    }
    let mut packed = basic.clone();
    // Sekitar 8 juta bit per detik untuk 720p, dan 16 juta untuk 1080p
    packed.push((&MF_MT_AVG_BITRATE, (width * height * 8).clamp(2_500_000, 16_000_000)));
    if colors {
        packed.push((&MF_MT_MPEG2_PROFILE, eAVEncH264VProfile_High.0 as u32));
    }
    let video = writer.AddStream(&kind(&MFMediaType_Video, &MFVideoFormat_H264, &packed, &pairs)?)?;
    writer.SetInputMediaType(video, &kind(&MFMediaType_Video, &MFVideoFormat_NV12, &basic, &pairs)?, None)?;

    let mut audio = None;
    if job.sound != Sound::Off {
        let shape = [(&MF_MT_AUDIO_SAMPLES_PER_SECOND, RATE as u32), (&MF_MT_AUDIO_NUM_CHANNELS, 2), (&MF_MT_AUDIO_BITS_PER_SAMPLE, 16)];
        let bytes = |count| [&shape[..], &[(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, count)]].concat();
        let stream = writer.AddStream(&kind(&MFMediaType_Audio, &MFAudioFormat_AAC, &bytes(24_000), &[])?)?;
        let plain = [&bytes(RATE as u32 * 4)[..], &[(&MF_MT_AUDIO_BLOCK_ALIGNMENT, 4)]].concat();
        writer.SetInputMediaType(stream, &kind(&MFMediaType_Audio, &MFAudioFormat_PCM, &plain, &[])?, None)?;
        audio = Some(stream);
    }
    writer.BeginWriting()?;
    Ok(Writer { writer, video, audio })
}

impl Writer {
    /// `fill` mengisi memorinya. Waktu dalam detik.
    unsafe fn put(&self, stream: u32, bytes: usize, time: f64, length: f64, fill: impl FnOnce(&mut [u8])) -> Result<()> {
        let buffer = MFCreateMemoryBuffer(bytes as u32)?;
        let mut first = std::ptr::null_mut();
        buffer.Lock(&mut first, None, None)?;
        // Aman: Windows baru saja menyediakan memori sebesar `bytes`
        fill(std::slice::from_raw_parts_mut(first, bytes));
        buffer.Unlock()?;
        buffer.SetCurrentLength(bytes as u32)?;
        let sample = MFCreateSample()?;
        sample.AddBuffer(&buffer)?;
        sample.SetSampleTime((time * SECOND) as i64)?;
        sample.SetSampleDuration((length * SECOND) as i64)?;
        self.writer.WriteSample(stream, &sample)
    }
}

unsafe fn write(job: &mut Job, mailbox: &Mailbox) -> Result<()> {
    // Kartu grafis lebih dulu. Kalau tidak bisa, prosesor yang bekerja.
    let mut output = Err(MF_E_TOPO_CODEC_NOT_FOUND.into());
    for (hardware, colors) in [(true, true), (false, true), (false, false)] {
        output = open(job, hardware, colors);
        if output.is_ok() {
            break;
        }
        // Percobaan yang gagal bisa masih mengunci berkasnya, jadi yang berikutnya memakai nama baru
        let _ = std::fs::remove_file(&job.file);
        let name = job.file.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        job.file.set_file_name(format!("{name}-2.mp4"));
    }
    let output = output?;
    let mut ears: Vec<Ear> = match job.sound {
        Sound::Off => Vec::new(),
        Sound::Song => vec![Ear::new(eRender)],
        Sound::Voice => vec![Ear::new(eRender), Ear::new(eCapture)],
    };
    if ears.get_mut(1).is_some_and(|ear| !ear.connect()) {
        mailbox.send(Message::News("Mikrofon tidak bisa dibaca, jadi hanya lagunya yang direkam."));
    }
    let mut mixer = Mixer::new(ears.len());
    let (mut start, mut last, mut wrote) = (None::<Instant>, -1.0f64, 0usize);
    loop {
        let shot = match job.shots.recv_timeout(Duration::from_millis(10)) {
            Ok(shot) => Some(shot),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => break,
        };
        if let Some(shot) = shot {
            let begun = *start.get_or_insert(shot.time);
            let time = shot.time.saturating_duration_since(begun).as_secs_f64();
            if time > last && shot.pixels.len() == job.size.0 * job.size.1 {
                output.put(output.video, job.size.0 * job.size.1 * 3 / 2, time, 1.0 / FRAMES as f64, |out| nv12(&shot.pixels, job.size.0, job.size.1, out))?;
                (last, wrote) = (time, wrote + 1);
            }
            let _ = job.used.send(shot.pixels);
        }
        let Some(start) = start else { continue };
        for (i, ear) in ears.iter_mut().enumerate() {
            ear.hear(|samples, rate| mixer.hear(i, samples.iter().copied(), rate, start.elapsed().as_secs_f64()));
        }
        put_sound(&output, mixer.take(start.elapsed().as_secs_f64(), false))?;
    }
    if wrote == 0 {
        return Err(MF_E_SINK_NO_SAMPLES_PROCESSED.into());
    }
    put_sound(&output, mixer.take(last + 1.0 / FRAMES as f64, true))?;
    output.writer.Finalize()
}

unsafe fn put_sound(output: &Writer, (at, samples): (usize, Vec<i16>)) -> Result<()> {
    let Some(stream) = output.audio.filter(|_| !samples.is_empty()) else { return Ok(()) };
    let seconds = |count: usize| count as f64 / RATE as f64;
    output.put(stream, samples.len() * 2, seconds(at), seconds(samples.len() / 2), |out| {
        for (out, sample) in out.chunks_exact_mut(2).zip(&samples) {
            out.copy_from_slice(&sample.to_le_bytes());
        }
    })
}

/// Satu sumber suara: yang keluar dari komputer (`eRender`) atau mikrofon (`eCapture`).
struct Ear {
    flow: EDataFlow,
    open: Option<Open>,
    checked: Instant,
    samples: Vec<[f32; 2]>,
}

struct Open {
    client: IAudioClient,
    reader: IAudioCaptureClient,
    name: String,
    rate: f64,
    channels: usize,
    bits: u16,
}

impl Drop for Open {
    fn drop(&mut self) {
        unsafe { let _ = self.client.Stop(); }
    }
}

unsafe fn device(flow: EDataFlow) -> Result<(IMMDevice, String)> {
    let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
    let device = devices.GetDefaultAudioEndpoint(flow, eConsole)?;
    let id = device.GetId()?;
    let name = id.to_string().unwrap_or_default();
    CoTaskMemFree(Some(id.0 as _));
    Ok((device, name))
}

impl Open {
    unsafe fn new(flow: EDataFlow) -> Result<Open> {
        let (device, name) = device(flow)?;
        let client: IAudioClient = device.Activate(CLSCTX_ALL, None)?;
        let format = client.GetMixFormat()?;
        let (rate, channels, bits) = ((*format).nSamplesPerSec as f64, (*format).nChannels.max(1) as usize, (*format).wBitsPerSample);
        let flags = if flow == eRender { AUDCLNT_STREAMFLAGS_LOOPBACK } else { 0 };
        let started = client.Initialize(AUDCLNT_SHAREMODE_SHARED, flags, 5_000_000, 0, format, None);
        CoTaskMemFree(Some(format as _));
        started?;
        let reader = client.GetService()?;
        client.Start()?;
        Ok(Open { client, reader, name, rate, channels, bits })
    }

    unsafe fn read(&self, samples: &mut Vec<[f32; 2]>) -> Result<()> {
        while self.reader.GetNextPacketSize()? > 0 {
            let (mut data, mut frames, mut flags) = (std::ptr::null_mut(), 0, 0);
            self.reader.GetBuffer(&mut data, &mut frames, &mut flags, None, None)?;
            let count = frames as usize * self.channels;
            let right = self.channels.min(2) - 1;
            if flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || data.is_null() {
                samples.resize(samples.len() + frames as usize, [0.0; 2]);
            } else if self.bits == 16 {
                let all = std::slice::from_raw_parts(data as *const i16, count);
                samples.extend(all.chunks_exact(self.channels).map(|s| [s[0], s[right]].map(|v| v as f32 / 32768.0)));
            } else {
                let all = std::slice::from_raw_parts(data as *const f32, count);
                samples.extend(all.chunks_exact(self.channels).map(|s| [s[0], s[right]]));
            }
            self.reader.ReleaseBuffer(frames)?;
        }
        Ok(())
    }
}

impl Ear {
    fn new(flow: EDataFlow) -> Ear {
        Ear { flow, open: None, checked: Instant::now() - Duration::from_secs(9), samples: Vec::new() }
    }

    unsafe fn connect(&mut self) -> bool {
        self.checked = Instant::now();
        // Perangkat suara bisa berganti di tengah rekaman, misalnya saat memasang headphone
        if !self.open.as_ref().is_some_and(|open| device(self.flow).is_ok_and(|(_, name)| name == open.name)) {
            self.open = Open::new(self.flow).ok();
        }
        self.open.is_some()
    }

    unsafe fn hear(&mut self, work: impl FnOnce(&[[f32; 2]], f64)) {
        if self.checked.elapsed() > Duration::from_secs(2) {
            self.connect();
        }
        let Some(open) = &self.open else { return };
        self.samples.clear();
        let done = open.read(&mut self.samples);
        if !self.samples.is_empty() {
            work(&self.samples, open.rate);
        }
        if done.is_err() {
            self.open = None;
        }
    }
}
