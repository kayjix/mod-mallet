#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    mallet_fuzz::readers::steam_stats(data);
});
