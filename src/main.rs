mod record;

use crate::record::start_transcription;

fn main() {
    unsafe {
        whisper_rs::set_log_callback(
            Some(empty_log_callback),
            std::ptr::null_mut(),
        );
    }

    let path_to_model = "/Users/cakeal/Downloads/ggml-base.en.bin";
    start_transcription(path_to_model).unwrap();
}

extern "C" fn empty_log_callback(
    _level: ::std::os::raw::c_uint,
    _text: *const ::std::os::raw::c_char,
    _user_data: *mut ::std::os::raw::c_void,
) {}