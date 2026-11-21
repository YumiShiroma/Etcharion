#![no_main]
//! A `.etchio` project archive is untrusted input. The reader takes a path, so
//! the target writes the bytes to one file per process and reads it; the name
//! is fixed per process so a long campaign cannot fill the disk.

use std::path::PathBuf;

use libfuzzer_sys::fuzz_target;

fn scratch() -> PathBuf {
    std::env::temp_dir().join(format!(
        "etcharion-fuzz-project-{}.etchio",
        std::process::id()
    ))
}

fuzz_target!(|data: &[u8]| {
    let path = scratch();
    if std::fs::write(&path, data).is_ok() {
        let _ = etcharion_project::read(&path);
    }
    let _ = std::fs::remove_file(&path);
});
