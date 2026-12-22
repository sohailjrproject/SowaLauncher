//! Procedural sound effects: tiny WAV files generated in code at startup.
//! No audio assets needed. If loading fails (no audio device etc.),
//! every sound is None and playback is silent — the game never breaks.

use macroquad::audio::{load_sound_from_bytes, play_sound_once, Sound};

const SAMPLE_RATE: u32 = 22050;

/// One note: (start_freq_hz, end_freq_hz, seconds). Frequency glides linearly.
type Note = (f32, f32, f32);

/// Render notes as a 16-bit mono WAV with a soft decay envelope.
pub fn wav_bytes(notes: &[Note]) -> Vec<u8> {
    let mut samples: Vec<i16> = Vec::new();
    for &(f0, f1, secs) in notes {
        let n = (secs * SAMPLE_RATE as f32) as usize;
        let mut phase = 0.0f32;
        for i in 0..n {
            let t = i as f32 / n.max(1) as f32;
            let freq = f0 + (f1 - f0) * t;
            phase += freq / SAMPLE_RATE as f32;
            let env = (1.0 - t).powf(0.7);
            // Sine + a little harmonic for a less sterile tone.
            let v = (phase * std::f32::consts::TAU).sin() * 0.8
                + (phase * 2.0 * std::f32::consts::TAU).sin() * 0.2;
            samples.push((v * env * 0.55 * i16::MAX as f32) as i16);
        }
    }
    let data_len = (samples.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + data_len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes()); // fmt chunk size
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
    out.extend_from_slice(&(SAMPLE_RATE * 2).to_le_bytes()); // byte rate
    out.extend_from_slice(&2u16.to_le_bytes()); // block align
    out.extend_from_slice(&16u16.to_le_bytes()); // bits per sample
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for s in samples {
        out.extend_from_slice(&s.to_le_bytes());
    }
    out
}

pub fn jump_wav() -> Vec<u8> {
    wav_bytes(&[(320.0, 720.0, 0.16)])
}
pub fn coin_wav() -> Vec<u8> {
    wav_bytes(&[(988.0, 988.0, 0.07), (1319.0, 1319.0, 0.18)])
}
pub fn bounce_wav() -> Vec<u8> {
    wav_bytes(&[(180.0, 640.0, 0.22)])
}
pub fn win_wav() -> Vec<u8> {
    wav_bytes(&[
        (523.0, 523.0, 0.13),
        (659.0, 659.0, 0.13),
        (784.0, 784.0, 0.13),
        (1047.0, 1047.0, 0.34),
    ])
}
pub fn click_wav() -> Vec<u8> {
    wav_bytes(&[(740.0, 520.0, 0.05)])
}
pub fn checkpoint_wav() -> Vec<u8> {
    wav_bytes(&[(659.0, 659.0, 0.09), (880.0, 880.0, 0.16)])
}
pub fn speed_wav() -> Vec<u8> {
    wav_bytes(&[(440.0, 1180.0, 0.18)])
}
pub fn death_wav() -> Vec<u8> {
    wav_bytes(&[(420.0, 90.0, 0.3)])
}

/// All game sounds, loaded once at startup. Any that fail to load stay
/// None and simply don't play.
pub struct Sounds {
    jump: Option<Sound>,
    coin: Option<Sound>,
    bounce: Option<Sound>,
    win: Option<Sound>,
    click: Option<Sound>,
    checkpoint: Option<Sound>,
    speed: Option<Sound>,
    death: Option<Sound>,
}

impl Sounds {
    pub async fn load() -> Sounds {
        async fn one(bytes: Vec<u8>) -> Option<Sound> {
            load_sound_from_bytes(&bytes).await.ok()
        }
        Sounds {
            jump: one(jump_wav()).await,
            coin: one(coin_wav()).await,
            bounce: one(bounce_wav()).await,
            win: one(win_wav()).await,
            click: one(click_wav()).await,
            checkpoint: one(checkpoint_wav()).await,
            speed: one(speed_wav()).await,
            death: one(death_wav()).await,
        }
    }
    fn play(s: &Option<Sound>) {
        if let Some(s) = s {
            play_sound_once(s);
        }
    }
    pub fn jump(&self) {
        Self::play(&self.jump);
    }
    pub fn coin(&self) {
        Self::play(&self.coin);
    }
    pub fn bounce(&self) {
        Self::play(&self.bounce);
    }
    pub fn win(&self) {
        Self::play(&self.win);
    }
    pub fn click(&self) {
        Self::play(&self.click);
    }
    pub fn checkpoint(&self) {
        Self::play(&self.checkpoint);
    }
    pub fn speed(&self) {
        Self::play(&self.speed);
    }
    pub fn death(&self) {
        Self::play(&self.death);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wav_header_and_size() {
        let w = coin_wav();
        assert_eq!(&w[0..4], b"RIFF");
        assert_eq!(&w[8..12], b"WAVE");
        assert_eq!(&w[36..40], b"data");
        // 0.25s at 22050 Hz, 16-bit mono = 11025 data bytes (+- rounding)
        let data_len = u32::from_le_bytes([w[40], w[41], w[42], w[43]]) as usize;
        assert_eq!(w.len(), 44 + data_len);
        assert!(data_len > 9000 && data_len < 13000, "data_len {data_len}");
        for wav in [jump_wav(), bounce_wav(), win_wav(), click_wav()] {
            assert_eq!(&wav[0..4], b"RIFF");
            assert!(wav.len() > 1000);
        }
    }
}
