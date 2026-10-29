#![no_main]
//! An Excellon file is untrusted input: parsing it must return a result, never
//! panic, abort, or hang.

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let _ = etcharion_excellon::parse("fuzz.drl", data);
});
