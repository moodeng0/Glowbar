//! How Windows starts the helper.

use crate::{listen, notes, windows::*};
use core::ffi::c_void;
use std::sync::Mutex;
use windows_core::*;

const CLASS_NOT_AVAILABLE: HRESULT = HRESULT(0x80040111_u32 as i32);
const NO_AGGREGATION: HRESULT = HRESULT(0x80040110_u32 as i32);
const FAIL: HRESULT = HRESULT(0x80004005_u32 as i32);
const OK: HRESULT = HRESULT(0);
const FALSE: HRESULT = HRESULT(1);

/// Windows' way in. It may be used from any thread.
#[derive(Clone)]
pub struct Site(pub IUnknown);
unsafe impl Send for Site {}

#[implement(IObjectWithSite, Agile = false)]
struct Entry(Mutex<Option<Site>>);

impl IObjectWithSite_Impl for Entry_Impl {
    fn SetSite(&self, site: Ref<IUnknown>) -> HRESULT {
        let site = site.cloned().map(Site);
        if let Ok(mut kept) = self.0.lock() {
            *kept = site.clone();
        }
        if let Some(site) = site {
            listen::start(site);
        }
        OK
    }

    fn GetSite(&self, id: *const GUID, result: *mut *mut c_void) -> Result<()> {
        match self.0.lock().ok().and_then(|site| site.clone()) {
            Some(site) => unsafe { site.0.query(id, result).ok() },
            None => Err(FAIL.into()),
        }
    }
}

#[implement(IClassFactory, Agile = false)]
struct Factory;

impl IClassFactory_Impl for Factory_Impl {
    fn CreateInstance(&self, outer: Ref<IUnknown>, id: *const GUID, result: *mut *mut c_void) -> Result<()> {
        if outer.is_some() {
            return Err(NO_AGGREGATION.into());
        }
        let entry: IUnknown = Entry(Mutex::new(None)).into();
        unsafe { entry.query(id, result).ok() }
    }

    fn LockServer(&self, _lock: BOOL) -> HRESULT {
        OK
    }
}

#[unsafe(no_mangle)]
extern "system" fn DllGetClassObject(wanted: *const GUID, id: *const GUID, result: *mut *mut c_void) -> HRESULT {
    unsafe {
        if *wanted != GUID::from_u128(notes::HELPER_ID) {
            return CLASS_NOT_AVAILABLE;
        }
        let factory: IUnknown = Factory.into();
        factory.query(id, result)
    }
}

/// Never unload: our thread is always listening.
#[unsafe(no_mangle)]
extern "system" fn DllCanUnloadNow() -> HRESULT {
    FALSE
}

/// Lets a test loader start one version after another without using up Explorer's connections.
#[cfg(feature = "dev")]
#[unsafe(no_mangle)]
extern "C" fn Run(site: *mut c_void) -> i32 {
    if let Some(site) = unsafe { IUnknown::from_raw_borrowed(&site) } {
        listen::start(Site(site.clone()));
    }
    0
}
