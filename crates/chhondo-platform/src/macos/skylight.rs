//! Runtime-loaded private SkyLight functions. Loaded with `dlopen` so a missing symbol on some macOS
//! version degrades to "unsupported" instead of failing to launch.
//! UNVERIFIED: written from public research, never run on a Mac by the author.
use core_foundation::{
    array::{CFArray, CFArrayRef},
    base::{CFType, TCFType},
    dictionary::CFDictionary,
    number::CFNumber,
    string::CFString,
};
use std::ffi::{c_void, CString};

type MainConnection = unsafe extern "C" fn() -> i32;
type CopyManagedDisplaySpaces = unsafe extern "C" fn(i32) -> CFArrayRef;
type CopySpacesForWindows = unsafe extern "C" fn(i32, i32, CFArrayRef) -> CFArrayRef;

pub struct SkyLight {
    cid: i32,
    copy_display_spaces: CopyManagedDisplaySpaces,
    copy_spaces_for_windows: Option<CopySpacesForWindows>,
}

#[derive(Debug, Clone)]
pub struct Space {
    pub id: u64,
    pub uuid: String,
}

pub struct Layout {
    pub spaces: Vec<Space>,
    pub current: u64,
}

fn sym<T: Copy>(handle: *mut c_void, name: &str) -> Option<T> {
    let c = CString::new(name).ok()?;
    let p = unsafe { libc::dlsym(handle, c.as_ptr()) };
    if p.is_null() {
        None
    } else {
        // SAFETY: the symbol has the signature declared by the caller's type alias.
        Some(unsafe { std::mem::transmute_copy::<*mut c_void, T>(&p) })
    }
}

impl SkyLight {
    pub fn load() -> Option<Self> {
        let path = CString::new("/System/Library/PrivateFrameworks/SkyLight.framework/SkyLight").ok()?;
        let handle = unsafe { libc::dlopen(path.as_ptr(), libc::RTLD_LAZY) };
        if handle.is_null() {
            return None;
        }
        let main: MainConnection = sym(handle, "CGSMainConnectionID")?;
        Some(Self {
            cid: unsafe { main() },
            copy_display_spaces: sym(handle, "CGSCopyManagedDisplaySpaces")?,
            copy_spaces_for_windows: sym(handle, "CGSCopySpacesForWindows"),
        })
    }

    /// User desktops of the first display (full-screen app spaces are skipped), plus the current one.
    pub fn layout(&self) -> Option<Layout> {
        let raw = unsafe { (self.copy_display_spaces)(self.cid) };
        if raw.is_null() {
            return None;
        }
        let displays: CFArray<CFType> = unsafe { CFArray::wrap_under_create_rule(raw) };
        let display = displays.iter().next()?.downcast::<CFDictionary>()?;
        let spaces_val = dict_get(&display, "Spaces")?;
        let spaces_arr = spaces_val.downcast::<CFArray>()?;
        let mut spaces = vec![];
        for s in spaces_arr.iter() {
            let s = unsafe { CFType::wrap_under_get_rule(*s as _) };
            let Some(d) = s.downcast::<CFDictionary>() else { continue };
            // type 0 = user desktop; others are full-screen apps / system spaces.
            if dict_i64(&d, "type").unwrap_or(0) != 0 {
                continue;
            }
            let (Some(id), Some(uuid)) = (dict_i64(&d, "id64"), dict_str(&d, "uuid")) else { continue };
            spaces.push(Space { id: id as u64, uuid });
        }
        let current = dict_get(&display, "Current Space")
            .and_then(|v| v.downcast::<CFDictionary>())
            .and_then(|d| dict_i64(&d, "id64"))? as u64;
        Some(Layout { spaces, current })
    }

    /// Space id of each window, in the order given. `None` where the system had no answer.
    pub fn spaces_for_windows(&self, ids: &[u32]) -> Vec<Option<u64>> {
        let Some(f) = self.copy_spaces_for_windows else { return vec![None; ids.len()] };
        ids.iter()
            .map(|&id| {
                let arr = CFArray::from_CFTypes(&[CFNumber::from(id as i64)]);
                let raw = unsafe { f(self.cid, 0x7, arr.as_concrete_TypeRef()) };
                if raw.is_null() {
                    return None;
                }
                let out: CFArray<CFType> = unsafe { CFArray::wrap_under_create_rule(raw) };
                let n = out.iter().next()?.downcast::<CFNumber>()?;
                n.to_i64().map(|v| v as u64)
            })
            .collect()
    }
}

fn dict_get(d: &CFDictionary, key: &str) -> Option<CFType> {
    let k = CFString::new(key);
    d.find(k.as_concrete_TypeRef() as *const c_void)
        .map(|p| unsafe { CFType::wrap_under_get_rule(*p as *const _) })
}

fn dict_i64(d: &CFDictionary, key: &str) -> Option<i64> {
    dict_get(d, key)?.downcast::<CFNumber>()?.to_i64()
}

fn dict_str(d: &CFDictionary, key: &str) -> Option<String> {
    Some(dict_get(d, key)?.downcast::<CFString>()?.to_string())
}
