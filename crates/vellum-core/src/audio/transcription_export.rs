use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::AtomicBool;

use anyhow::{Context, Result, ensure};

use crate::separate::VocalSeparator;

use super::VOCAL_LEVEL_FILTER;

/// Writes full-length isolated vocals as a 16 kHz mono FLAC without running Whisper.
/// The caller owns the output path and can publish it after this function succeeds.
pub fn export_transcription_audio(
    input: &Path,
    output: &Path,
    vocal_model: &Path,
    cancel: &AtomicBool,
    on_progress: impl FnMut(f64),
) -> Result<()> {
    crate::check_transcription_cancelled(Some(cancel))?;
    ensure!(
        vocal_model.is_file(),
        "Vocal isolation model is unavailable."
    );
    let ffmpeg = crate::downloads::resolve_ffmpeg_bin();
    let mut decoder = Ffmpeg(
        Command::new(&ffmpeg)
            .args(["-nostdin", "-loglevel", "error", "-i"])
            .arg(input)
            .args([
                "-map",
                "0:a:0",
                "-af",
                "aresample=44100:async=1:first_pts=0",
                "-ac",
                "2",
                "-f",
                "s16le",
                "pipe:1",
            ])
            .stdout(Stdio::piped())
            .spawn()
            .context("Could not open audio with FFmpeg")?,
    );
    let mut encoder = Ffmpeg(
        Command::new(ffmpeg)
            .args([
                "-nostdin",
                "-loglevel",
                "error",
                "-n",
                "-f",
                "s16le",
                "-ar",
                "44100",
                "-ac",
                "1",
                "-i",
                "pipe:0",
                "-af",
                VOCAL_LEVEL_FILTER,
                "-ar",
                "16000",
                "-sample_fmt",
                "s16",
                "-c:a",
                "flac",
                "-f",
                "flac",
            ])
            .arg(output)
            .stdin(Stdio::piped())
            .spawn()
            .context("Could not start the FLAC encoder")?,
    );
    let input = decoder.0.stdout.take().expect("decoder stdout is piped");
    let output = encoder.0.stdin.take().expect("encoder stdin is piped");
    let samples =
        VocalSeparator::new(vocal_model).stream_mono_s16(input, output, cancel, on_progress)?;

    decoder.finish("Could not decode the source audio")?;
    ensure!(samples != 0, "The source has no audio samples.");
    encoder.finish("Could not write the transcription audio")?;
    crate::check_transcription_cancelled(Some(cancel))
}

/// Reaps FFmpeg if decoding, separation, encoding, or cancellation ends the job early.
struct Ffmpeg(Child);

impl Ffmpeg {
    fn finish(&mut self, error: &str) -> Result<()> {
        let status = self.0.wait().context("Could not wait for FFmpeg")?;
        ensure!(status.success(), "{error} ({status}).");
        Ok(())
    }
}

impl Drop for Ffmpeg {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
