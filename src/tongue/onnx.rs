//! Runs neural networks with the ONNX Runtime that sherpa-onnx has brought along.
//! Its C interface is one table of functions; the few that are needed here have
//! been there since its first version, and their places never change.
use anyhow::{Context, Result, anyhow, ensure};
use std::ffi::{CStr, c_char, c_int, c_void};
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::sync::OnceLock;
use windows::Win32::System::LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW};
use windows::core::{HSTRING, s};

type Any = *mut c_void;
/// Null if all went well.
type Status = *mut c_void;

/// The version of the table that is asked for. Any newer library has it, too.
const VERSION: u32 = 16;
/// The numbers that the library has for these kinds of data.
const REAL: c_int = 1;
const WHOLE: c_int = 7;

#[repr(C)]
struct Base {
    api: unsafe extern "system" fn(u32) -> *const Api,
    version: unsafe extern "system" fn() -> *const c_char,
}

/// The table, up to the last function that is needed. The gaps are functions that
/// are not. The order is that of `struct OrtApi` in onnxruntime_c_api.h.
#[repr(C)]
struct Api {
    _0: [usize; 2],
    message: unsafe extern "system" fn(Status) -> *const c_char,
    create_env: unsafe extern "system" fn(c_int, *const c_char, *mut Any) -> Status,
    _4: [usize; 3],
    create_session: unsafe extern "system" fn(Any, *const u16, Any, *mut Any) -> Status,
    _8: usize,
    run: unsafe extern "system" fn(Any, Any, *const *const c_char, *const Any, usize, *const *const c_char, usize, *mut Any) -> Status,
    create_options: unsafe extern "system" fn(*mut Any) -> Status,
    _11: [usize; 12],
    set_optimization: unsafe extern "system" fn(Any, c_int) -> Status,
    set_threads: unsafe extern "system" fn(Any, c_int) -> Status,
    set_side_threads: unsafe extern "system" fn(Any, c_int) -> Status,
    _26: [usize; 23],
    create_tensor: unsafe extern "system" fn(Any, *mut c_void, usize, *const i64, usize, c_int, *mut Any) -> Status,
    _50: usize,
    data: unsafe extern "system" fn(Any, *mut *mut c_void) -> Status,
    _52: [usize; 8],
    kind: unsafe extern "system" fn(Any, *mut c_int) -> Status,
    dimensions: unsafe extern "system" fn(Any, *mut usize) -> Status,
    shape: unsafe extern "system" fn(Any, *mut i64, usize) -> Status,
    _63: [usize; 2],
    info: unsafe extern "system" fn(Any, *mut Any) -> Status,
    _66: [usize; 3],
    create_memory: unsafe extern "system" fn(c_int, c_int, *mut Any) -> Status,
    _70: [usize; 22],
    release_env: Release,
    release_status: Release,
    release_memory: Release,
    release_session: Release,
    release_value: Release,
    _97: [usize; 2],
    release_info: Release,
    release_options: Release,
    _101: [usize; 29],
    set_more: unsafe extern "system" fn(Any, *const c_char, *const c_char) -> Status,
}

type Release = unsafe extern "system" fn(Any);

/// Something that belongs to the library, and is given back in the end.
struct Owned(Any, Release);

impl Drop for Owned {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { (self.1)(self.0) };
        }
    }
}

/// The library beside this program. What another folder has under this name is
/// never taken: Windows itself has one, and it is older.
fn library() -> Result<PathBuf> {
    let program = std::env::current_exe()?;
    let folder = program.parent().context("the program is in no folder")?;
    // The tests and examples of cargo are one folder deeper than the program.
    let above = folder.parent().filter(|_| folder.file_name().is_some_and(|n| n == "examples" || n == "deps"));
    let found = [Some(folder), above].into_iter().flatten().map(|f| f.join("onnxruntime.dll")).find(|f| f.is_file());
    found.context("onnxruntime.dll is missing")
}

fn api() -> Result<&'static Api> {
    static API: OnceLock<Result<&'static Api, String>> = OnceLock::new();
    let load = || -> Result<&'static Api> {
        // It is most likely in use already. Then this is the same one.
        let path = HSTRING::from(library()?.as_os_str());
        let module = unsafe { LoadLibraryExW(&path, None, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32) }?;
        let base = unsafe { GetProcAddress(module, s!("OrtGetApiBase")) }.context("onnxruntime.dll is another library")?;
        // It stays loaded as long as the program runs, and so does the table.
        unsafe {
            let base: unsafe extern "system" fn() -> *const Base = std::mem::transmute(base);
            let base = base().as_ref().context("onnxruntime.dll does not answer")?;
            ((base.api)(VERSION)).as_ref().with_context(|| format!("onnxruntime.dll is too old: {}", CStr::from_ptr((base.version)()).to_string_lossy()))
        }
    };
    API.get_or_init(|| load().map_err(|e| format!("{e:#}"))).as_ref().map(|a| *a).map_err(|e| anyhow!("{e}"))
}

impl Api {
    fn check(&self, status: Status) -> Result<()> {
        if status.is_null() {
            return Ok(());
        }
        let status = Owned(status, self.release_status);
        Err(anyhow!("{}", unsafe { CStr::from_ptr((self.message)(status.0)) }.to_string_lossy()))
    }

    /// Something new from the library.
    fn make(&self, release: Release, f: impl FnOnce(*mut Any) -> Status) -> Result<Owned> {
        let mut new = null_mut();
        let status = f(&mut new);
        let new = Owned(new, release);
        self.check(status)?;
        ensure!(!new.0.is_null(), "onnxruntime has given nothing");
        Ok(new)
    }
}

pub enum Data<'a> {
    Whole(&'a [i64]),
    Real(&'a [f32]),
}

/// What goes in: its name, its shape and its numbers.
pub type Input<'a> = (&'a CStr, &'a [usize], Data<'a>);

/// What comes out.
#[derive(Debug)]
pub struct Tensor {
    pub shape: Vec<usize>,
    pub data: Vec<f32>,
}

/// One network. It may go from thread to thread, but two cannot use it at once.
pub struct Session {
    api: &'static Api,
    session: Owned,
    memory: Owned,
    /// It has to be there until the others are gone, so it comes last.
    _env: Owned,
}

unsafe impl Send for Session {}

impl Session {
    pub fn new(file: &Path, threads: usize) -> Result<Self> {
        let api = api()?;
        unsafe {
            // 3: only errors are written to the console.
            let env = api.make(api.release_env, |e| (api.create_env)(3, c"autumn".as_ptr(), e))?;
            let options = api.make(api.release_options, |o| (api.create_options)(o))?;
            api.check((api.set_optimization)(options.0, 99))?; // everything
            api.check((api.set_threads)(options.0, threads.clamp(1, 64) as c_int))?;
            api.check((api.set_side_threads)(options.0, 1))?;
            // Threads that wait for work would keep the processor busy otherwise.
            api.check((api.set_more)(options.0, c"session.intra_op.allow_spinning".as_ptr(), c"0".as_ptr()))?;
            let memory = api.make(api.release_memory, |m| (api.create_memory)(0, 0, m))?;
            let path: Vec<u16> = file.as_os_str().encode_wide().chain([0]).collect();
            let session = api.make(api.release_session, |s| (api.create_session)(env.0, path.as_ptr(), options.0, s)).with_context(|| format!("{} could not be loaded", file.display()))?;
            Ok(Self { api, session, memory, _env: env })
        }
    }

    pub fn run(&self, inputs: &[Input], outputs: &[&CStr]) -> Result<Vec<Tensor>> {
        let api = self.api;
        let mut values = Vec::with_capacity(inputs.len());
        for (name, shape, data) in inputs {
            // The library only reads what it is given.
            let (at, len, size, kind) = match data {
                Data::Whole(d) => (d.as_ptr().cast_mut().cast::<c_void>(), d.len(), 8, WHOLE),
                Data::Real(d) => (d.as_ptr().cast_mut().cast::<c_void>(), d.len(), 4, REAL),
            };
            ensure!(shape.iter().product::<usize>() == len, "{name:?} has {len} numbers, and not {shape:?}");
            let shape: Vec<i64> = shape.iter().map(|n| *n as i64).collect();
            values.push(api.make(api.release_value, |v| unsafe { (api.create_tensor)(self.memory.0, at, len * size, shape.as_ptr(), shape.len(), kind, v) })?);
        }
        let names: Vec<*const c_char> = inputs.iter().map(|i| i.0.as_ptr()).collect();
        let wanted: Vec<*const c_char> = outputs.iter().map(|n| n.as_ptr()).collect();
        let given: Vec<Any> = values.iter().map(|v| v.0).collect();
        let mut out = vec![null_mut(); outputs.len()];
        let status = unsafe { (api.run)(self.session.0, null_mut(), names.as_ptr(), given.as_ptr(), given.len(), wanted.as_ptr(), wanted.len(), out.as_mut_ptr()) };
        let out: Vec<Owned> = out.into_iter().map(|v| Owned(v, api.release_value)).collect();
        api.check(status)?;
        out.iter().map(|v| self.read(v)).collect()
    }

    /// A copy of what the library holds.
    fn read(&self, value: &Owned) -> Result<Tensor> {
        let api = self.api;
        ensure!(!value.0.is_null(), "the network has given nothing");
        unsafe {
            let info = api.make(api.release_info, |i| (api.info)(value.0, i))?;
            let (mut kind, mut count) = (0, 0);
            api.check((api.kind)(info.0, &mut kind))?;
            api.check((api.dimensions)(info.0, &mut count))?;
            ensure!(kind == REAL && count < 9, "the network has given something else");
            let mut shape = vec![0i64; count];
            api.check((api.shape)(info.0, shape.as_mut_ptr(), count))?;
            let shape: Vec<usize> = shape.into_iter().map(|n| usize::try_from(n).unwrap_or(0)).collect();
            let len = shape.iter().product();
            let mut data = null::<c_void>().cast_mut();
            api.check((api.data)(value.0, &mut data))?;
            let data = if len == 0 || data.is_null() { Vec::new() } else { std::slice::from_raw_parts(data.cast::<f32>(), len).to_vec() };
            ensure!(data.len() == len, "the network has given nothing");
            Ok(Tensor { shape, data })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::offset_of;

    /// The places are those of the header of version 1.28.2.
    #[test]
    fn the_table_has_no_gap_too_many() {
        for (at, place) in [
            (offset_of!(Api, message), 2), (offset_of!(Api, create_env), 3), (offset_of!(Api, create_session), 7), (offset_of!(Api, run), 9), (offset_of!(Api, create_options), 10),
            (offset_of!(Api, set_optimization), 23), (offset_of!(Api, set_threads), 24), (offset_of!(Api, set_side_threads), 25), (offset_of!(Api, create_tensor), 49), (offset_of!(Api, data), 51),
            (offset_of!(Api, kind), 60), (offset_of!(Api, dimensions), 61), (offset_of!(Api, shape), 62), (offset_of!(Api, info), 65), (offset_of!(Api, create_memory), 69),
            (offset_of!(Api, release_env), 92), (offset_of!(Api, release_status), 93), (offset_of!(Api, release_memory), 94), (offset_of!(Api, release_session), 95), (offset_of!(Api, release_value), 96),
            (offset_of!(Api, release_info), 99), (offset_of!(Api, release_options), 100), (offset_of!(Api, set_more), 130),
        ] {
            assert_eq!(at, place * size_of::<usize>());
        }
    }

    /// The library is there, and says what is wrong instead of ending the program.
    #[test]
    fn says_what_is_wrong() {
        if library().is_err() {
            return;
        }
        let file = std::env::temp_dir().join(format!("autumn-no-network-{}.onnx", std::process::id()));
        assert!(Session::new(&file, 1).is_err());
        std::fs::write(&file, b"this is no network").unwrap();
        let wrong = Session::new(&file, 1).err().map(|e| format!("{e:#}"));
        let _ = std::fs::remove_file(&file);
        assert!(wrong.is_some_and(|e| e.contains("could not be loaded")));
    }
}
