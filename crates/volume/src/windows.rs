//! Windows: a drive is its volume serial, a folder its 128-bit file ID
//! (`FILE_ID_INFO`). A folder keeps its ID when it is renamed or moved on
//! its drive, and the drive keeps its serial under any letter or name, so
//! `OpenFileById` finds it wherever it went. Every call here only reads.

use crate::FolderId;
use std::ffi::{OsStr, OsString};
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
use std::ptr;
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, ExtendedFileIdType, FileIdInfo, FindFirstVolumeW, FindNextVolumeW,
    FindVolumeClose, GetFileInformationByHandleEx, GetFinalPathNameByHandleW,
    GetVolumePathNamesForVolumeNameW, OpenFileById, FILE_FLAG_BACKUP_SEMANTICS, FILE_ID_128,
    FILE_ID_DESCRIPTOR, FILE_ID_DESCRIPTOR_0, FILE_ID_INFO, FILE_NAME_NORMALIZED,
    FILE_READ_ATTRIBUTES, FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
    VOLUME_NAME_DOS,
};
use windows_sys::Win32::System::Diagnostics::Debug::{
    SetThreadErrorMode, SEM_FAILCRITICALERRORS, THREAD_ERROR_MODE,
};

/// Anyone else may read, write or delete it while it is open.
const SHARE_ALL: u32 = FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE;

/// An open handle, closed when dropped.
struct Handle(HANDLE);

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: the handle was returned open by CreateFileW or OpenFileById
        // and is closed exactly once, here.
        unsafe {
            CloseHandle(self.0);
        }
    }
}

/// While alive, a drive without its disk (an empty card reader) fails
/// quietly instead of asking the person to insert one.
struct QuietDrives(THREAD_ERROR_MODE);

impl QuietDrives {
    fn new() -> Self {
        let mut before: THREAD_ERROR_MODE = 0;
        // SAFETY: `before` is a valid place for the old mode to be written.
        unsafe {
            SetThreadErrorMode(SEM_FAILCRITICALERRORS, &mut before);
        }
        Self(before)
    }
}

impl Drop for QuietDrives {
    fn drop(&mut self) {
        // SAFETY: restores the mode read in `new`; the old mode isn't wanted.
        unsafe {
            SetThreadErrorMode(self.0, ptr::null_mut());
        }
    }
}

fn wide(text: &OsStr) -> Vec<u16> {
    text.encode_wide().chain(std::iter::once(0)).collect()
}

/// Open a file or folder to read its attributes only.
fn open(name: &[u16]) -> Option<Handle> {
    // SAFETY: `name` is NUL-terminated and outlives the call; no security
    // attributes or template file are passed.
    let handle = unsafe {
        CreateFileW(
            name.as_ptr(),
            FILE_READ_ATTRIBUTES,
            SHARE_ALL,
            ptr::null(),
            OPEN_EXISTING,
            FILE_FLAG_BACKUP_SEMANTICS,
            ptr::null_mut(),
        )
    };
    (handle != INVALID_HANDLE_VALUE).then_some(Handle(handle))
}

fn id_info(handle: &Handle) -> Option<FILE_ID_INFO> {
    let mut info = FILE_ID_INFO::default();
    let size = u32::try_from(std::mem::size_of::<FILE_ID_INFO>()).ok()?;
    // SAFETY: `info` is a FILE_ID_INFO and `size` is its own size.
    let read = unsafe {
        GetFileInformationByHandleEx(
            handle.0,
            FileIdInfo,
            (&mut info as *mut FILE_ID_INFO).cast(),
            size,
        )
    };
    (read != 0).then_some(info)
}

pub(crate) fn identify(folder: &Path) -> Option<FolderId> {
    let info = id_info(&open(&wide(folder.as_os_str()))?)?;
    Some(FolderId {
        volume: format!("{:016x}", info.VolumeSerialNumber),
        file: info
            .FileId
            .Identifier
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect(),
    })
}

/// Every local drive's volume name (`\\?\Volume{…}\`, NUL-terminated).
fn volumes() -> Vec<Vec<u16>> {
    // A volume name is 49 characters and its NUL.
    let mut name = [0u16; 64];
    let length = name.len() as u32;
    let mut out = Vec::new();
    // SAFETY: `name` and `length` describe the same buffer.
    let search = unsafe { FindFirstVolumeW(name.as_mut_ptr(), length) };
    if search == INVALID_HANDLE_VALUE {
        return out;
    }
    loop {
        let end = name.iter().position(|c| *c == 0).unwrap_or(name.len());
        let mut found = name[..end].to_vec();
        found.push(0);
        out.push(found);
        // SAFETY: `search` is the open volume search; the buffer as above.
        if unsafe { FindNextVolumeW(search, name.as_mut_ptr(), length) } == 0 {
            break;
        }
    }
    // SAFETY: `search` came from FindFirstVolumeW and is closed once.
    unsafe {
        FindVolumeClose(search);
    }
    out
}

/// The drive whose serial is `serial`: its volume name and its root, open.
fn volume_with(serial: &str) -> Option<(Vec<u16>, Handle)> {
    let serial = u64::from_str_radix(serial, 16).ok()?;
    let _quiet = QuietDrives::new();
    volumes().into_iter().find_map(|name| {
        // The trailing backslash opens the drive's root folder.
        let root = open(&name)?;
        (id_info(&root)?.VolumeSerialNumber == serial).then_some((name, root))
    })
}

pub(crate) fn find(id: &FolderId) -> Option<PathBuf> {
    let mut identifier = [0u8; 16];
    if id.file.len() != 32 {
        return None;
    }
    for (byte, pair) in identifier.iter_mut().zip(id.file.as_bytes().chunks(2)) {
        *byte = u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok()?;
    }
    let (_, root) = volume_with(&id.volume)?;
    let descriptor = FILE_ID_DESCRIPTOR {
        dwSize: u32::try_from(std::mem::size_of::<FILE_ID_DESCRIPTOR>()).ok()?,
        Type: ExtendedFileIdType,
        Anonymous: FILE_ID_DESCRIPTOR_0 {
            ExtendedFileId: FILE_ID_128 {
                Identifier: identifier,
            },
        },
    };
    // SAFETY: `root` is open on the drive and `descriptor` is fully set;
    // no security attributes are passed.
    let handle = unsafe {
        OpenFileById(
            root.0,
            &descriptor,
            FILE_READ_ATTRIBUTES,
            SHARE_ALL,
            ptr::null(),
            FILE_FLAG_BACKUP_SEMANTICS,
        )
    };
    if handle == INVALID_HANDLE_VALUE {
        return None;
    }
    let path = final_path(&Handle(handle))?;
    path.is_dir().then_some(path)
}

/// The path an open folder has now, with its drive letter.
fn final_path(handle: &Handle) -> Option<PathBuf> {
    let mut path = vec![0u16; 512];
    loop {
        let length = u32::try_from(path.len()).ok()?;
        // SAFETY: `path` and `length` describe the same buffer.
        let written = unsafe {
            GetFinalPathNameByHandleW(
                handle.0,
                path.as_mut_ptr(),
                length,
                FILE_NAME_NORMALIZED | VOLUME_NAME_DOS,
            )
        } as usize;
        if written == 0 {
            return None;
        }
        if written < path.len() {
            path.truncate(written);
            return Some(plain(PathBuf::from(OsString::from_wide(&path))));
        }
        // Too small: `written` is the size it needs.
        path.resize(written + 1, 0);
    }
}

/// `\\?\D:\x` as `D:\x`, the way every other path in the app is written.
fn plain(path: PathBuf) -> PathBuf {
    let text = path.to_string_lossy();
    match text.strip_prefix(r"\\?\") {
        Some(rest) if rest.as_bytes().get(1) == Some(&b':') => PathBuf::from(rest),
        _ => path,
    }
}

pub(crate) fn mount_of(volume: &str) -> Option<PathBuf> {
    let (name, _) = volume_with(volume)?;
    let mut paths = vec![0u16; 256];
    loop {
        let mut needed = 0u32;
        let length = u32::try_from(paths.len()).ok()?;
        // SAFETY: `name` is NUL-terminated; `paths` and `length` describe the
        // same buffer; `needed` receives the size it takes.
        let read = unsafe {
            GetVolumePathNamesForVolumeNameW(name.as_ptr(), paths.as_mut_ptr(), length, &mut needed)
        };
        if read != 0 {
            let end = paths.iter().position(|c| *c == 0).unwrap_or(0);
            return (end > 0).then(|| PathBuf::from(OsString::from_wide(&paths[..end])));
        }
        let needed = usize::try_from(needed).ok()?;
        if needed <= paths.len() {
            return None;
        }
        paths.resize(needed, 0);
    }
}
