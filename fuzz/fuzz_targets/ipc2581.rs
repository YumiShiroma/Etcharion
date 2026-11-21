#![no_main]
//! An IPC-2581 document is untrusted input: parsing it must return a result,
//! never panic, abort, or hang.

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let text = String::from_utf8_lossy(data);
    let _ = etcharion_ipc2581::parse(&text);
});
