mod record;

use crate::record::start_transcription;

fn main() {
    let path_to_model = "/Users/cakeal/Downloads/ggml-base.en.bin";

    start_transcription(path_to_model).unwrap();
}
