//! Filter DirectShow dengan satu keluaran video.
use crate::{bridge::Bridge, picture::*};
use std::{
    ffi::c_void,
    sync::{atomic::{AtomicBool, AtomicPtr, AtomicU32, Ordering::*}, Arc, Mutex},
    thread::JoinHandle,
    time::{Duration, Instant},
};
use windows_core::IUnknownImpl;
use windows::{
    core::{implement, ComObject, Interface, OutRef, Ref, Result, GUID, HRESULT, PCWSTR, PWSTR},
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        Media::{DirectShow::*, IReferenceClock, KernelStreaming::{IKsPropertySet, IKsPropertySet_Impl}, MediaFoundation::*},
        System::Com::*,
    },
};

/// PIN_CATEGORY_CAPTURE: menandai keluaran ini sebagai gambar kamera.
pub const CAPTURE: GUID = GUID::from_u128(0xfb6c4281_0353_11d1_905f_0000c0cc16ba);
/// Lama satu gambar dalam satuan 100 nanodetik (30 gambar per detik).
const FRAME: i64 = 333_333;
/// Aplikasi memilih urutan pertama kalau tidak meminta apa pun.
const FIRST: Format = Format { shape: Shape::Nv12, width: 1280, height: 720 };

fn copy_text(text: &str, out: &mut [u16]) {
    let last = out.len() - 1;
    for (out, unit) in out[..last].iter_mut().zip(text.encode_utf16().chain([0])) {
        *out = unit;
    }
}

/// Teks yang nantinya dilepas oleh pemintanya.
unsafe fn give_text(text: &str) -> Result<PWSTR> {
    let units: Vec<u16> = text.encode_utf16().chain([0]).collect();
    let memory = CoTaskMemAlloc(units.len() * 2) as *mut u16;
    if memory.is_null() {
        return Err(E_OUTOFMEMORY.into());
    }
    std::ptr::copy_nonoverlapping(units.as_ptr(), memory, units.len());
    Ok(PWSTR(memory))
}

/// Mengisi keterangan format DirectShow. Bagian dalamnya dilepas oleh pemintanya.
unsafe fn describe(format: Format, out: *mut AM_MEDIA_TYPE) -> Result<()> {
    if out.is_null() {
        return Err(E_POINTER.into());
    }
    let block = CoTaskMemAlloc(size_of::<VIDEOINFOHEADER>()) as *mut VIDEOINFOHEADER;
    if block.is_null() {
        return Err(E_OUTOFMEMORY.into());
    }
    let four = |text: &[u8; 4]| u32::from_le_bytes(*text);
    let (kind, code) = match format.shape {
        Shape::Nv12 => (MEDIASUBTYPE_NV12, four(b"NV12")),
        Shape::Yuy2 => (MEDIASUBTYPE_YUY2, four(b"YUY2")),
        Shape::Rgb24 => (MEDIASUBTYPE_RGB24, BI_RGB.0),
    };
    let whole = RECT { left: 0, top: 0, right: format.width as i32, bottom: format.height as i32 };
    block.write(VIDEOINFOHEADER {
        rcSource: whole,
        rcTarget: whole,
        dwBitRate: (format.bytes() * 8 * 30) as u32,
        dwBitErrorRate: 0,
        AvgTimePerFrame: FRAME,
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: format.width as i32,
            biHeight: format.height as i32,
            biPlanes: 1,
            biBitCount: format.bits() as u16,
            biCompression: code,
            biSizeImage: format.bytes() as u32,
            ..Default::default()
        },
    });
    out.write(AM_MEDIA_TYPE {
        majortype: MEDIATYPE_Video,
        subtype: kind,
        bFixedSizeSamples: true.into(),
        bTemporalCompression: false.into(),
        lSampleSize: format.bytes() as u32,
        formattype: FORMAT_VideoInfo,
        pUnk: Default::default(),
        cbFormat: size_of::<VIDEOINFOHEADER>() as u32,
        pbFormat: block as *mut u8,
    });
    Ok(())
}

unsafe fn give(format: Format) -> Result<*mut AM_MEDIA_TYPE> {
    let memory = CoTaskMemAlloc(size_of::<AM_MEDIA_TYPE>()) as *mut AM_MEDIA_TYPE;
    if memory.is_null() {
        return Err(E_OUTOFMEMORY.into());
    }
    if let Err(error) = describe(format, memory) {
        CoTaskMemFree(Some(memory as _));
        return Err(error);
    }
    Ok(memory)
}

/// Format yang diminta aplikasi, kalau memang salah satu yang ditawarkan.
unsafe fn understand(kind: *const AM_MEDIA_TYPE) -> Option<Format> {
    let kind = kind.as_ref()?;
    if kind.majortype != MEDIATYPE_Video || kind.formattype != FORMAT_VideoInfo || kind.pbFormat.is_null() || (kind.cbFormat as usize) < size_of::<VIDEOINFOHEADER>() {
        return None;
    }
    let info = std::ptr::read_unaligned(kind.pbFormat as *const VIDEOINFOHEADER);
    let shape = match kind.subtype {
        MEDIASUBTYPE_NV12 => Shape::Nv12,
        MEDIASUBTYPE_YUY2 => Shape::Yuy2,
        // Tinggi minus berarti baris teratas lebih dulu, dan itu tidak ditawarkan
        MEDIASUBTYPE_RGB24 if info.bmiHeader.biHeight > 0 => Shape::Rgb24,
        _ => return None,
    };
    let wanted = Format { shape, width: info.bmiHeader.biWidth as usize, height: info.bmiHeader.biHeight.unsigned_abs() as usize };
    (0..COUNT).filter_map(Format::get).find(|format| *format == wanted)
}

/// Bagian yang dipakai bersama oleh filter dan keluarannya.
struct Inner {
    /// Pemilik keluaran ini. Tidak dihitung sebagai pemakai, supaya tidak saling menahan.
    owner: AtomicPtr<c_void>,
    state: AtomicU32,
    format: Mutex<Format>,
    link: Mutex<Option<Link>>,
    clock: Mutex<Option<IReferenceClock>>,
    start: Mutex<i64>,
    stream: Mutex<Option<Stream>>,
}

#[derive(Clone)]
struct Link {
    pin: IPin,
    input: IMemInputPin,
    allocator: IMemAllocator,
}

struct Stream {
    stop: Arc<AtomicBool>,
    allocator: IMemAllocator,
    thread: JoinHandle<()>,
}

/// Objek DirectShow boleh dipakai dari thread mana pun.
struct Carry<T>(T);
unsafe impl<T> Send for Carry<T> {}
unsafe impl Send for Inner {}
unsafe impl Sync for Inner {}

impl Inner {
    fn state(&self) -> FILTER_STATE {
        FILTER_STATE(self.state.load(Acquire) as i32)
    }

    fn halt(&self) {
        let stream = self.stream.lock().unwrap().take();
        if let Some(stream) = stream {
            stream.stop.store(true, Release);
            // Membangunkan thread yang sedang menunggu tempat kosong
            unsafe { let _ = stream.allocator.Decommit(); }
            let _ = stream.thread.join();
        }
    }

    fn flow(self: &Arc<Self>) -> Result<()> {
        let Some(link) = self.link.lock().unwrap().clone() else { return Ok(()) };
        let mut stream = self.stream.lock().unwrap();
        if stream.is_some() {
            return Ok(());
        }
        unsafe { link.allocator.Commit()? };
        let stop = Arc::new(AtomicBool::new(false));
        let (inner, flag, allocator, carried) = (self.clone(), stop.clone(), link.allocator.clone(), Carry(link));
        let thread = std::thread::Builder::new().spawn(move || {
            let carried = carried;
            unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                deliver(&inner, &carried.0, &flag);
                drop(carried);
                CoUninitialize();
            }
        }).map_err(|_| E_OUTOFMEMORY)?;
        *stream = Some(Stream { stop, allocator, thread });
        Ok(())
    }

    /// Jam grafik sejak mulai berjalan.
    fn time(&self, begun: Instant) -> i64 {
        let clock = self.clock.lock().unwrap().clone();
        let start = *self.start.lock().unwrap();
        match clock.and_then(|clock| unsafe { clock.GetTime().ok() }) {
            Some(now) if self.state() == State_Running => (now - start).max(0),
            _ => begun.elapsed().as_nanos() as i64 / 100,
        }
    }
}

/// Mengirim 30 gambar per detik sampai diminta berhenti.
unsafe fn deliver(inner: &Inner, link: &Link, stop: &AtomicBool) {
    let (mut painter, mut picture) = (Painter::default(), Vec::new());
    let (mut bridge, mut tried) = (None, None::<Instant>);
    let begun = Instant::now();
    let mut next = begun;
    let mut last = -1i64;
    while !stop.load(Acquire) {
        let mut sample = None;
        if link.allocator.GetBuffer(&mut sample, None, None, 0).is_err() {
            break;
        }
        let Some(sample) = sample else { break };
        // Aplikasi boleh mengganti formatnya di tengah jalan
        if let Ok(kind) = sample.GetMediaType() {
            if !kind.is_null() {
                if let Some(format) = understand(kind) {
                    *inner.format.lock().unwrap() = format;
                }
                CoTaskMemFree(Some((*kind).pbFormat as _));
                CoTaskMemFree(Some(kind as _));
            }
        }
        let format = *inner.format.lock().unwrap();
        if bridge.is_none() && tried.is_none_or(|time| time.elapsed() > Duration::from_millis(500)) {
            (bridge, tried) = (Bridge::open(), Some(Instant::now()));
        }
        let size = bridge.as_ref().and_then(|bridge| bridge.read(&mut picture));
        let Ok(memory) = sample.GetPointer() else { break };
        if memory.is_null() || (sample.GetSize() as usize) < format.bytes() {
            break;
        }
        // Aman: ukurannya baru saja diperiksa
        painter.paint(size.map(|size| (&picture[..], size)), format, std::slice::from_raw_parts_mut(memory, format.bytes()));
        let _ = sample.SetActualDataLength(format.bytes() as i32);
        let time = inner.time(begun).max(last + 1);
        last = time;
        let _ = sample.SetTime(Some(&time), Some(&(time + FRAME)));
        let _ = sample.SetSyncPoint(true);
        let _ = sample.SetDiscontinuity(false);
        // S_FALSE berarti penerimanya tidak mau lagi
        let sent = (Interface::vtable(&link.input).Receive)(link.input.as_raw(), sample.as_raw());
        drop(sample);
        if sent != S_OK {
            break;
        }
        next += Duration::from_nanos(FRAME as u64 * 100);
        let now = Instant::now();
        if next > now { std::thread::sleep(next - now) } else { next = now }
    }
}

#[implement(IBaseFilter, IAMFilterMiscFlags)]
struct Filter {
    inner: Arc<Inner>,
    pin: ComObject<Pin>,
    name: Mutex<[u16; 128]>,
    /// Grafik pemiliknya. DirectShow melarang menahannya.
    graph: AtomicPtr<c_void>,
}

pub fn create() -> IBaseFilter {
    let inner = Arc::new(Inner {
        owner: Default::default(),
        state: AtomicU32::new(State_Stopped.0 as u32),
        format: Mutex::new(FIRST),
        link: Mutex::new(None),
        clock: Mutex::new(None),
        start: Mutex::new(0),
        stream: Mutex::new(None),
    });
    let pin = ComObject::new(Pin { inner: inner.clone() });
    let mut name = [0; 128];
    copy_text("Utakaze Camera", &mut name);
    let filter: IBaseFilter = Filter { inner: inner.clone(), pin, name: Mutex::new(name), graph: Default::default() }.into();
    inner.owner.store(filter.as_raw(), Release);
    filter
}

impl Drop for Filter {
    fn drop(&mut self) {
        self.inner.owner.store(std::ptr::null_mut(), Release);
        self.inner.halt();
    }
}

impl IPersist_Impl for Filter_Impl {
    fn GetClassID(&self) -> Result<GUID> {
        Ok(crate::bridge::CAMERA)
    }
}

impl IMediaFilter_Impl for Filter_Impl {
    fn Stop(&self) -> Result<()> {
        self.inner.state.store(State_Stopped.0 as u32, Release);
        self.inner.halt();
        Ok(())
    }

    fn Pause(&self) -> Result<()> {
        self.inner.state.store(State_Paused.0 as u32, Release);
        self.inner.flow()
    }

    fn Run(&self, start: i64) -> Result<()> {
        *self.inner.start.lock().unwrap() = start;
        self.inner.state.store(State_Running.0 as u32, Release);
        self.inner.flow()
    }

    fn GetState(&self, _: u32) -> Result<FILTER_STATE> {
        Ok(self.inner.state())
    }

    fn SetSyncSource(&self, clock: Ref<IReferenceClock>) -> Result<()> {
        let old = std::mem::replace(&mut *self.inner.clock.lock().unwrap(), clock.cloned());
        drop(old);
        Ok(())
    }

    fn GetSyncSource(&self) -> Result<IReferenceClock> {
        // Tanpa jam: sukses dengan jawaban kosong
        self.inner.clock.lock().unwrap().clone().ok_or_else(|| windows::core::Error::from_hresult(S_OK))
    }
}

impl IBaseFilter_Impl for Filter_Impl {
    fn EnumPins(&self) -> Result<IEnumPins> {
        Ok(Pins { pin: self.pin.clone(), next: AtomicU32::new(0) }.into())
    }

    fn FindPin(&self, id: &PCWSTR) -> Result<IPin> {
        let same = !id.is_null() && unsafe { id.to_string() }.is_ok_and(|id| id == PIN_NAME);
        if same { Ok(self.pin.to_interface()) } else { Err(VFW_E_NOT_FOUND.into()) }
    }

    fn QueryFilterInfo(&self, out: *mut FILTER_INFO) -> Result<()> {
        if out.is_null() {
            return Err(E_POINTER.into());
        }
        let graph = self.graph.load(Acquire);
        // Aman: grafiknya selalu berpamitan lewat JoinFilterGraph sebelum pergi
        let graph = unsafe { IFilterGraph::from_raw_borrowed(&graph) }.cloned();
        unsafe { out.write(FILTER_INFO { achName: *self.name.lock().unwrap(), pGraph: std::mem::ManuallyDrop::new(graph) }) };
        Ok(())
    }

    fn JoinFilterGraph(&self, graph: Ref<IFilterGraph>, name: &PCWSTR) -> Result<()> {
        self.graph.store(graph.as_ref().map_or(std::ptr::null_mut(), |graph| graph.as_raw()), Release);
        if !name.is_null() {
            if let Ok(text) = unsafe { name.to_string() } {
                let mut new = [0; 128];
                copy_text(&text, &mut new);
                *self.name.lock().unwrap() = new;
            }
        }
        Ok(())
    }

    fn QueryVendorInfo(&self) -> Result<PWSTR> {
        Err(E_NOTIMPL.into())
    }
}

impl IAMFilterMiscFlags_Impl for Filter_Impl {
    fn GetMiscFlags(&self) -> u32 {
        AM_FILTER_MISC_FLAGS_IS_SOURCE.0 as u32
    }
}

const PIN_NAME: &str = "Capture";

#[implement(IPin, IAMStreamConfig, IKsPropertySet)]
struct Pin {
    inner: Arc<Inner>,
}

impl Pin_Impl {
    fn stopped(&self) -> Result<()> {
        if self.inner.state() == State_Stopped { Ok(()) } else { Err(VFW_E_NOT_STOPPED.into()) }
    }

    /// Mencoba satu format dengan penerimanya, lalu menyepakati memorinya.
    unsafe fn try_with(&self, other: &IPin, format: Format) -> Result<Link> {
        let mut kind = AM_MEDIA_TYPE::default();
        describe(format, &mut kind)?;
        let me: IPin = self.to_interface();
        let done = other.ReceiveConnection(&me, &kind);
        CoTaskMemFree(Some(kind.pbFormat as _));
        done?;
        let agree = || -> Result<Link> {
            let input: IMemInputPin = other.cast()?;
            let allocator = match input.GetAllocator() {
                Ok(allocator) => allocator,
                Err(_) => CoCreateInstance(&CLSID_MemoryAllocator, None, CLSCTX_INPROC_SERVER)?,
            };
            let wish = input.GetAllocatorRequirements().unwrap_or_default();
            // Cukup untuk format terbesar, karena formatnya bisa diganti di tengah jalan
            let bytes = (0..COUNT).filter_map(Format::get).filter(|f| f.width * f.height <= format.width * format.height).map(Format::bytes).max().unwrap_or(0);
            let got = allocator.SetProperties(&ALLOCATOR_PROPERTIES { cBuffers: wish.cBuffers.max(3), cbBuffer: wish.cbBuffer.max(bytes as i32), cbAlign: wish.cbAlign.max(1), cbPrefix: wish.cbPrefix.max(0) })?;
            if (got.cbBuffer as usize) < format.bytes() {
                return Err(E_FAIL.into());
            }
            input.NotifyAllocator(&allocator, false)?;
            Ok(Link { pin: other.clone(), input, allocator })
        };
        agree().inspect_err(|_| { let _ = other.Disconnect(); })
    }
}

impl IPin_Impl for Pin_Impl {
    fn Connect(&self, other: Ref<IPin>, kind: *const AM_MEDIA_TYPE) -> Result<()> {
        let other = other.ok()?;
        self.stopped()?;
        if self.inner.link.lock().unwrap().is_some() {
            return Err(VFW_E_ALREADY_CONNECTED.into());
        }
        let chosen = *self.inner.format.lock().unwrap();
        // Permintaan yang tidak lengkap (misalnya hanya "video") tetap dicarikan yang cocok
        let (major, minor) = unsafe { kind.as_ref() }.map_or((GUID::zeroed(), GUID::zeroed()), |kind| (kind.majortype, kind.subtype));
        if major != GUID::zeroed() && major != MEDIATYPE_Video {
            return Err(VFW_E_TYPE_NOT_ACCEPTED.into());
        }
        let exact = unsafe { understand(kind) };
        let fits = |format: &Format| minor == GUID::zeroed() || minor == match format.shape { Shape::Nv12 => MEDIASUBTYPE_NV12, Shape::Yuy2 => MEDIASUBTYPE_YUY2, Shape::Rgb24 => MEDIASUBTYPE_RGB24 };
        let list: Vec<Format> = match exact {
            Some(format) => vec![format],
            None => std::iter::once(chosen).chain((0..COUNT).filter_map(Format::get)).filter(fits).collect(),
        };
        for format in list {
            if let Ok(link) = unsafe { self.try_with(other, format) } {
                *self.inner.format.lock().unwrap() = format;
                *self.inner.link.lock().unwrap() = Some(link);
                return Ok(());
            }
        }
        Err(VFW_E_NO_ACCEPTABLE_TYPES.into())
    }

    fn ReceiveConnection(&self, _: Ref<IPin>, _: *const AM_MEDIA_TYPE) -> Result<()> {
        Err(E_UNEXPECTED.into())
    }

    fn Disconnect(&self) -> Result<()> {
        self.stopped()?;
        let link = self.inner.link.lock().unwrap().take();
        match link {
            Some(link) => {
                unsafe { let _ = link.allocator.Decommit(); }
                Ok(())
            }
            None => Err(windows::core::Error::from_hresult(S_FALSE)),
        }
    }

    fn ConnectedTo(&self) -> Result<IPin> {
        self.inner.link.lock().unwrap().as_ref().map(|link| link.pin.clone()).ok_or_else(|| VFW_E_NOT_CONNECTED.into())
    }

    fn ConnectionMediaType(&self, out: *mut AM_MEDIA_TYPE) -> Result<()> {
        if out.is_null() {
            return Err(E_POINTER.into());
        }
        if self.inner.link.lock().unwrap().is_none() {
            unsafe { out.write(Default::default()) };
            return Err(VFW_E_NOT_CONNECTED.into());
        }
        let format = *self.inner.format.lock().unwrap();
        unsafe { describe(format, out) }
    }

    fn QueryPinInfo(&self, out: *mut PIN_INFO) -> Result<()> {
        if out.is_null() {
            return Err(E_POINTER.into());
        }
        let owner = self.inner.owner.load(Acquire);
        // Aman: dikosongkan saat filternya dilepas
        let owner = unsafe { IBaseFilter::from_raw_borrowed(&owner) }.cloned();
        let mut name = [0; 128];
        copy_text(PIN_NAME, &mut name);
        unsafe { out.write(PIN_INFO { pFilter: std::mem::ManuallyDrop::new(owner), dir: PINDIR_OUTPUT, achName: name }) };
        Ok(())
    }

    fn QueryDirection(&self) -> Result<PIN_DIRECTION> {
        Ok(PINDIR_OUTPUT)
    }

    fn QueryId(&self) -> Result<PWSTR> {
        unsafe { give_text(PIN_NAME) }
    }

    fn QueryAccept(&self, kind: *const AM_MEDIA_TYPE) -> HRESULT {
        if unsafe { understand(kind) }.is_some() { S_OK } else { S_FALSE }
    }

    fn EnumMediaTypes(&self) -> Result<IEnumMediaTypes> {
        // Yang sedang dipilih disebut pertama
        let chosen = *self.inner.format.lock().unwrap();
        let formats = std::iter::once(chosen).chain((0..COUNT).filter_map(Format::get).filter(|format| *format != chosen)).collect();
        Ok(Kinds { formats: Arc::new(formats), next: AtomicU32::new(0) }.into())
    }

    fn QueryInternalConnections(&self, _: OutRef<IPin>, _: *mut u32) -> Result<()> {
        Err(E_NOTIMPL.into())
    }

    fn EndOfStream(&self) -> Result<()> {
        Err(E_UNEXPECTED.into())
    }

    fn BeginFlush(&self) -> Result<()> {
        Err(E_UNEXPECTED.into())
    }

    fn EndFlush(&self) -> Result<()> {
        Err(E_UNEXPECTED.into())
    }

    fn NewSegment(&self, _: i64, _: i64, _: f64) -> Result<()> {
        Ok(())
    }
}

impl IAMStreamConfig_Impl for Pin_Impl {
    fn SetFormat(&self, kind: *const AM_MEDIA_TYPE) -> Result<()> {
        self.stopped()?;
        let format = if kind.is_null() { FIRST } else { unsafe { understand(kind) }.ok_or(VFW_E_INVALIDMEDIATYPE)? };
        let link = self.inner.link.lock().unwrap().clone();
        let old = std::mem::replace(&mut *self.inner.format.lock().unwrap(), format);
        // Sudah tersambung: sambungkan ulang dengan format baru
        if let Some(link) = link.filter(|_| old != format) {
            let _ = unsafe { link.pin.Disconnect() };
            *self.inner.link.lock().unwrap() = None;
            match unsafe { self.try_with(&link.pin, format) } {
                Ok(link) => *self.inner.link.lock().unwrap() = Some(link),
                Err(error) => {
                    *self.inner.format.lock().unwrap() = old;
                    *self.inner.link.lock().unwrap() = unsafe { self.try_with(&link.pin, old) }.ok();
                    return Err(error);
                }
            }
        }
        Ok(())
    }

    fn GetFormat(&self) -> Result<*mut AM_MEDIA_TYPE> {
        let format = *self.inner.format.lock().unwrap();
        unsafe { give(format) }
    }

    fn GetNumberOfCapabilities(&self, count: *mut i32, size: *mut i32) -> Result<()> {
        if count.is_null() || size.is_null() {
            return Err(E_POINTER.into());
        }
        unsafe { (*count, *size) = (COUNT as i32, size_of::<VIDEO_STREAM_CONFIG_CAPS>() as i32) };
        Ok(())
    }

    fn GetStreamCaps(&self, index: i32, kind: *mut *mut AM_MEDIA_TYPE, caps: *mut u8) -> Result<()> {
        if kind.is_null() || caps.is_null() {
            return Err(E_POINTER.into());
        }
        let Some(format) = usize::try_from(index).ok().and_then(Format::get) else {
            return Err(windows::core::Error::from_hresult(if index < 0 { E_INVALIDARG } else { S_FALSE }));
        };
        let size = SIZE { cx: format.width as i32, cy: format.height as i32 };
        let rate = (format.bytes() * 8 * 30) as i32;
        unsafe {
            *kind = give(format)?;
            std::ptr::write_unaligned(caps as *mut VIDEO_STREAM_CONFIG_CAPS, VIDEO_STREAM_CONFIG_CAPS {
                guid: FORMAT_VideoInfo,
                InputSize: size,
                MinCroppingSize: size,
                MaxCroppingSize: size,
                MinOutputSize: size,
                MaxOutputSize: size,
                MinFrameInterval: FRAME,
                MaxFrameInterval: FRAME,
                MinBitsPerSecond: rate,
                MaxBitsPerSecond: rate,
                ..Default::default()
            });
        }
        Ok(())
    }
}

/// E_PROP_ID_UNSUPPORTED.
const UNKNOWN: HRESULT = HRESULT(0x8007_0492_u32 as i32);

impl IKsPropertySet_Impl for Pin_Impl {
    fn Set(&self, _: *const GUID, _: u32, _: *const c_void, _: u32, _: *const c_void, _: u32) -> Result<()> {
        Err(E_NOTIMPL.into())
    }

    /// Aplikasi menanyakan jenis keluaran ini: gambar dari kamera.
    fn Get(&self, set: *const GUID, id: u32, _: *const c_void, _: u32, data: *mut c_void, length: u32, returned: *mut u32) -> Result<()> {
        if unsafe { set.as_ref() } != Some(&AMPROPSETID_Pin) || id != 0 {
            return Err(UNKNOWN.into());
        }
        unsafe {
            if let Some(returned) = returned.as_mut() {
                *returned = size_of::<GUID>() as u32;
            }
            if !data.is_null() {
                if (length as usize) < size_of::<GUID>() {
                    return Err(E_UNEXPECTED.into());
                }
                std::ptr::write_unaligned(data as *mut GUID, CAPTURE);
            }
        }
        Ok(())
    }

    fn QuerySupported(&self, set: *const GUID, id: u32) -> Result<u32> {
        // 1 = bisa dibaca
        if unsafe { set.as_ref() } == Some(&AMPROPSETID_Pin) && id == 0 { Ok(1) } else { Err(UNKNOWN.into()) }
    }
}

#[implement(IEnumPins)]
struct Pins {
    pin: ComObject<Pin>,
    next: AtomicU32,
}

impl IEnumPins_Impl for Pins_Impl {
    fn Next(&self, count: u32, out: *mut Option<IPin>, fetched: *mut u32) -> HRESULT {
        if out.is_null() || (fetched.is_null() && count != 1) {
            return E_POINTER;
        }
        let gives = count > 0 && self.next.swap(1, AcqRel) == 0;
        unsafe {
            if gives {
                out.write(Some(self.pin.to_interface()));
            }
            if let Some(fetched) = fetched.as_mut() {
                *fetched = gives as u32;
            }
        }
        if gives && count == 1 { S_OK } else { S_FALSE }
    }

    fn Skip(&self, count: u32) -> Result<()> {
        let left = 1 - self.next.fetch_max((count > 0) as u32, AcqRel).min(1);
        if count <= left { Ok(()) } else { Err(windows::core::Error::from_hresult(S_FALSE)) }
    }

    fn Reset(&self) -> Result<()> {
        self.next.store(0, Release);
        Ok(())
    }

    fn Clone(&self) -> Result<IEnumPins> {
        Ok(Pins { pin: self.pin.clone(), next: AtomicU32::new(self.next.load(Acquire)) }.into())
    }
}

#[implement(IEnumMediaTypes)]
struct Kinds {
    formats: Arc<Vec<Format>>,
    next: AtomicU32,
}

impl IEnumMediaTypes_Impl for Kinds_Impl {
    fn Next(&self, count: u32, out: *mut *mut AM_MEDIA_TYPE, fetched: *mut u32) -> HRESULT {
        if out.is_null() || (fetched.is_null() && count != 1) {
            return E_POINTER;
        }
        let mut given = 0;
        while given < count {
            let Some(format) = self.formats.get(self.next.load(Acquire) as usize) else { break };
            let Ok(kind) = (unsafe { give(*format) }) else { break };
            unsafe { out.add(given as usize).write(kind) };
            self.next.fetch_add(1, AcqRel);
            given += 1;
        }
        if let Some(fetched) = unsafe { fetched.as_mut() } {
            *fetched = given;
        }
        if given == count { S_OK } else { S_FALSE }
    }

    fn Skip(&self, count: u32) -> Result<()> {
        let next = self.next.load(Acquire).saturating_add(count).min(self.formats.len() as u32);
        let good = next - self.next.swap(next, AcqRel) == count;
        if good { Ok(()) } else { Err(windows::core::Error::from_hresult(S_FALSE)) }
    }

    fn Reset(&self) -> Result<()> {
        self.next.store(0, Release);
        Ok(())
    }

    fn Clone(&self) -> Result<IEnumMediaTypes> {
        Ok(Kinds { formats: self.formats.clone(), next: AtomicU32::new(self.next.load(Acquire)) }.into())
    }
}
