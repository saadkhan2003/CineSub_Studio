use anyhow::{Context, Result, bail};
use std::path::{Path, PathBuf};
use std::process::Command;

/// Extracts 16 kHz mono 16-bit PCM WAV from any video/audio file using FFmpeg.
pub fn extract_audio_to_f32(
    input: &Path,
    start_sec: Option<f64>,
    duration_sec: Option<f64>,
    dialogue_filter: bool,
) -> Result<(Vec<f32>, f64)> {
    if !input.exists() {
        bail!("Input file not found: {}", input.display());
    }

    let tmp_wav = make_temp_wav_path(input, "16k");

    let mut cmd = Command::new(crate::downloads::resolve_ffmpeg_bin());
    cmd.arg("-hide_banner")
        .arg("-loglevel")
        .arg("error")
        .arg("-threads")
        .arg("2")
        .arg("-y");

    if let Some(start) = start_sec {
        cmd.arg("-ss").arg(format!("{start:.3}"));
    }

    cmd.arg("-i").arg(input);

    if let Some(dur) = duration_sec {
        cmd.arg("-t").arg(format!("{dur:.3}"));
    }

    if dialogue_filter {
        cmd.arg("-af")
            .arg("highpass=f=85,lowpass=f=7500,dynaudnorm=f=150:g=15:p=0.9");
    }

    cmd.arg("-vn")
        .arg("-ac")
        .arg("1")
        .arg("-ar")
        .arg("16000")
        .arg("-c:a")
        .arg("pcm_s16le")
        .arg(&tmp_wav);

    let status = cmd
        .status()
        .context("Failed to execute `ffmpeg`. Make sure FFmpeg is installed and in PATH.")?;

    if !status.success() {
        let _ = std::fs::remove_file(&tmp_wav);
        bail!("FFmpeg failed to extract audio from {}", input.display());
    }

    let samples = read_mono_wav_as_f32(&tmp_wav, 16_000);
    let _ = std::fs::remove_file(&tmp_wav);

    let samples = samples?;
    let duration = samples.len() as f64 / 16_000.0;
    Ok((samples, duration))
}

/// Extracts 44.1 kHz stereo f32 audio (L, R) required by MDX-Net (`Kim_Vocal_2.onnx`).
pub fn extract_stereo_44k(
    input: &Path,
    start_sec: Option<f64>,
    duration_sec: Option<f64>,
) -> Result<(Vec<f32>, Vec<f32>, f64)> {
    if !input.exists() {
        bail!("Input file not found: {}", input.display());
    }

    let tmp_wav = make_temp_wav_path(input, "44k_stereo");

    let mut cmd = Command::new(crate::downloads::resolve_ffmpeg_bin());
    cmd.arg("-hide_banner")
        .arg("-loglevel")
        .arg("error")
        .arg("-threads")
        .arg("2")
        .arg("-y");

    if let Some(start) = start_sec {
        cmd.arg("-ss").arg(format!("{start:.3}"));
    }

    cmd.arg("-i").arg(input);

    if let Some(dur) = duration_sec {
        cmd.arg("-t").arg(format!("{dur:.3}"));
    }

    cmd.arg("-vn")
        .arg("-ac")
        .arg("2")
        .arg("-ar")
        .arg("44100")
        .arg("-c:a")
        .arg("pcm_s16le")
        .arg(&tmp_wav);

    let status = cmd
        .status()
        .context("Failed to execute `ffmpeg` for 44.1 kHz stereo extraction.")?;

    if !status.success() {
        let _ = std::fs::remove_file(&tmp_wav);
        bail!("FFmpeg failed to extract 44.1 kHz stereo from {}", input.display());
    }

    let res = read_stereo_wav_as_f32(&tmp_wav, 44_100);
    let _ = std::fs::remove_file(&tmp_wav);
    let (left, right) = res?;
    let duration = left.len() as f64 / 44_100.0;
    Ok((left, right, duration))
}

/// Anti-aliased downsampling from 44.1 kHz mono f32 to 16 kHz mono f32 via FFmpeg,
/// with EBU broadcast loudness leveling so quiet vocals transcribe cleanly without
/// amplifying silent gaps.
pub fn resample_mono_44k_to_16k(samples_44k: &[f32], normalize_vocals: bool) -> Result<Vec<f32>> {
    let pid = std::process::id();
    let in_wav = std::env::temp_dir().join(format!("cinesub_vocals_44k_{pid}.wav"));
    let out_wav = std::env::temp_dir().join(format!("cinesub_vocals_16k_{pid}.wav"));

    write_mono_wav(&in_wav, samples_44k, 44_100)?;

    let mut cmd = Command::new(crate::downloads::resolve_ffmpeg_bin());
    cmd.arg("-hide_banner")
        .arg("-loglevel")
        .arg("error")
        .arg("-threads")
        .arg("2")
        .arg("-y")
        .arg("-i")
        .arg(&in_wav);

    if normalize_vocals {
        cmd.arg("-af")
            .arg("highpass=f=75,loudnorm=I=-16:TP=-1.5:LRA=11");
    }

    cmd.arg("-ac")
        .arg("1")
        .arg("-ar")
        .arg("16000")
        .arg("-c:a")
        .arg("pcm_s16le")
        .arg(&out_wav);

    let status = cmd
        .status()
        .context("Failed to execute `ffmpeg` to resample separated vocals to 16 kHz")?;

    let _ = std::fs::remove_file(&in_wav);
    if !status.success() {
        let _ = std::fs::remove_file(&out_wav);
        bail!("FFmpeg failed to resample vocals to 16 kHz");
    }

    let samples_16k = read_mono_wav_as_f32(&out_wav, 16_000);
    let _ = std::fs::remove_file(&out_wav);
    samples_16k
}

pub fn write_mono_wav(path: &Path, samples: &[f32], sample_rate: u32) -> Result<()> {
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut writer = hound::WavWriter::create(path, spec)
        .with_context(|| format!("Failed to create WAV: {}", path.display()))?;
    for &s in samples {
        let clamped = (s.clamp(-1.0, 1.0) * 32767.0) as i16;
        writer.write_sample(clamped)?;
    }
    writer.finalize()?;
    Ok(())
}

fn read_mono_wav_as_f32(path: &Path, expected_sr: u32) -> Result<Vec<f32>> {
    let mut reader =
        hound::WavReader::open(path).with_context(|| format!("Failed to open {}", path.display()))?;
    let spec = reader.spec();

    if spec.sample_rate != expected_sr || spec.channels != 1 {
        bail!(
            "Expected {} Hz mono WAV, got {} Hz / {} ch",
            expected_sr,
            spec.sample_rate,
            spec.channels
        );
    }

    let mut out = Vec::with_capacity(reader.len() as usize);
    for sample in reader.samples::<i16>() {
        let s = sample.context("Failed to decode WAV sample")?;
        out.push(f32::from(s) / 32768.0);
    }
    Ok(out)
}

fn read_stereo_wav_as_f32(path: &Path, expected_sr: u32) -> Result<(Vec<f32>, Vec<f32>)> {
    let mut reader =
        hound::WavReader::open(path).with_context(|| format!("Failed to open {}", path.display()))?;
    let spec = reader.spec();

    if spec.sample_rate != expected_sr || spec.channels != 2 {
        bail!(
            "Expected {} Hz stereo WAV, got {} Hz / {} ch",
            expected_sr,
            spec.sample_rate,
            spec.channels
        );
    }

    let frames = (reader.len() as usize) / 2;
    let mut left = Vec::with_capacity(frames);
    let mut right = Vec::with_capacity(frames);

    let mut iter = reader.samples::<i16>();
    while let (Some(l), Some(r)) = (iter.next(), iter.next()) {
        left.push(f32::from(l.context("Failed to decode L sample")?) / 32768.0);
        right.push(f32::from(r.context("Failed to decode R sample")?) / 32768.0);
    }
    Ok((left, right))
}

fn make_temp_wav_path(input: &Path, tag: &str) -> PathBuf {
    let pid = std::process::id();
    let stem = input
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("audio");
    std::env::temp_dir().join(format!("cinesub_studio_{pid}_{tag}_{stem}.wav"))
}
