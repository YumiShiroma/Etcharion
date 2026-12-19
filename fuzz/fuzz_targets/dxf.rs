#![no_main]
//! A DXF drawing is untrusted input: reading it must return a result or skip
//! a malformed entity, never panic, abort, or hang.

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let text = String::from_utf8_lossy(data);
    let _ = etcharion_dxf::read_dxf(&text);
});
