//! Kamera virtual "Utakaze Camera". DLL ini dimuat oleh aplikasi yang membuka kameranya
//! (Discord, Zoom, OBS, browser), lalu mengambil gambar dari Utakaze Camera lewat memori bersama.
//! Memakai DirectShow, cara yang sama dengan kamera virtual OBS dan VTube Studio.
#![allow(non_snake_case)]
#[path = "../../src/win/bridge.rs"]
mod bridge;
mod filter;
mod picture;

use std::ffi::c_void;
use windows::{
    core::{implement, w, Interface, Ref, Result, BOOL, GUID, HRESULT, HSTRING, PCWSTR},
    Win32::{
        Foundation::*,
        Media::{DirectShow::*, MediaFoundation::*},
        System::{Com::*, LibraryLoader::*, Registry::*},
    },
};

const NAME: PCWSTR = w!("Utakaze Camera");

#[implement(IClassFactory)]
struct Factory;

impl IClassFactory_Impl for Factory_Impl {
    fn CreateInstance(&self, outer: Ref<windows::core::IUnknown>, id: *const GUID, object: *mut *mut c_void) -> Result<()> {
        if object.is_null() || id.is_null() {
            return Err(E_POINTER.into());
        }
        unsafe { *object = std::ptr::null_mut() };
        if outer.is_some() {
            return Err(CLASS_E_NOAGGREGATION.into());
        }
        unsafe { filter::create().query(id, object).ok() }
    }

    fn LockServer(&self, _: BOOL) -> Result<()> {
        Ok(())
    }
}

#[no_mangle]
unsafe extern "system" fn DllGetClassObject(class: *const GUID, id: *const GUID, object: *mut *mut c_void) -> HRESULT {
    if class.is_null() || id.is_null() || object.is_null() {
        return E_POINTER;
    }
    *object = std::ptr::null_mut();
    if *class != bridge::CAMERA {
        return CLASS_E_CLASSNOTAVAILABLE;
    }
    // Tetap di memori sampai aplikasinya ditutup, jadi tidak pernah dilepas saat masih dipakai
    let mut module = HMODULE::default();
    let _ = GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_PIN | GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, PCWSTR(DllGetClassObject as *const () as *const u16), &mut module);
    IClassFactory::from(Factory).query(id, object)
}

#[no_mangle]
extern "system" fn DllCanUnloadNow() -> HRESULT {
    S_FALSE
}

fn key() -> HSTRING {
    HSTRING::from(format!("CLSID\\{{{:?}}}", bridge::CAMERA))
}

unsafe fn write_key(path: &HSTRING, name: PCWSTR, value: &[u16]) -> Result<()> {
    let bytes = std::slice::from_raw_parts(value.as_ptr() as *const u8, value.len() * 2);
    let mut key = HKEY::default();
    RegCreateKeyExW(HKEY_CLASSES_ROOT, path, None, None, REG_OPTION_NON_VOLATILE, KEY_WRITE, None, &mut key, None).ok()?;
    let done = RegSetValueExW(key, name, None, REG_SZ, Some(bytes));
    let _ = RegCloseKey(key);
    done.ok()
}

unsafe fn register() -> Result<()> {
    let mut module = HMODULE::default();
    GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT | GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, PCWSTR(register as *const () as *const u16), &mut module)?;
    let mut path = [0u16; 1024];
    let length = GetModuleFileNameW(Some(module), &mut path) as usize;
    if length == 0 || length >= path.len() - 1 {
        return Err(E_UNEXPECTED.into());
    }
    let server = HSTRING::from(format!("CLSID\\{{{:?}}}\\InprocServer32", bridge::CAMERA));
    write_key(&key(), PCWSTR::null(), std::slice::from_raw_parts(NAME.0, NAME.len() + 1))?;
    write_key(&server, PCWSTR::null(), &path[..length + 1])?;
    write_key(&server, w!("ThreadingModel"), &HSTRING::from("Both\0"))?;

    let kinds = [MEDIASUBTYPE_NV12, MEDIASUBTYPE_YUY2, MEDIASUBTYPE_RGB24];
    let types = kinds.each_ref().map(|kind| REGPINTYPES { clsMajorType: &MEDIATYPE_Video, clsMinorType: kind });
    let pin = REGFILTERPINS2 { dwFlags: REG_PINFLAG_B_OUTPUT.0 as u32, cInstances: 1, nMediaTypes: types.len() as u32, lpMediaType: types.as_ptr(), nMediums: 0, lpMedium: std::ptr::null(), clsPinCategory: &filter::CAPTURE };
    let filter = REGFILTER2 { dwVersion: 2, dwMerit: MERIT_DO_NOT_USE.0 as u32, Anonymous: REGFILTER2_0 { Anonymous2: REGFILTER2_0_1 { cPins2: 1, rgPins2: &pin } } };
    let mapper: IFilterMapper2 = CoCreateInstance(&CLSID_FilterMapper2, None, CLSCTX_INPROC_SERVER)?;
    mapper.RegisterFilter(&bridge::CAMERA, NAME, None, &CLSID_VideoInputDeviceCategory, NAME, &filter)
}

fn code(done: Result<()>) -> HRESULT {
    done.map_or_else(|error| error.code(), |_| S_OK)
}

#[no_mangle]
unsafe extern "system" fn DllRegisterServer() -> HRESULT {
    let ready = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    let done = code(register());
    if ready.is_ok() {
        CoUninitialize();
    }
    done
}

#[no_mangle]
unsafe extern "system" fn DllUnregisterServer() -> HRESULT {
    let ready = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    if let Ok(mapper) = CoCreateInstance::<_, IFilterMapper2>(&CLSID_FilterMapper2, None, CLSCTX_INPROC_SERVER) {
        let _ = mapper.UnregisterFilter(&CLSID_VideoInputDeviceCategory, NAME, &bridge::CAMERA);
    }
    let done = RegDeleteTreeW(HKEY_CLASSES_ROOT, &key());
    if ready.is_ok() {
        CoUninitialize();
    }
    if done == ERROR_FILE_NOT_FOUND { S_OK } else { done.to_hresult() }
}
