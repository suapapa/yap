use crate::error::{recover_mutex, AppError};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

pub const TARGET_SAMPLE_RATE: u32 = 16_000;

/// Normalized float RMS above which a capture chunk counts as real mic input.
/// Matches OpenTypeless `record_input_level` (`level > 0.001`).
pub const AUDIO_ACTIVITY_RMS_THRESHOLD: f32 = 0.001;

#[derive(Debug, Clone)]
pub struct AudioInputDevice {
    pub name: String,
    pub is_default: bool,
}

pub fn list_input_devices() -> Result<Vec<AudioInputDevice>, AppError> {
    let host = cpal::default_host();
    let default_name = host
        .default_input_device()
        .and_then(|d| d.description().ok().map(|desc| desc.name().to_string()));
    let devices = host
        .input_devices()
        .map_err(|e| AppError::Audio(format!("Failed to enumerate audio devices: {e}")))?;

    let mut out = Vec::new();
    for dev in devices {
        if let Ok(desc) = dev.description() {
            let name = desc.name().to_string();
            let is_default = default_name.as_deref() == Some(name.as_str());
            out.push(AudioInputDevice { name, is_default });
        }
    }
    Ok(out)
}

pub struct AudioCaptureHandle {
    stop_flag: Arc<AtomicBool>,
    samples: Arc<Mutex<Vec<i16>>>,
    stop_tx: Option<std::sync::mpsc::Sender<()>>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl AudioCaptureHandle {
    pub fn start(
        device_name: Option<&str>,
        on_chunk: impl Fn(&[i16], f32) + Send + Sync + 'static,
    ) -> Result<Self, AppError> {
        let device_name = device_name.map(str::to_string);
        let stop_flag = Arc::new(AtomicBool::new(false));
        let samples = Arc::new(Mutex::new(Vec::<i16>::new()));
        let stop_clone = Arc::clone(&stop_flag);
        let samples_clone = Arc::clone(&samples);
        let on_chunk = Arc::new(on_chunk);

        let (ready_tx, ready_rx) = std::sync::mpsc::channel::<Result<(), AppError>>();
        let (stop_tx, stop_rx) = std::sync::mpsc::channel::<()>();

        let thread = std::thread::spawn(move || {
            let host = cpal::default_host();
            let device =
                if let Some(target) = device_name.as_deref().filter(|s| !s.trim().is_empty()) {
                    host.input_devices()
                        .ok()
                        .and_then(|mut devs| {
                            devs.find(|d| {
                                d.description()
                                    .ok()
                                    .map(|desc| desc.name().to_string())
                                    .as_deref()
                                    == Some(target)
                            })
                        })
                        .or_else(|| host.default_input_device())
                } else {
                    host.default_input_device()
                };
            let Some(device) = device else {
                let _ = ready_tx.send(Err(AppError::Audio(
                    "No microphone input device found".into(),
                )));
                return;
            };

            let supported = match device.default_input_config() {
                Ok(c) => c,
                Err(e) => {
                    let _ = ready_tx.send(Err(AppError::Audio(format!(
                        "Failed to get default input config: {e}"
                    ))));
                    return;
                }
            };
            let channels = supported.channels() as usize;
            let in_rate = supported.sample_rate();
            let sample_format = supported.sample_format();
            let config: cpal::StreamConfig = supported.into();

            let err_fn = |err| {
                tracing::warn!("Audio input stream error: {err}");
            };

            let process_f32 = move |mono: Vec<f32>| {
                if stop_clone.load(Ordering::Relaxed) || mono.is_empty() {
                    return;
                }
                let resampled = linear_resample(&mono, in_rate, TARGET_SAMPLE_RATE);
                let mut rms_acc = 0.0f64;
                let pcm16: Vec<i16> = resampled
                    .iter()
                    .map(|&s| {
                        let clamped = s.clamp(-1.0, 1.0);
                        rms_acc += f64::from(clamped) * f64::from(clamped);
                        (clamped * 32767.0) as i16
                    })
                    .collect();
                let rms = if pcm16.is_empty() {
                    0.0
                } else {
                    (rms_acc / pcm16.len() as f64).sqrt() as f32
                };
                recover_mutex(&samples_clone, "audio_samples").extend_from_slice(&pcm16);
                on_chunk(&pcm16, rms);
            };

            let stream_res = match sample_format {
                cpal::SampleFormat::F32 => device.build_input_stream(
                    config,
                    move |data: &[f32], _| {
                        let mono = downmix_to_mono_f32(data, channels);
                        process_f32(mono);
                    },
                    err_fn,
                    None,
                ),
                cpal::SampleFormat::I16 => device.build_input_stream(
                    config,
                    move |data: &[i16], _| {
                        let f32s: Vec<f32> = data.iter().map(|&s| f32::from(s) / 32768.0).collect();
                        let mono = downmix_to_mono_f32(&f32s, channels);
                        process_f32(mono);
                    },
                    err_fn,
                    None,
                ),
                cpal::SampleFormat::U16 => device.build_input_stream(
                    config,
                    move |data: &[u16], _| {
                        let f32s: Vec<f32> = data
                            .iter()
                            .map(|&s| (f32::from(s) - 32768.0) / 32768.0)
                            .collect();
                        let mono = downmix_to_mono_f32(&f32s, channels);
                        process_f32(mono);
                    },
                    err_fn,
                    None,
                ),
                other => {
                    let _ = ready_tx.send(Err(AppError::Audio(format!(
                        "Unsupported audio sample format: {other:?}"
                    ))));
                    return;
                }
            };

            let stream = match stream_res {
                Ok(s) => s,
                Err(e) => {
                    let _ = ready_tx.send(Err(AppError::Audio(format!(
                        "Failed to build audio input stream: {e}"
                    ))));
                    return;
                }
            };
            if let Err(e) = stream.play() {
                let _ = ready_tx.send(Err(AppError::Audio(format!(
                    "Failed to start audio stream: {e}"
                ))));
                return;
            }
            let _ = ready_tx.send(Ok(()));
            let _ = stop_rx.recv();
            drop(stream);
        });

        ready_rx
            .recv()
            .map_err(|_| AppError::Audio("Audio capture thread exited".into()))??;

        Ok(Self {
            stop_flag,
            samples,
            stop_tx: Some(stop_tx),
            thread: Some(thread),
        })
    }

    pub fn stop(mut self) -> Vec<i16> {
        self.stop_flag.store(true, Ordering::SeqCst);
        if let Some(tx) = self.stop_tx.take() {
            let _ = tx.send(());
        }
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
        recover_mutex(&self.samples, "audio_samples").clone()
    }
}

fn downmix_to_mono_f32(data: &[f32], channels: usize) -> Vec<f32> {
    if channels <= 1 {
        return data.to_vec();
    }
    data.chunks_exact(channels)
        .map(|frame| frame.iter().sum::<f32>() / channels as f32)
        .collect()
}

fn linear_resample(input: &[f32], in_rate: u32, out_rate: u32) -> Vec<f32> {
    if in_rate == out_rate || input.is_empty() {
        return input.to_vec();
    }
    let ratio = f64::from(in_rate) / f64::from(out_rate);
    let out_len = ((input.len() as f64) / ratio).round() as usize;
    let mut out = Vec::with_capacity(out_len);
    for i in 0..out_len {
        let src_pos = (i as f64) * ratio;
        let idx = src_pos.floor() as usize;
        let frac = (src_pos - idx as f64) as f32;
        let s0 = input.get(idx).copied().unwrap_or(0.0);
        let s1 = input.get(idx + 1).copied().unwrap_or(s0);
        out.push(s0 + (s1 - s0) * frac);
    }
    out
}

/// Encodes mono PCM16 samples as a RIFF/WAVE byte buffer.
pub fn encode_wav_pcm16(samples: &[i16], sample_rate: u32) -> Vec<u8> {
    let data_bytes = (samples.len() * 2) as u32;
    let mut wav = Vec::with_capacity(44 + data_bytes as usize);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    wav.extend_from_slice(b"WAVE");
    wav.extend_from_slice(b"fmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes()); // PCM
    wav.extend_from_slice(&1u16.to_le_bytes()); // mono
    wav.extend_from_slice(&sample_rate.to_le_bytes());
    wav.extend_from_slice(&(sample_rate * 2).to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_bytes.to_le_bytes());
    for &s in samples {
        wav.extend_from_slice(&s.to_le_bytes());
    }
    wav
}

/// Converts PCM16 samples to little-endian raw bytes (no WAV header).
pub fn pcm16_to_le_bytes(samples: &[i16]) -> Vec<u8> {
    let mut out = Vec::with_capacity(samples.len() * 2);
    for &s in samples {
        out.extend_from_slice(&s.to_le_bytes());
    }
    out
}

/// Normalized RMS of mono PCM16 samples in `0.0..=1.0` (invalid → `0.0`).
pub fn pcm16_normalized_rms(samples: &[i16]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let acc: f64 = samples
        .iter()
        .map(|&s| {
            let n = f64::from(s) / 32768.0;
            n * n
        })
        .sum();
    let rms = (acc / samples.len() as f64).sqrt() as f32;
    if rms.is_finite() {
        rms.min(1.0)
    } else {
        0.0
    }
}

/// True when the buffer has no usable mic energy (empty or below activity threshold).
pub fn pcm16_is_silent(samples: &[i16]) -> bool {
    pcm16_normalized_rms(samples) <= AUDIO_ACTIVITY_RMS_THRESHOLD
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encode_wav_pcm16_writes_riff_header_and_payload() {
        let wav = encode_wav_pcm16(&[0, 1, -1], TARGET_SAMPLE_RATE);
        assert_eq!(&wav[..4], b"RIFF");
        assert_eq!(&wav[8..12], b"WAVE");
        assert_eq!(wav.len(), 44 + 6);
    }

    #[test]
    fn pcm16_to_le_bytes_is_little_endian() {
        assert_eq!(pcm16_to_le_bytes(&[0x1234]), vec![0x34, 0x12]);
    }

    #[test]
    fn pcm16_is_silent_rejects_empty_and_near_zero_buffers() {
        assert!(pcm16_is_silent(&[]));
        assert!(pcm16_is_silent(&[0; 1_600]));
        assert!(pcm16_is_silent(&[20; 1_600]));
        // ~0.01 normalized amplitude is clearly above the silence gate.
        assert!(!pcm16_is_silent(&[328; 1_600]));
    }

    #[test]
    fn pcm16_normalized_rms_clamps_invalid_and_full_scale() {
        assert_eq!(pcm16_normalized_rms(&[]), 0.0);
        assert_eq!(pcm16_normalized_rms(&[0, 0, 0]), 0.0);
        let full = pcm16_normalized_rms(&[i16::MAX]);
        assert!(full > 0.9 && full <= 1.0);
    }
}
