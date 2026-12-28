//! Membaca kamera virtual dari aplikasi lain, misalnya VTube Studio, VSeeFace, atau OBS.
//! Kamera seperti itu memakai DirectShow, jadi tidak muncul di Media Foundation.
#![allow(non_snake_case)]
use std::{ffi::c_void, sync::{Arc, Condvar, Mutex}, time::Duration};
use windows::{
    core::{implement, interface, Interface, Result, BOOL, GUID, HRESULT},
    Win32::{
        Foundation::*,
        Media::{DirectShow::*, MediaFoundation::*},
        System::{Com::{StructuredStorage::IPropertyBag, *}, Variant::{VARIANT, VT_BSTR}},
    },
};

const GRABBER: GUID = GUID::from_u128(0xc1f400a0_3f08_11d3_9f0b_006008039e37);
const NOWHERE: GUID = GUID::from_u128(0xc1f400a4_3f08_11d3_9f0b_006008039e37);

// Dua antarmuka lama Windows (qedit.dll) yang tidak ada di pustaka `windows`
#[interface("6b652fff-11fe-4fce-92ad-0266b5d7c78f")]
unsafe trait ISampleGrabber: windows_core::IUnknown {
    fn SetOneShot(&self, once: BOOL) -> HRESULT;
    fn SetMediaType(&self, kind: *const AM_MEDIA_TYPE) -> HRESULT;
    fn GetConnectedMediaType(&self, kind: *mut AM_MEDIA_TYPE) -> HRESULT;
    fn SetBufferSamples(&self, keep: BOOL) -> HRESULT;
    fn GetCurrentBuffer(&self, size: *mut i32, buffer: *mut i32) -> HRESULT;
    fn GetCurrentSample(&self, sample: *mut *mut c_void) -> HRESULT;
    fn SetCallback(&self, callback: *mut c_void, way: i32) -> HRESULT;
}

#[interface("0579154a-2b53-4994-b0d0-e773148eff85")]
unsafe trait ISampleGrabberCB: windows_core::IUnknown {
    fn SampleCB(&self, time: f64, sample: *mut c_void) -> HRESULT;
    fn BufferCB(&self, time: f64, data: *const u8, length: i32) -> HRESULT;
}

#[derive(Default)]
struct Inbox {
    /// Gambar mentah terbaru. Kosong kalau sudah diambil.
    picture: Mutex<Vec<u8>>,
    bell: Condvar,
}

#[implement(ISampleGrabberCB)]
struct Listener(Arc<Inbox>);

impl ISampleGrabberCB_Impl for Listener_Impl {
    unsafe fn SampleCB(&self, _: f64, _: *mut c_void) -> HRESULT {
        S_OK
    }

    unsafe fn BufferCB(&self, _: f64, data: *const u8, length: i32) -> HRESULT {
        if !data.is_null() && length > 0 {
            let mut picture = self.0.picture.lock().unwrap();
            picture.clear();
            // Aman: DirectShow menjamin `length` byte selama panggilan ini
            picture.extend_from_slice(std::slice::from_raw_parts(data, length as usize));
            self.0.bell.notify_one();
        }
        S_OK
    }
}

/// Bentuk data gambar yang bisa kita baca sendiri.
#[derive(Clone, Copy, PartialEq)]
enum Raw {
    Rgb32,
    Rgb24,
    Yuy2,
    Nv12,
    I420,
}

const RAWS: [(GUID, Raw); 7] = [
    (MEDIASUBTYPE_NV12, Raw::Nv12),
    (MEDIASUBTYPE_YUY2, Raw::Yuy2),
    (MEDIASUBTYPE_RGB32, Raw::Rgb32),
    (MEDIASUBTYPE_ARGB32, Raw::Rgb32),
    (MEDIASUBTYPE_RGB24, Raw::Rgb24),
    (MEDIASUBTYPE_IYUV, Raw::I420),
    (GUID::from_u128(0x30323449_0000_0010_8000_00aa00389b71), Raw::I420), // "I420"
];

unsafe fn text(bag: &IPropertyBag, name: windows::core::PCWSTR) -> Option<String> {
    let mut value = VARIANT::default();
    bag.Read(name, &mut value, None).ok()?;
    // Aman: isinya hanya dibaca kalau jenisnya memang teks
    let inside = &value.Anonymous.Anonymous;
    (inside.vt == VT_BSTR).then(|| String::from_utf16_lossy(&inside.Anonymous.bstrVal))
}

/// Kamera virtual yang terpasang: (alamat, nama, perangkat).
pub unsafe fn find() -> Vec<(String, String, IMoniker)> {
    let mut found = Vec::new();
    let Ok(devices) = CoCreateInstance::<_, ICreateDevEnum>(&CLSID_SystemDeviceEnum, None, CLSCTX_INPROC_SERVER) else { return found };
    let mut list = None;
    if devices.CreateClassEnumerator(&CLSID_VideoInputDeviceCategory, &mut list, 0).is_err() {
        return found;
    }
    let Some(list) = list else { return found }; // Tidak ada kamera sama sekali
    loop {
        let mut next = [None];
        let _ = list.Next(&mut next, None);
        let [Some(device)] = next else { break };
        let Ok(id) = device.GetDisplayName(None::<&IBindCtx>, None::<&IMoniker>) else { continue };
        let address = id.to_string().unwrap_or_default();
        CoTaskMemFree(Some(id.0 as _));
        // "sw" berarti dibuat oleh aplikasi. Webcam sungguhan sudah ditemukan Media Foundation.
        if !address.starts_with("@device:sw:") {
            continue;
        }
        let name = device.BindToStorage::<_, _, IPropertyBag>(None::<&IBindCtx>, None::<&IMoniker>).ok().and_then(|bag| text(&bag, windows::core::w!("FriendlyName")));
        if let Some(name) = name.filter(|name| cfg!(feature = "photo") || name != "Utakaze Camera") {
            found.push((address, name, device));
        }
    }
    found
}

/// Kamera virtual yang sedang terbuka.
pub struct Show {
    graph: IGraphBuilder,
    grabber: ISampleGrabber,
    inbox: Arc<Inbox>,
    raw: Raw,
    /// Baris terbawah lebih dulu.
    flipped: bool,
    pub size: (usize, usize),
}

impl Drop for Show {
    fn drop(&mut self) {
        unsafe {
            if let Ok(control) = self.graph.cast::<IMediaControl>() {
                let _ = control.Stop();
            }
            let _ = self.grabber.SetCallback(std::ptr::null_mut(), 1);
        }
    }
}

unsafe fn free(kind: &mut AM_MEDIA_TYPE) {
    CoTaskMemFree(Some(kind.pbFormat as _));
    kind.pbFormat = std::ptr::null_mut();
    std::mem::ManuallyDrop::drop(&mut kind.pUnk);
}

unsafe fn info(kind: &AM_MEDIA_TYPE) -> Option<VIDEOINFOHEADER> {
    let good = kind.formattype == FORMAT_VideoInfo && !kind.pbFormat.is_null() && kind.cbFormat as usize >= size_of::<VIDEOINFOHEADER>();
    good.then(|| std::ptr::read_unaligned(kind.pbFormat as *const VIDEOINFOHEADER))
}

unsafe fn pin(filter: &IBaseFilter, wanted: PIN_DIRECTION) -> Result<IPin> {
    let pins = filter.EnumPins()?;
    loop {
        let mut next = [None];
        let _ = pins.Next(&mut next, None);
        let [Some(pin)] = next else { return Err(VFW_E_NOT_FOUND.into()) };
        if pin.QueryDirection()? == wanted {
            return Ok(pin);
        }
    }
}

/// Memilih ukuran yang paling dekat dengan `tall`, di antara bentuk yang bisa kita baca.
unsafe fn choose(output: &IPin, tall: f32) -> Option<GUID> {
    let config: IAMStreamConfig = output.cast().ok()?;
    let (mut count, mut size) = (0, 0);
    config.GetNumberOfCapabilities(&mut count, &mut size).ok()?;
    let mut caps = vec![0u64; (size.max(0) as usize).div_ceil(8).max(32)];
    let mut best: Option<(f32, *mut AM_MEDIA_TYPE)> = None;
    let release = |kind: *mut AM_MEDIA_TYPE| {
        free(&mut *kind);
        CoTaskMemFree(Some(kind as _));
    };
    for i in 0..count {
        let mut kind = std::ptr::null_mut();
        if config.GetStreamCaps(i, &mut kind, caps.as_mut_ptr() as _).is_err() || kind.is_null() {
            continue;
        }
        let place = RAWS.iter().position(|(guid, _)| *guid == (*kind).subtype);
        let score = info(&*kind).zip(place).filter(|(info, _)| info.bmiHeader.biWidth > 15 && info.bmiHeader.biHeight.abs() > 15).map(|(info, place)| {
            let (w, h) = (info.bmiHeader.biWidth as f32, info.bmiHeader.biHeight.abs() as f32);
            let rate = 1e7 / info.AvgTimePerFrame.max(1) as f32;
            (h / tall).ln().abs() + (w / h - 16.0 / 9.0).abs() * 0.3 + (28.0 - rate).max(0.0) * 0.05 + place as f32 * 0.01
        });
        match score {
            Some(score) if best.is_none_or(|(old, _)| score < old) => {
                if let Some((_, old)) = best.replace((score, kind)) {
                    release(old);
                }
            }
            _ => release(kind),
        }
    }
    let (_, kind) = best?;
    let subtype = config.SetFormat(kind).is_ok().then_some((*kind).subtype);
    release(kind);
    subtype
}

impl Show {
    pub unsafe fn open(device: &IMoniker, tall: u32) -> Result<Show> {
        let graph: IGraphBuilder = CoCreateInstance(&CLSID_FilterGraph, None, CLSCTX_INPROC_SERVER)?;
        let source: IBaseFilter = device.BindToObject(None::<&IBindCtx>, None::<&IMoniker>)?;
        let middle: IBaseFilter = CoCreateInstance(&GRABBER, None, CLSCTX_INPROC_SERVER)?;
        let end: IBaseFilter = CoCreateInstance(&NOWHERE, None, CLSCTX_INPROC_SERVER)?;
        for filter in [&source, &middle, &end] {
            graph.AddFilter(filter, None)?;
        }
        let grabber: ISampleGrabber = middle.cast()?;
        let (output, input) = (pin(&source, PINDIR_OUTPUT)?, pin(&middle, PINDIR_INPUT)?);
        let chosen = choose(&output, tall.max(1) as f32);
        // Dicoba dari yang paling pas. Terakhir, biar Windows yang mengubah formatnya.
        let mut connected = Err(VFW_E_CANNOT_CONNECT.into());
        for subtype in chosen.into_iter().chain(RAWS.iter().map(|raw| raw.0)) {
            let kind = AM_MEDIA_TYPE { majortype: MEDIATYPE_Video, subtype, formattype: FORMAT_VideoInfo, ..Default::default() };
            grabber.SetMediaType(&kind).ok()?;
            connected = graph.ConnectDirect(&output, &input, None);
            if connected.is_ok() {
                break;
            }
        }
        if connected.is_err() {
            let kind = AM_MEDIA_TYPE { majortype: MEDIATYPE_Video, subtype: MEDIASUBTYPE_RGB32, formattype: FORMAT_VideoInfo, ..Default::default() };
            grabber.SetMediaType(&kind).ok()?;
            graph.Connect(&output, &input)?;
        }
        graph.ConnectDirect(&pin(&middle, PINDIR_OUTPUT)?, &pin(&end, PINDIR_INPUT)?, None)?;

        let mut kind = AM_MEDIA_TYPE::default();
        grabber.GetConnectedMediaType(&mut kind).ok()?;
        let (raw, info) = (RAWS.iter().find(|(guid, _)| *guid == kind.subtype).map(|raw| raw.1), info(&kind));
        free(&mut kind);
        let (Some(raw), Some(info)) = (raw, info) else { return Err(VFW_E_INVALIDMEDIATYPE.into()) };
        let (width, tall) = (info.bmiHeader.biWidth, info.bmiHeader.biHeight);
        if !(16..=8192).contains(&width) || !(16..=8192).contains(&tall.abs()) {
            return Err(VFW_E_INVALIDMEDIATYPE.into());
        }
        let inbox = Arc::new(Inbox::default());
        let listener: ISampleGrabberCB = Listener(inbox.clone()).into();
        grabber.SetBufferSamples(false.into()).ok()?;
        grabber.SetCallback(listener.as_raw(), 1).ok()?;
        // Tanpa jam: gambar dipakai begitu datang
        graph.cast::<IMediaFilter>()?.SetSyncSource(None)?;
        let flipped = matches!(raw, Raw::Rgb32 | Raw::Rgb24) && tall > 0;
        let show = Show { graph, grabber, inbox, raw, flipped, size: (width as usize, tall.unsigned_abs() as usize) };
        show.graph.cast::<IMediaControl>()?.Run()?;
        Ok(show)
    }

    /// Menunggu gambar berikutnya sebentar, lalu mengubahnya menjadi 0xAARRGGBB.
    pub fn next(&self, bytes: &mut Vec<u8>, out: &mut Vec<u32>) -> bool {
        {
            let mut picture = self.inbox.picture.lock().unwrap();
            if picture.is_empty() {
                picture = self.inbox.bell.wait_timeout(picture, Duration::from_millis(100)).unwrap().0;
            }
            if picture.is_empty() {
                return false;
            }
            std::mem::swap(&mut *picture, bytes);
            picture.clear();
        }
        decode(self.raw, self.flipped, bytes, self.size, out)
    }
}

fn decode(raw: Raw, flipped: bool, bytes: &[u8], (width, height): (usize, usize), out: &mut Vec<u32>) -> bool {
    let (half, rows) = (width / 2, height / 2);
    let need = match raw {
        Raw::Rgb32 => width * height * 4,
        Raw::Rgb24 => (width * 3).next_multiple_of(4) * height,
        Raw::Yuy2 => half * 4 * height,
        Raw::Nv12 | Raw::I420 => width * height + half * rows * 2,
    };
    if bytes.len() < need || half == 0 || rows == 0 {
        return false;
    }
    out.resize(width * height, 0);
    // Gambar HD memakai BT.709, yang lebih kecil BT.601
    let k = if height >= 720 { [541, 55, 136, 459] } else { [516, 100, 208, 409] };
    let color = |y: u8, u: u8, v: u8| {
        let (c, u, v) = (298 * (y as i32 - 16) + 128, u as i32 - 128, v as i32 - 128);
        let part = |v: i32| (v >> 8).clamp(0, 255) as u32;
        0xff000000 | part(c + k[3] * v) << 16 | part(c - k[1] * u - k[2] * v) << 8 | part(c + k[0] * u)
    };
    for (y, row) in out.chunks_exact_mut(width).enumerate() {
        let from = if flipped { height - 1 - y } else { y };
        match raw {
            Raw::Rgb32 => {
                for (out, p) in row.iter_mut().zip(bytes[from * width * 4..].chunks_exact(4)) {
                    *out = 0xff000000 | (p[2] as u32) << 16 | (p[1] as u32) << 8 | p[0] as u32;
                }
            }
            Raw::Rgb24 => {
                for (out, p) in row.iter_mut().zip(bytes[from * (width * 3).next_multiple_of(4)..].chunks_exact(3)) {
                    *out = 0xff000000 | (p[2] as u32) << 16 | (p[1] as u32) << 8 | p[0] as u32;
                }
            }
            Raw::Yuy2 => {
                for (out, p) in row.chunks_mut(2).zip(bytes[y * half * 4..].chunks_exact(4)) {
                    out[0] = color(p[0], p[1], p[3]);
                    if let Some(out) = out.get_mut(1) {
                        *out = color(p[2], p[1], p[3]);
                    }
                }
            }
            Raw::Nv12 | Raw::I420 => {
                let light = &bytes[y * width..][..width];
                let line = (y / 2).min(rows - 1);
                for (x, (out, light)) in row.iter_mut().zip(light).enumerate() {
                    let at = (x / 2).min(half - 1);
                    let (u, v) = if raw == Raw::Nv12 {
                        let at = width * height + line * half * 2 + at * 2;
                        (bytes[at], bytes[at + 1])
                    } else {
                        let at = width * height + line * half + at;
                        (bytes[at], bytes[at + half * rows])
                    };
                    *out = color(*light, u, v);
                }
            }
        }
    }
    true
}
