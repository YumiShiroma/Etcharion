#![no_main]
//! A Gerber file is untrusted input: parsing it must return a result, never
//! panic, abort, or hang.

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let _ = etcharion_gerber::parse("fuzz.gbr", data);
});
