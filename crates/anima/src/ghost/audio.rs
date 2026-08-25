use synapse::AudioFrame;

pub(super) fn to_wav(frame: AudioFrame) -> Vec<u8> {
    let mut bytes = std::io::Cursor::new(Vec::new());
    let spec = hound::WavSpec {
        channels: frame.channels,
        sample_rate: frame.sample_rate,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut writer = hound::WavWriter::new(&mut bytes, spec).expect("Failed to create WAV");
    for sample in frame.samples {
        let sample = (sample.clamp(-1.0, 1.0) * i16::MAX as f32) as i16;
        writer
            .write_sample(sample)
            .expect("Failed to write WAV sample");
    }
    writer.finalize().expect("Failed to finalize WAV");
    bytes.into_inner()
}

#[cfg(test)]
mod tests {
    use super::to_wav;
    use synapse::AudioFrame;

    #[test]
    fn audio_frame_is_encoded_as_wav() {
        let wav = to_wav(AudioFrame {
            sample_rate: 16_000,
            channels: 1,
            samples: vec![0.0, 1.0, -1.0],
        });

        assert_eq!(&wav[..4], b"RIFF");
        assert_eq!(&wav[8..12], b"WAVE");
    }
}
