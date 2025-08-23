use std::thread::sleep;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::sync::{Arc, Mutex};

pub fn start_record() {
    let host = cpal::default_host();
    // let devices = host.input_devices();
    // if let Ok(devices) = devices {
    //     for device in devices {
    //         println!("{:?}", device.name().unwrap_or("Unknown Device".into()));
    //     }
    // }
    let target_name = "Quark2";
    let device = host.input_devices()
        .unwrap()
        .find(|d| d.name().map_or(false, |n| n.contains(target_name)))
        .expect("Target input device not found");
    let mut support_configs_range = device
        .supported_input_configs()
        .expect("error while querying configs");
    let support_config = support_configs_range
        .next()
        .expect("no supported config?!")
        .with_max_sample_rate();
    println!("{:?}", device.name().unwrap_or("Unknown Device".into()));

    // WAV 写入器
    let spec = hound::WavSpec {
        channels: support_config.channels(),
        sample_rate: support_config.sample_rate().0,
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    };
    let writer = Arc::new(Mutex::new(
        hound::WavWriter::create("output.wav", spec).expect("hound write error"),
    ));

    // 录制流
    let writer_clone = writer.clone();
    let stream = device
        .build_input_stream(
            &support_config.config(),
            move |data: &[f32], _: &cpal::InputCallbackInfo| {
                for &sample in data {
                    writer_clone.lock().unwrap().write_sample(sample).ok();
                }
            },
            move |err| {
                eprintln!("an error occurred on stream: {}", err);
            },
            None,
        )
        .expect("create stream error");

    stream.play().expect("play stream error");
    sleep(std::time::Duration::from_secs(5));

    drop(stream); // 停止流，确保所有数据写入

    // 获取并 finalize writer
    if let Ok(writer) = Arc::try_unwrap(writer) {
        let writer = writer.into_inner().expect("Mutex poisoned");
        writer.finalize().expect("finalize error");
    } else {
        panic!("无法获取 WavWriter 所有权");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_start_record() {
        start_record();
    }
}
