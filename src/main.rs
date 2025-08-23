mod record;

use std::fs::File;
use std::io::Read;
use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};

fn main() {
    let path_to_model = "/Users/cakeal/Downloads/ggml-base.en.bin";

    // load a content and model
    let ctx = WhisperContext::new_with_params(
        path_to_model,
        WhisperContextParameters::default()
    ).expect("failed to load model");

    // create a params object
    let params = FullParams::new(
        SamplingStrategy::BeamSearch {
            beam_size: 5,
            patience: -1.0,
        }
    );

    let mut audio_file = File::open("/Users/cakeal/Downloads/output.f32").expect("cannot open the audio file.");
    let mut buf = Vec::new();
    audio_file.read_to_end(&mut buf).expect("read audio failed");

    let audio_data: Vec<f32> = buf.chunks_exact(4)
        .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        .collect();

    // run the model
    let mut state = ctx.create_state().expect("failed to create state");
    state.full(params, &audio_data[..])
        .expect("failed to run model");

    // fetch the results
    for segment in state.as_iter() {
        println!(
            "[{} - {}]: {}",
            // note start and end timestamps are in centiseconds
            // (10s of milliseconds)
            segment.start_timestamp(),
            segment.end_timestamp(),
            // the Display impl for WhisperSegment will replace invalid UTF-8 with the Unicode replacement character
            segment
        );
    }
}
