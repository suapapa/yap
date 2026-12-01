pub fn waveform_level(rms: f32) -> f32 {
    if !rms.is_finite() || rms <= 0.0 {
        return 0.0;
    }
    let decibels = 20.0 * rms.log10();
    ((decibels + 60.0) / 48.0).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clamps_silence_and_loud_rms() {
        assert_eq!(waveform_level(0.0), 0.0);
        assert_eq!(waveform_level(-1.0), 0.0);
        assert_eq!(waveform_level(f32::NAN), 0.0);
        assert_eq!(waveform_level(1.0), 1.0);
        let mid = waveform_level(0.05);
        assert!(mid > 0.5 && mid < 1.0);
    }
}
