//! Membaca webcam lewat Media Foundation, bagian bawaan Windows. Gambarnya hanya
//! diolah di komputer ini, dan tidak dikirim ke mana pun.
use super::{core::Message, show_camera::{self, Show}, Mailbox};
use crate::{control::CameraState, stage::{crop, fit, Photo}, studio::{Darkroom, Order}};
use std::{sync::{atomic::{AtomicBool, Ordering}, Arc, Mutex}, time::{Duration, Instant}};
use windows::{
    core::{Interface, Result, GUID, PWSTR},
    Win32::{Foundation::E_ACCESSDENIED, Media::MediaFoundation::*, System::Com::*},
};

/// Pilihan pengguna yang memengaruhi cara gambar diolah.
#[derive(Clone, Default, PartialEq)]
pub struct Wanted {
    /// Alamat kamera. Kosong = pilih sendiri.
    pub id: String,
    /// Tinggi gambar yang diminta dari kamera.
    pub tall: u32,
    /// Ukurannya diisi nanti, sesuai bentuk gambar kameranya.
    pub order: Order,
}

/// Dipakai bersama oleh thread kamera dan thread yang menggambar.
#[derive(Default)]
pub struct Shared {
    pub wanted: Mutex<Wanted>,
    pub photo: Mutex<Option<Arc<Photo>>>,
    /// Ruang untuk gambarnya. Gambar kamera diolah pas seukuran ini, tidak lebih besar.
    pub area: Mutex<(usize, usize)>,
    pub stop: AtomicBool,
}

/// Kabar untuk jendela pengaturan: keadaan kamera, dan daftar (alamat, nama).
pub type Report = (CameraState, Vec<(String, String)>);

/// Kalau mengolah satu gambar lebih lama dari ini, sebagian gambar kamera dilewati.
const WORK_LIMIT: f32 = 0.03;

pub fn watch(shared: Arc<Shared>, mailbox: Mailbox) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let started = MFStartup(MF_VERSION, MFSTARTUP_LITE).is_ok();
        let mut last = None;
        let mut tell = |state: CameraState, found: &[Found]| {
            let now = (state, found.iter().map(|f| (f.id.clone(), f.name.clone())).collect::<Vec<_>>());
            if last.as_ref() != Some(&now) {
                last = Some(now.clone());
                mailbox.send(Message::Camera(now));
            }
        };
        let mut room = Darkroom::default();
        #[cfg(feature = "photo")]
        if let Some(photo) = std::env::var_os("UTAKAZE_PHOTO").and_then(|file| resvg::tiny_skia::Pixmap::load_png(file).ok()) {
            tell(CameraState::Live, &[]);
            let raw: Vec<u32> = photo.pixels().iter().map(|p| 0xff000000 | (p.red() as u32) << 16 | (p.green() as u32) << 8 | p.blue() as u32).collect();
            while !shared.stop.load(Ordering::Relaxed) {
                let settings = shared.wanted.lock().unwrap().clone();
                let size = (photo.width() as usize, photo.height() as usize);
                show(|y| &raw[y * size.0..][..size.0], size, &settings.order, &shared, &mut room);
                std::thread::sleep(Duration::from_millis(20));
            }
        }
        while !shared.stop.load(Ordering::Relaxed) {
            let found = find().unwrap_or_default();
            let wanted = shared.wanted.lock().unwrap().clone();
            // Kamera buatan aplikasi (misalnya OBS) hanya dipakai kalau dipilih sendiri
            let real = |f: &&Found| matches!(f.device, Device::Webcam(_)) && !f.name.to_lowercase().contains("virtual");
            // Kamera pilihan yang hilang tidak diganti diam-diam. Pemakai avatar tidak boleh
            // tiba-tiba terlihat wajah aslinya karena VTube Studio tertutup.
            let chosen = if wanted.id.is_empty() { found.iter().find(real) } else { found.iter().find(|f| f.id == wanted.id) };
            let state = match chosen {
                _ if !started => CameraState::Missing,
                None if wanted.id.is_empty() => CameraState::Missing,
                None => CameraState::Lost,
                Some(camera) => match open(camera, &wanted, &shared, &mut room, || tell(CameraState::Live, &found)) {
                    Ok(()) => continue, // Kamera diganti, atau aplikasi ditutup
                    Err(error) if error.code() == E_ACCESSDENIED => CameraState::Denied,
                    Err(_) => CameraState::Busy,
                },
            };
            *shared.photo.lock().unwrap() = None;
            tell(state, &found);
            // Coba lagi sebentar lagi, mungkin kameranya baru dipasang
            for _ in 0..20 {
                if shared.stop.load(Ordering::Relaxed) || shared.wanted.lock().unwrap().id != wanted.id {
                    break;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
        }
        if started {
            let _ = MFShutdown();
        }
    })
}

struct Found {
    id: String,
    name: String,
    device: Device,
}

enum Device {
    Webcam(IMFActivate),
    /// Dibuat oleh aplikasi lain, misalnya VTube Studio.
    Virtual(IMoniker),
}

unsafe fn text(device: &IMFActivate, key: &GUID) -> String {
    let (mut value, mut length) = (PWSTR::null(), 0);
    if device.GetAllocatedString(key, &mut value, &mut length).is_err() {
        return String::new();
    }
    let text = value.to_string().unwrap_or_default();
    CoTaskMemFree(Some(value.0 as _));
    text
}

unsafe fn find() -> Result<Vec<Found>> {
    let mut found = webcams().unwrap_or_default();
    for (id, name, device) in show_camera::find() {
        if found.iter().all(|other| other.name != name) {
            found.push(Found { id, name, device: Device::Virtual(device) });
        }
    }
    Ok(found)
}

unsafe fn webcams() -> Result<Vec<Found>> {
    let mut filter = None;
    MFCreateAttributes(&mut filter, 1)?;
    let filter = filter.unwrap();
    filter.SetGUID(&MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE, &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_GUID)?;
    let (mut list, mut count) = (std::ptr::null_mut(), 0);
    MFEnumDeviceSources(&filter, &mut list, &mut count)?;
    let mut found = Vec::new();
    for i in 0..count as usize {
        if let Some(device) = (*list.add(i)).take() {
            found.push(Found { id: text(&device, &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_SYMBOLIC_LINK), name: text(&device, &MF_DEVSOURCE_ATTRIBUTE_FRIENDLY_NAME), device: Device::Webcam(device) });
        }
    }
    CoTaskMemFree(Some(list as _));
    Ok(found)
}

/// Dua angka 32 bit yang disimpan dalam satu angka 64 bit.
unsafe fn pair(kind: &IMFMediaType, key: &GUID) -> (u32, u32) {
    kind.GetUINT64(key).map_or((0, 0), |v| ((v >> 32) as u32, v as u32))
}

/// Ukuran dan kecepatan yang paling mendekati yang diminta, 30 gambar per detik.
unsafe fn best_kind(reader: &IMFSourceReader, stream: u32, tall: f32) -> Option<IMFMediaType> {
    let mut best: Option<(f32, IMFMediaType)> = None;
    for i in 0.. {
        let Ok(kind) = reader.GetNativeMediaType(stream, i) else { break };
        let ((width, height), (count, per)) = (pair(&kind, &MF_MT_FRAME_SIZE), pair(&kind, &MF_MT_FRAME_RATE));
        if width == 0 || height == 0 {
            continue;
        }
        let rate = count as f32 / per.max(1) as f32;
        let size = (height as f32 / tall).ln().abs() + (width as f32 / height as f32 - 16.0 / 9.0).abs() * 0.3;
        let speed = (28.0 - rate).max(0.0) * 0.12 + (rate - 31.0).max(0.0) * 0.005;
        if best.as_ref().is_none_or(|(old, _)| size + speed < *old) {
            best = Some((size + speed, kind));
        }
    }
    best.map(|(_, kind)| kind)
}

/// Kamera yang terbuka. Dimatikan saat dilepas, supaya lampunya ikut padam.
struct Opened(IMFMediaSource);

impl Drop for Opened {
    fn drop(&mut self) {
        unsafe { let _ = self.0.Shutdown(); }
    }
}

/// Membaca satu kamera sampai diganti atau ditutup.
unsafe fn open(camera: &Found, wanted: &Wanted, shared: &Shared, room: &mut Darkroom, live: impl FnOnce()) -> Result<()> {
    match &camera.device {
        Device::Webcam(device) => read(device, wanted, shared, room, live),
        Device::Virtual(device) => read_virtual(device, wanted, shared, room, live),
    }
}

unsafe fn read_virtual(device: &IMoniker, wanted: &Wanted, shared: &Shared, room: &mut Darkroom, live: impl FnOnce()) -> Result<()> {
    let show = Show::open(device, wanted.tall)?;
    let (mut bytes, mut pixels, mut live) = (Vec::new(), Vec::new(), Some(live));
    loop {
        let settings = shared.wanted.lock().unwrap().clone();
        if shared.stop.load(Ordering::Relaxed) || settings.id != wanted.id || settings.tall != wanted.tall {
            return Ok(());
        }
        // Kalau komputernya lambat, gambar yang terlewat memang tidak pernah disimpan
        if show.next(&mut bytes, &mut pixels) {
            self::show(|y| &pixels[y * show.size.0..][..show.size.0], show.size, &settings.order, shared, room);
            if let Some(live) = live.take() {
                live();
            }
        }
    }
}

unsafe fn read(device: &IMFActivate, wanted: &Wanted, shared: &Shared, room: &mut Darkroom, live: impl FnOnce()) -> Result<()> {
    let stream = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
    let source = Opened(device.ActivateObject()?);
    let mut options = None;
    MFCreateAttributes(&mut options, 1)?;
    let options = options.unwrap();
    // Windows yang mengubah format kamera (MJPG, YUY2, NV12) menjadi warna biasa
    options.SetUINT32(&MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, 1)?;
    let reader = MFCreateSourceReaderFromMediaSource(&source.0, &options)?;
    if let Some(kind) = best_kind(&reader, stream, wanted.tall.max(1) as f32) {
        reader.SetCurrentMediaType(stream, None, &kind)?;
    }
    let plain = MFCreateMediaType()?;
    plain.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
    plain.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32)?;
    reader.SetCurrentMediaType(stream, None, &plain)?;
    let mut shape = shape_of(&reader, stream)?;

    let mut live = Some(live);
    let (mut number, mut every) = (0usize, 1usize);
    let mut spent = 0.0f32;
    loop {
        let settings = shared.wanted.lock().unwrap().clone();
        if shared.stop.load(Ordering::Relaxed) || settings.id != wanted.id || settings.tall != wanted.tall {
            return Ok(());
        }
        let (mut flags, mut sample) = (0, None);
        reader.ReadSample(stream, 0, None, Some(&mut flags), None, Some(&mut sample))?;
        if flags & MF_SOURCE_READERF_CURRENTMEDIATYPECHANGED.0 as u32 != 0 {
            shape = shape_of(&reader, stream)?;
        }
        if flags & (MF_SOURCE_READERF_ERROR.0 | MF_SOURCE_READERF_ENDOFSTREAM.0) as u32 != 0 {
            return Err(MF_E_HW_MFT_FAILED_START_STREAMING.into());
        }
        let Some(sample) = sample else { continue };
        number += 1;
        if number % every != 0 {
            continue; // Komputer lambat: lewati gambar ini daripada tertinggal
        }
        let started = Instant::now();
        let done = with_rows(&sample, shape, |first, pitch| {
            // Aman: with_rows sudah memeriksa ukuran dan letak setiap barisnya
            let row = |y: usize| unsafe { std::slice::from_raw_parts(first.offset(y as isize * pitch) as *const u32, shape.0) };
            show(row, (shape.0, shape.1), &settings.order, shared, room);
        });
        if done.is_err() {
            continue;
        }
        spent += (started.elapsed().as_secs_f32() - spent) * 0.1;
        every = (spent / WORK_LIMIT).ceil().clamp(1.0, 4.0) as usize;
        if let Some(live) = live.take() {
            live();
        }
    }
}

/// Mengolah satu gambar kamera, lalu menyerahkannya ke thread yang menggambar.
fn show<'a>(row: impl Fn(usize) -> &'a [u32], source: (usize, usize), order: &Order, shared: &Shared, room: &mut Darkroom) {
    let size = fit(crop(source, order.shape), *shared.area.lock().unwrap());
    let photo = room.process(row, source, &Order { size, ..*order });
    let old = shared.photo.lock().unwrap().replace(Arc::new(photo));
    // Memori gambar sebelumnya dipakai lagi kalau sudah tidak ditampilkan
    if let Some(old) = old.and_then(Arc::into_inner) {
        room.recycle(old);
    }
}

/// Lebar, tinggi, dan panjang satu baris dalam byte (minus = baris terbawah lebih dulu).
unsafe fn shape_of(reader: &IMFSourceReader, stream: u32) -> Result<(usize, usize, i32)> {
    let kind = reader.GetCurrentMediaType(stream)?;
    let (width, height) = pair(&kind, &MF_MT_FRAME_SIZE);
    let stride = kind.GetUINT32(&MF_MT_DEFAULT_STRIDE).map_or(width as i32 * 4, |v| v as i32);
    if width < 16 || height < 16 {
        return Err(MF_E_INVALIDMEDIATYPE.into());
    }
    Ok((width as usize, height as usize, stride))
}

/// Membuka gambar di memori kamera tanpa menyalinnya: letak baris teratas, dan jarak antarbaris.
unsafe fn with_rows(sample: &IMFSample, (width, height, stride): (usize, usize, i32), work: impl FnOnce(*const u8, isize)) -> Result<()> {
    let good = |first: *const u8, pitch: i32| pitch.unsigned_abs() as usize >= width * 4 && pitch % 4 == 0 && !first.is_null() && first as usize % 4 == 0;
    let buffer = sample.ConvertToContiguousBuffer()?;
    // Cara ini selalu memberi baris teratas, apa pun urutan barisnya
    if let Ok(flat) = buffer.cast::<IMF2DBuffer>() {
        let (mut first, mut pitch) = (std::ptr::null_mut(), 0);
        flat.Lock2D(&mut first, &mut pitch)?;
        let good = good(first, pitch);
        if good {
            work(first, pitch as isize);
        }
        flat.Unlock2D()?;
        return if good { Ok(()) } else { Err(MF_E_BUFFERTOOSMALL.into()) };
    }
    let (mut first, mut length) = (std::ptr::null_mut(), 0);
    buffer.Lock(&mut first, None, Some(&mut length))?;
    let line = stride.unsigned_abs() as usize;
    let good = good(first, stride) && length as usize >= line * height;
    if good {
        work(if stride < 0 { first.add(line * (height - 1)) } else { first }, stride as isize);
    }
    buffer.Unlock()?;
    if good { Ok(()) } else { Err(MF_E_BUFFERTOOSMALL.into()) }
}
