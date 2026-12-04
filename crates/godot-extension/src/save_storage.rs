use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use healer_duty_core::MAX_SAVE_BYTES;

static TEMP_SEQUENCE: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StorageError {
    Busy,
    MissingFile,
    InvalidExistingPrimary,
    InvalidBackup,
    InvalidSaveData,
    BackupMissing,
    PrimaryIsValid,
    TooLarge,
    Io,
    AtomicReplace,
}

impl std::fmt::Display for StorageError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::Busy => "セーブ処理が別のプロセスで実行中です",
            Self::MissingFile => "セーブファイルがありません",
            Self::InvalidExistingPrimary => {
                "現在のセーブが壊れているため上書きできません。backupを明示復元してください"
            }
            Self::InvalidBackup => "backupのセーブデータが壊れています",
            Self::InvalidSaveData => "保存するデータが不正です",
            Self::BackupMissing => "backupファイルがありません",
            Self::PrimaryIsValid => "現在のセーブが正常なためbackup復元を行いません",
            Self::TooLarge => "セーブファイルのサイズが上限を超えています",
            Self::Io => "セーブファイルの読み書きに失敗しました",
            Self::AtomicReplace => "セーブファイルを安全に置き換えられませんでした",
        })
    }
}

pub fn save_exists(primary: &Path) -> bool {
    primary.is_file()
}

pub fn backup_exists(primary: &Path) -> bool {
    backup_path(primary).is_file()
}

pub fn read_save(primary: &Path, from_backup: bool) -> Result<Vec<u8>, StorageError> {
    let path = if from_backup {
        backup_path(primary)
    } else {
        primary.to_owned()
    };
    read_bounded(&path).map_err(|error| match error {
        ReadError::Missing => {
            if from_backup {
                StorageError::BackupMissing
            } else {
                StorageError::MissingFile
            }
        }
        ReadError::TooLarge => StorageError::TooLarge,
        ReadError::Io => StorageError::Io,
    })
}

pub fn write_save(
    primary: &Path,
    bytes: &[u8],
    validate: impl Fn(&[u8]) -> bool,
) -> Result<(), StorageError> {
    if bytes.len() > MAX_SAVE_BYTES || !validate(bytes) {
        return Err(StorageError::InvalidSaveData);
    }
    let _lock = WriterLock::acquire()?;
    let parent = primary
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    fs::create_dir_all(parent).map_err(|_| StorageError::Io)?;

    if primary.exists() {
        let old = read_bounded(primary).map_err(|error| match error {
            ReadError::TooLarge => StorageError::TooLarge,
            ReadError::Missing | ReadError::Io => StorageError::Io,
        })?;
        if !validate(&old) {
            return Err(StorageError::InvalidExistingPrimary);
        }
        let temp = write_temp(primary, bytes)?;
        if let Err(error) = verify_temp(&temp, bytes, &validate) {
            let _ = fs::remove_file(&temp);
            return Err(error);
        }

        let backup = backup_path(primary);
        let previous_backup = if backup.exists() {
            let staged = unique_sibling(&backup, "previous");
            if let Err(error) = replace_or_move(&backup, &staged, false) {
                let _ = fs::remove_file(&temp);
                return Err(error);
            }
            Some(staged)
        } else {
            None
        };
        if let Err(error) = replace_primary_with_backup(&temp, primary, &backup) {
            let _ = fs::remove_file(&temp);
            if let Some(staged) = previous_backup.as_ref()
                && !backup.exists()
            {
                let _ = replace_or_move(staged, &backup, false);
            }
            return Err(error);
        }
        if let Some(staged) = previous_backup {
            let _ = fs::remove_file(staged);
        }
        Ok(())
    } else {
        let temp = write_temp(primary, bytes)?;
        if let Err(error) = verify_temp(&temp, bytes, &validate) {
            let _ = fs::remove_file(&temp);
            return Err(error);
        }
        if let Err(error) = replace_or_move(&temp, primary, false) {
            let _ = fs::remove_file(&temp);
            return Err(error);
        }
        Ok(())
    }
}

/// Restores the backup only when the current primary is missing or invalid.
pub fn restore_backup(
    primary: &Path,
    validate: impl Fn(&[u8]) -> bool,
) -> Result<(), StorageError> {
    let _lock = WriterLock::acquire()?;
    let backup = backup_path(primary);
    let bytes = read_bounded(&backup).map_err(|error| match error {
        ReadError::Missing => StorageError::BackupMissing,
        ReadError::TooLarge => StorageError::TooLarge,
        ReadError::Io => StorageError::Io,
    })?;
    restore_snapshot_locked(primary, &bytes, &validate)
}

/// Promotes an already-read snapshot without reading its source file again.
pub fn restore_snapshot(
    primary: &Path,
    bytes: &[u8],
    validate: impl Fn(&[u8]) -> bool,
) -> Result<(), StorageError> {
    let _lock = WriterLock::acquire()?;
    restore_snapshot_locked(primary, bytes, &validate)
}

fn restore_snapshot_locked(
    primary: &Path,
    bytes: &[u8],
    validate: &impl Fn(&[u8]) -> bool,
) -> Result<(), StorageError> {
    if bytes.len() > MAX_SAVE_BYTES {
        return Err(StorageError::TooLarge);
    }
    if !validate(bytes) {
        return Err(StorageError::InvalidSaveData);
    }
    if primary.exists() && read_bounded(primary).is_ok_and(|existing| validate(&existing)) {
        return Err(StorageError::PrimaryIsValid);
    }
    let parent = primary
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    fs::create_dir_all(parent).map_err(|_| StorageError::Io)?;
    let temp = write_temp(primary, bytes)?;
    if let Err(error) = verify_temp(&temp, bytes, validate) {
        let _ = fs::remove_file(&temp);
        return Err(error);
    }
    if let Err(error) = replace_primary(&temp, primary) {
        let _ = fs::remove_file(&temp);
        return Err(error);
    }
    Ok(())
}

pub fn backup_path(primary: &Path) -> PathBuf {
    let mut value = primary.as_os_str().to_owned();
    value.push(".bak");
    PathBuf::from(value)
}

enum ReadError {
    Missing,
    TooLarge,
    Io,
}

fn read_bounded(path: &Path) -> Result<Vec<u8>, ReadError> {
    let file = File::open(path).map_err(|error| {
        if error.kind() == io::ErrorKind::NotFound {
            ReadError::Missing
        } else {
            ReadError::Io
        }
    })?;
    let mut bytes = Vec::new();
    file.take((MAX_SAVE_BYTES + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|_| ReadError::Io)?;
    if bytes.len() > MAX_SAVE_BYTES {
        return Err(ReadError::TooLarge);
    }
    Ok(bytes)
}

fn write_temp(path: &Path, bytes: &[u8]) -> Result<PathBuf, StorageError> {
    let temp = unique_sibling(path, "tmp");
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp)
        .map_err(|_| StorageError::Io)?;
    if file.write_all(bytes).is_err() || file.flush().is_err() || file.sync_all().is_err() {
        let _ = fs::remove_file(&temp);
        return Err(StorageError::Io);
    }
    Ok(temp)
}

fn verify_temp(
    path: &Path,
    expected: &[u8],
    validate: &impl Fn(&[u8]) -> bool,
) -> Result<(), StorageError> {
    let actual = read_bounded(path).map_err(|_| StorageError::Io)?;
    if actual != expected || !validate(&actual) {
        return Err(StorageError::InvalidBackup);
    }
    Ok(())
}

fn unique_sibling(path: &Path, suffix: &str) -> PathBuf {
    let sequence = TEMP_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(format!(".{suffix}-{}-{sequence}", std::process::id()));
    path.with_file_name(name)
}

#[cfg(windows)]
fn replace_primary(temp: &Path, primary: &Path) -> Result<(), StorageError> {
    if !primary.exists() {
        return replace_or_move(temp, primary, false);
    }
    let rollback = unique_sibling(primary, "rollback");
    replace_primary_with_backup(temp, primary, &rollback)?;
    let _ = fs::remove_file(rollback);
    Ok(())
}

#[cfg(not(windows))]
fn replace_primary(temp: &Path, primary: &Path) -> Result<(), StorageError> {
    if !primary.exists() {
        return replace_or_move(temp, primary, false);
    }
    let rollback = unique_sibling(primary, "rollback");
    replace_primary_with_backup(temp, primary, &rollback)?;
    let _ = fs::remove_file(rollback);
    Ok(())
}

#[cfg(windows)]
fn replace_primary_with_backup(
    temp: &Path,
    primary: &Path,
    backup: &Path,
) -> Result<(), StorageError> {
    let temp = wide_path(temp);
    let primary = wide_path(primary);
    let backup = wide_path(backup);
    // ReplaceFileW atomically swaps primary and records the old file at backup.
    let replaced = unsafe {
        ReplaceFileW(
            primary.as_ptr(),
            temp.as_ptr(),
            backup.as_ptr(),
            0,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    };
    if replaced == 0 {
        // ERROR_UNABLE_TO_MOVE_REPLACEMENT_2 leaves the old primary at backup.
        // Move it back before reporting failure so the caller still has its old primary.
        if unsafe { GetLastError() } == 1177 {
            let recovered =
                unsafe { MoveFileExW(backup.as_ptr(), primary.as_ptr(), MOVEFILE_WRITE_THROUGH) };
            if recovered == 0 {
                return Err(StorageError::AtomicReplace);
            }
        }
        Err(StorageError::AtomicReplace)
    } else {
        Ok(())
    }
}

#[cfg(not(windows))]
fn replace_primary_with_backup(
    temp: &Path,
    primary: &Path,
    backup: &Path,
) -> Result<(), StorageError> {
    fs::rename(primary, backup).map_err(|_| StorageError::AtomicReplace)?;
    if fs::rename(temp, primary).is_err() {
        let _ = fs::rename(backup, primary);
        return Err(StorageError::AtomicReplace);
    }
    Ok(())
}

fn replace_or_move(
    temp: &Path,
    destination: &Path,
    destination_exists: bool,
) -> Result<(), StorageError> {
    #[cfg(windows)]
    {
        let temp = wide_path(temp);
        let destination = wide_path(destination);
        let flags = MOVEFILE_WRITE_THROUGH
            | if destination_exists {
                MOVEFILE_REPLACE_EXISTING
            } else {
                0
            };
        let moved = unsafe { MoveFileExW(temp.as_ptr(), destination.as_ptr(), flags) };
        if moved == 0 {
            return Err(StorageError::AtomicReplace);
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        if destination_exists {
            fs::remove_file(destination).map_err(|_| StorageError::AtomicReplace)?;
        }
        fs::rename(temp, destination).map_err(|_| StorageError::AtomicReplace)
    }
}

#[cfg(windows)]
fn wide_path(path: &Path) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    path.as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

#[cfg(windows)]
const MOVEFILE_REPLACE_EXISTING: u32 = 0x0000_0001;
#[cfg(windows)]
const MOVEFILE_WRITE_THROUGH: u32 = 0x0000_0008;

#[cfg(windows)]
struct WriterLock(*mut std::ffi::c_void);

#[cfg(windows)]
impl WriterLock {
    fn acquire() -> Result<Self, StorageError> {
        const WAIT_OBJECT_0: u32 = 0;
        const WAIT_ABANDONED: u32 = 0x80;
        const LOCK_NAME: &[u16] = &[
            76, 111, 99, 97, 108, 92, 72, 101, 97, 108, 101, 114, 68, 117, 116, 121, 83, 97, 118,
            101, 83, 108, 111, 116, 86, 49, 0,
        ];
        let handle = unsafe { CreateMutexW(std::ptr::null_mut(), 0, LOCK_NAME.as_ptr()) };
        if handle.is_null() {
            return Err(StorageError::Io);
        }
        let result = unsafe { WaitForSingleObject(handle, 5000) };
        if result == WAIT_OBJECT_0 || result == WAIT_ABANDONED {
            Ok(Self(handle))
        } else {
            unsafe { CloseHandle(handle) };
            Err(if result == 0x102 {
                StorageError::Busy
            } else {
                StorageError::Io
            })
        }
    }
}

#[cfg(windows)]
impl Drop for WriterLock {
    fn drop(&mut self) {
        unsafe {
            ReleaseMutex(self.0);
            CloseHandle(self.0);
        }
    }
}

#[cfg(not(windows))]
struct WriterLock;

#[cfg(not(windows))]
impl WriterLock {
    fn acquire() -> Result<Self, StorageError> {
        Ok(Self)
    }
}

#[cfg(windows)]
#[link(name = "Kernel32")]
unsafe extern "system" {
    fn CreateMutexW(
        attributes: *mut std::ffi::c_void,
        initial_owner: i32,
        name: *const u16,
    ) -> *mut std::ffi::c_void;
    fn WaitForSingleObject(handle: *mut std::ffi::c_void, milliseconds: u32) -> u32;
    fn ReleaseMutex(handle: *mut std::ffi::c_void) -> i32;
    fn CloseHandle(handle: *mut std::ffi::c_void) -> i32;
    fn GetLastError() -> u32;
    fn MoveFileExW(existing: *const u16, new: *const u16, flags: u32) -> i32;
    fn ReplaceFileW(
        replaced: *const u16,
        replacement: *const u16,
        backup: *const u16,
        flags: u32,
        exclude: *mut std::ffi::c_void,
        reserved: *mut std::ffi::c_void,
    ) -> i32;
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TestDirectory(PathBuf);

    impl TestDirectory {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!(
                "healerduty-save-storage-{}-{}",
                std::process::id(),
                TEMP_SEQUENCE.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for TestDirectory {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn write_keeps_previous_valid_save_as_backup_and_restore_is_explicit() {
        let directory = TestDirectory::new();
        let primary = directory.0.join("save.json");
        let validate = |bytes: &[u8]| bytes.starts_with(b"valid-");
        write_save(&primary, b"valid-first", validate).unwrap();
        write_save(&primary, b"valid-second", validate).unwrap();
        assert_eq!(read_save(&primary, false).unwrap(), b"valid-second");
        assert_eq!(read_save(&primary, true).unwrap(), b"valid-first");
        assert_eq!(
            restore_backup(&primary, validate),
            Err(StorageError::PrimaryIsValid)
        );

        fs::write(&primary, b"corrupt").unwrap();
        restore_backup(&primary, validate).unwrap();
        assert_eq!(read_save(&primary, false).unwrap(), b"valid-first");
        assert_eq!(read_save(&primary, true).unwrap(), b"valid-first");
    }

    #[test]
    fn failed_write_preserves_primary_and_does_not_replace_backup() {
        let directory = TestDirectory::new();
        let primary = directory.0.join("save.json");
        let validate = |bytes: &[u8]| bytes.starts_with(b"valid-");
        write_save(&primary, b"valid-first", validate).unwrap();
        write_save(&primary, b"valid-second", validate).unwrap();
        let backup_before = read_save(&primary, true).unwrap();
        let error = write_save(&primary, b"invalid", validate).unwrap_err();
        assert_eq!(error, StorageError::InvalidSaveData);
        assert_eq!(read_save(&primary, false).unwrap(), b"valid-second");
        assert_eq!(read_save(&primary, true).unwrap(), backup_before);
    }

    #[test]
    fn restore_snapshot_uses_captured_bytes_and_preserves_backup() {
        let directory = TestDirectory::new();
        let primary = directory.0.join("save.json");
        let validate = |bytes: &[u8]| bytes.starts_with(b"valid-");
        write_save(&primary, b"valid-first", validate).unwrap();
        write_save(&primary, b"valid-second", validate).unwrap();

        let staged_snapshot = read_save(&primary, true).unwrap();
        fs::write(backup_path(&primary), b"valid-source-changed").unwrap();
        fs::write(&primary, b"corrupt-primary").unwrap();

        restore_snapshot(&primary, &staged_snapshot, validate).unwrap();

        assert_eq!(read_save(&primary, false).unwrap(), b"valid-first");
        assert_eq!(read_save(&primary, true).unwrap(), b"valid-source-changed");
    }

    #[cfg(windows)]
    #[test]
    fn failed_windows_primary_replace_keeps_both_existing_generations() {
        use std::os::windows::fs::OpenOptionsExt;

        let directory = TestDirectory::new();
        let primary = directory.0.join("save.json");
        let validate = |bytes: &[u8]| bytes.starts_with(b"valid-");
        write_save(&primary, b"valid-first", validate).unwrap();
        write_save(&primary, b"valid-second", validate).unwrap();

        // Keep the existing primary readable while denying delete/rename sharing so
        // ReplaceFileW fails after staging the replacement.
        let _hold_primary = OpenOptions::new()
            .read(true)
            .share_mode(0x0000_0001)
            .open(&primary)
            .unwrap();
        assert_eq!(
            write_save(&primary, b"valid-third", validate),
            Err(StorageError::AtomicReplace)
        );
        assert_eq!(read_save(&primary, false).unwrap(), b"valid-second");
        assert_eq!(read_save(&primary, true).unwrap(), b"valid-first");
    }

    #[cfg(windows)]
    #[test]
    fn failed_windows_backup_restore_keeps_corrupt_primary_and_valid_backup() {
        use std::os::windows::fs::OpenOptionsExt;

        let directory = TestDirectory::new();
        let primary = directory.0.join("save.json");
        let validate = |bytes: &[u8]| bytes.starts_with(b"valid-");
        write_save(&primary, b"valid-first", validate).unwrap();
        write_save(&primary, b"valid-second", validate).unwrap();
        fs::write(&primary, b"corrupt-primary").unwrap();
        let _hold_primary = OpenOptions::new()
            .read(true)
            .share_mode(0x0000_0001)
            .open(&primary)
            .unwrap();

        assert_eq!(
            restore_backup(&primary, validate),
            Err(StorageError::AtomicReplace)
        );
        assert_eq!(read_save(&primary, false).unwrap(), b"corrupt-primary");
        assert_eq!(read_save(&primary, true).unwrap(), b"valid-first");
    }
}
