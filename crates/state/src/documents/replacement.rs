use atomicwrites::replace_atomic;
use std::{
	fs::File,
	io::{self, Write},
	path::Path,
};

pub(super) fn publish(path: &Path, bytes: &[u8]) -> io::Result<()> {
	let parent = path
		.parent()
		.filter(|directory| !directory.as_os_str().is_empty())
		.unwrap_or_else(|| Path::new("."));
	let stage = tempfile::Builder::new()
		.prefix(".atomicwrite")
		.tempdir_in(parent)?;
	let staged_path = stage.path().join("document");
	// Close the flushed file before asking the OS to replace the destination.
	{
		let mut file = File::create_new(&staged_path)?;
		file.write_all(bytes)?;
		file.sync_all()?;
	}

	#[cfg(windows)]
	return retry_replacement(|| replace_atomic(&staged_path, path));

	#[cfg(not(windows))]
	replace_atomic(&staged_path, path)
}

#[cfg(windows)]
fn retry_replacement(mut replace: impl FnMut() -> io::Result<()>) -> io::Result<()> {
	use std::{thread, time::Duration};
	use windows_sys::Win32::Foundation::{
		ERROR_ACCESS_DENIED, ERROR_LOCK_VIOLATION, ERROR_SHARING_VIOLATION,
	};

	const RETRIES: usize = 10;
	const RETRY_DELAY: Duration = Duration::from_millis(25);

	// Another process can briefly open either file without delete sharing.
	// Keep the flushed document and retry only the atomic replacement.
	for _ in 0..RETRIES {
		let Err(error) = replace() else {
			return Ok(());
		};
		let code = error.raw_os_error().map(|code| code as u32);
		if !matches!(
			code,
			Some(ERROR_ACCESS_DENIED | ERROR_LOCK_VIOLATION | ERROR_SHARING_VIOLATION)
		) {
			return Err(error);
		}
		thread::sleep(RETRY_DELAY);
	}
	replace()
}

#[cfg(all(test, windows))]
mod tests {
	use super::{replace_atomic, retry_replacement};
	use crate::documents::publish_bytes;
	use std::os::windows::fs::OpenOptionsExt;
	use std::{fs, path::Path};
	use windows_sys::Win32::Storage::FileSystem::{FILE_SHARE_READ, FILE_SHARE_WRITE};

	const PREVIOUS: &[u8] = b"previous document";
	const UPDATED: &[u8] = b"updated document";

	fn open_without_delete_sharing(path: &Path) -> fs::File {
		fs::OpenOptions::new()
			.read(true)
			.share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
			.open(path)
			.unwrap()
	}

	#[test]
	fn retries_a_replacement_after_delete_sharing_is_released() {
		let root = tempfile::tempdir().unwrap();
		let path = root.path().join("task.json");
		let staged = root.path().join("staged");
		fs::write(&path, PREVIOUS).unwrap();
		fs::write(&staged, UPDATED).unwrap();
		let mut reader = Some(open_without_delete_sharing(&path));

		retry_replacement(|| {
			let result = replace_atomic(&staged, &path);
			if let Some(reader) = reader.take() {
				assert!(
					result.is_err(),
					"the reader must block the first replacement"
				);
				assert_eq!(fs::read(&path).unwrap(), PREVIOUS);
				drop(reader);
			}
			result
		})
		.unwrap();

		assert_eq!(fs::read(&path).unwrap(), UPDATED);
		assert!(!staged.exists());
	}

	#[test]
	fn persistent_sharing_denial_preserves_the_preceding_document() {
		let root = tempfile::tempdir().unwrap();
		let path = root.path().join("task.json");
		publish_bytes(&path, PREVIOUS).unwrap();
		let reader = open_without_delete_sharing(&path);

		let error = publish_bytes(&path, UPDATED).unwrap_err();
		assert_eq!(error.code, workyard_core::ProblemCode::PublicationUncertain);
		assert_eq!(fs::read(&path).unwrap(), PREVIOUS);
		assert_eq!(fs::read_dir(root.path()).unwrap().count(), 1);
		drop(reader);

		publish_bytes(&path, UPDATED).unwrap();
		assert_eq!(fs::read(&path).unwrap(), UPDATED);
	}
}
