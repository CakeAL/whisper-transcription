use anyhow::Result;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::sync::{Arc, Mutex};
use std::thread;
use std::thread::sleep;
use std::time::{Duration, Instant};
use whisper_rs::{
    FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters,
};

struct AudioBuffer {
    data: Vec<f32>,
    sample_rate: u32,
    last_processing_time: Instant,
}

impl AudioBuffer {
    fn new(sample_rate: u32) -> Self {
        Self {
            data: Vec::new(),
            sample_rate,
            last_processing_time: Instant::now(),
        }
    }

    fn append(&mut self, new_data: &[f32]) {
        self.data.extend_from_slice(new_data);
    }

    fn clear(&mut self) {
        self.data.clear();
        self.last_processing_time = Instant::now();
    }

    fn duration_seconds(&self) -> f32 {
        self.data.len() as f32 / self.sample_rate as f32
    }

    fn should_process(&self, silence_timeout: Duration, min_duration: f32) -> bool {
        let silence_duration = Instant::now().duration_since(self.last_processing_time);
        silence_duration >= silence_timeout && self.duration_seconds() >= min_duration
    }
}

pub fn start_transcription(model_path: &str) -> Result<()> {
    // load a content and model
    let ctx = Arc::new(WhisperContext::new_with_params(
        model_path,
        WhisperContextParameters::default(),
    )?);
    // create a params object
    let params = FullParams::new(SamplingStrategy::BeamSearch {
        beam_size: 5,
        patience: -1.0,
    });

    // 音频
    let host = cpal::default_host();
    // let devices = host.input_devices();
    // if let Ok(devices) = devices {
    //     for device in devices {
    //         println!("{:?}", device.name().unwrap_or("Unknown Device".into()));
    //     }
    // }
    let target_name = "Quark2";
    let device = host
        .input_devices()
        .unwrap()
        .find(|d| d.name().map_or(false, |n| n.contains(target_name)))
        .ok_or(anyhow::anyhow!("No device found"))?;
    let support_config = device
        .supported_input_configs()?
        .next()
        .ok_or(anyhow::anyhow!("no supported config?!"))?
        .with_max_sample_rate();
    let sample_rate = support_config.sample_rate().0;
    let channels = support_config.channels();
    let target_sample_rate = 16000;

    println!(
        "Recording via: {}\nSample Rate: {}\nChannels: {}",
        device.name()?,
        sample_rate,
        channels
    );

    // 共享音频缓冲区
    let audio_buffer = Arc::new(Mutex::new(AudioBuffer::new(sample_rate)));
    let audio_buffer_clone = audio_buffer.clone();
    let ctx_clone = ctx.clone();

    // // WAV 写入器
    // let spec = hound::WavSpec {
    //     channels: support_config.channels(),
    //     sample_rate: support_config.sample_rate().0,
    //     bits_per_sample: 32,
    //     sample_format: hound::SampleFormat::Float,
    // };
    // let writer = Arc::new(Mutex::new(hound::WavWriter::create("output.wav", spec)?));
    //
    // // 录制流
    // let writer_clone = writer.clone();
    // 录音回调
    let stream = device.build_input_stream(
        &support_config.config(),
        move |data: &[f32], _: &cpal::InputCallbackInfo| {
            // for &sample in data {
            //     writer_clone.lock().unwrap().write_sample(sample).ok();
            // }
            // 1. 先转换声道（如果需要）
            let mono_data = convert_to_mono(data, channels);

            // 2. 再重采样到16kHz（如果需要）
            let final_data = if sample_rate != target_sample_rate {
                resample_audio(&mono_data, sample_rate, target_sample_rate)
            } else {
                mono_data
            };
            let mut buffer = audio_buffer_clone.lock().unwrap();
            buffer.append(&final_data);
        },
        move |err| {
            eprintln!("an error occurred on stream: {}", err);
        },
        None,
    )?;

    stream.play()?;

    // 处理线程
    let processing_thread = thread::spawn(move || {
        let silence_timeout = Duration::from_secs(2); // 2秒视为语句结束
        let min_audio_duration = 1.0; // 最少1s音频才处理

        loop {
            sleep(Duration::from_millis(250)); // 每250ms检查一次

            let should_process = {
                let buffer = audio_buffer.lock().unwrap();
                buffer.should_process(silence_timeout, min_audio_duration)
            };
            if should_process {
                let audio_data = {
                    let mut buffer = audio_buffer.lock().unwrap();
                    let data = buffer.data.clone();
                    buffer.clear();
                    data
                };

                if !audio_data.is_empty() {
                    process_audio_with_whisper(&ctx_clone, params.clone(), &audio_data);
                }
            }
        }
    });

    println!("Recording started. Press Ctrl+C to stop.");
    // 主线程等待
    processing_thread.join().unwrap();
    // sleep(std::time::Duration::from_secs(5));

    drop(stream); // 停止流，确保所有数据写入

    // // 获取并 finalize writer
    // if let Ok(writer) = Arc::try_unwrap(writer) {
    //     let writer = writer.into_inner().expect("Mutex poisoned");
    //     writer.finalize().expect("finalize error");
    // } else {
    //     panic!("无法获取 WavWriter 所有权");
    // };
    Ok(())
}

fn process_audio_with_whisper(ctx: &WhisperContext, params: FullParams, audio_data: &[f32]) {
    let mut state = match ctx.create_state() {
        Ok(state) => state,
        Err(err) => {
            eprintln!("Error creating state: {}", err);
            return;
        }
    };

    if let Err(e) = state.full(params, audio_data) {
        eprintln!("Whisper processing failed: {}", e);
        return;
    }

    // 获取并显示结果
    for segment in state.as_iter() {
        println!("{}", segment)
    }
    println!();
}

// 简单的重采样函数
fn resample_audio(audio: &[f32], from_rate: u32, to_rate: u32) -> Vec<f32> {
    if from_rate == to_rate {
        return audio.to_vec();
    }

    let ratio = from_rate as f32 / to_rate as f32;
    let new_len = (audio.len() as f32 / ratio) as usize;
    let mut resampled = Vec::with_capacity(new_len);

    for i in 0..new_len {
        let pos = (i as f32 * ratio) as usize;
        if pos < audio.len() {
            resampled.push(audio[pos]);
        }
    }

    resampled
}

// 立体声转单声道
fn convert_to_mono(data: &[f32], num_channels: u16) -> Vec<f32> {
    if num_channels == 1 {
        return data.to_vec();
    }

    data.chunks(num_channels as usize)
        .map(|chunk| chunk.iter().sum::<f32>() / num_channels as f32)
        .collect()
}
