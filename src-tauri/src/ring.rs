//! Incoming-call ringtone, played with rodio on its own thread (WASAPI output devices through cpal).
//! The waiting beep stays a PJSIP tone in the call device (vox.c).
use crate::store::{volume_level, Settings, MAX_RING_VOLUME};
use rodio::buffer::SamplesBuffer;
use rodio::cpal::traits::{DeviceTrait, HostTrait};
use rodio::{Decoder, DeviceSinkBuilder, MixerDeviceSink, Source};
use std::io::Cursor;
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Default ringtone, used when no custom file is set or when it cannot be played.
const DEFAULT_TONE: &[u8] = include_bytes!("../sounds/ring.mp3");
/// Ringtones are read whole into memory.
const MAX_FILE: u64 = 20 * 1024 * 1024;
const TEST_LENGTH: Duration = Duration::from_secs(5);
/// Longer files are cut: a ringtone loops anyway, and this bounds the decoded memory (~20 MB at 48 kHz stereo).
const MAX_SECONDS: usize = 60;
pub const UNREADABLE: &str = "Sonnerie personnalisée illisible, sonnerie par défaut utilisée.";

/// What to play and where, resolved on the ring thread (file read and device lookup can take time).
struct Ring {
    ringtone: Option<String>,
    device: Option<String>,
    /// Some(call playback device, PJSIP name, None = Windows default) when the call device rings too.
    headset: Option<Option<String>>,
    /// Gains of the ring output and of the headset (1.0 = file as is).
    volume: f32,
    headset_volume: f32,
}

enum Cmd {
    /// Loops until `Stop`, or for the given time (test).
    Play(Ring, Option<Duration>),
    Stop,
    /// Stops a test only, never a real ring.
    StopTest,
}

pub struct Ringer(Sender<Cmd>);

impl Ringer {
    /// `report` gets the error to show after each play (None when the chosen ringtone played).
    pub fn start(report: impl Fn(Option<String>) + Send + 'static) -> Ringer {
        let (tx, rx) = channel();
        if let Err(e) = std::thread::Builder::new().name("ring".into()).spawn(move || run(rx, report)) {
            eprintln!("ring: thread failed to start: {e}");
        }
        Ringer(tx)
    }

    pub fn ring(&self, s: &Settings) {
        let headset = s.ring_on_headset.then(|| s.playback.clone());
        self.send(Cmd::Play(ring(s, headset), None));
    }

    /// Plays the ringtone for a few seconds on the ring output only; ignored while a call rings.
    pub fn test(&self, s: &Settings) {
        self.send(Cmd::Play(ring(s, None), Some(TEST_LENGTH)));
    }

    pub fn stop(&self) {
        self.send(Cmd::Stop);
    }

    pub fn stop_test(&self) {
        self.send(Cmd::StopTest);
    }

    fn send(&self, cmd: Cmd) {
        let _ = self.0.send(cmd);
    }
}

fn ring(s: &Settings, headset: Option<Option<String>>) -> Ring {
    Ring {
        ringtone: s.ringtone.clone(),
        device: s.ring_device.clone(),
        headset,
        volume: volume_level(s.ring_volume, MAX_RING_VOLUME),
        headset_volume: volume_level(s.headset_ring_volume, MAX_RING_VOLUME),
    }
}

fn run(rx: Receiver<Cmd>, report: impl Fn(Option<String>)) {
    // Dropping a sink closes its stream: stopping is immediate.
    let mut sinks: Vec<MixerDeviceSink> = Vec::new();
    let mut until: Option<Instant> = None;
    loop {
        let cmd = match until {
            Some(t) => match rx.recv_timeout(t.saturating_duration_since(Instant::now())) {
                Ok(cmd) => cmd,
                Err(RecvTimeoutError::Timeout) => Cmd::Stop,
                Err(RecvTimeoutError::Disconnected) => return,
            },
            None => match rx.recv() {
                Ok(cmd) => cmd,
                Err(_) => return,
            },
        };
        match cmd {
            Cmd::StopTest if until.is_none() => {}
            Cmd::Stop | Cmd::StopTest => {
                sinks.clear();
                until = None;
            }
            // A test never cuts a real ring.
            Cmd::Play(_, Some(_)) if !sinks.is_empty() && until.is_none() => {}
            Cmd::Play(ring, limit) => {
                sinks.clear();
                let (tone, error) = load_tone(ring.ringtone.as_deref());
                report(error);
                sinks = open_sinks(&ring, &tone);
                until = limit.map(|d| Instant::now() + d);
            }
        }
    }
}

/// Output devices by their full WASAPI name ("Haut-parleurs (Realtek(R) Audio)").
fn outputs() -> (Vec<(String, rodio::Device)>, Option<String>) {
    let host = rodio::cpal::default_host();
    let name = |d: &rodio::Device| d.description().ok().map(|d| d.name().to_string());
    let devices = host.output_devices().map(|ds| ds.filter_map(|d| Some((name(&d)?, d))).collect()).unwrap_or_default();
    (devices, host.default_output_device().as_ref().and_then(name))
}

/// Names for the "Sortie de la sonnerie" list.
pub fn output_names() -> Vec<String> {
    outputs().0.into_iter().map(|(n, _)| n).collect()
}

fn open_sinks(ring: &Ring, tone: &Arc<[u8]>) -> Vec<MixerDeviceSink> {
    let Some(samples) = decode(tone) else { return Vec::new() };
    let (devices, default) = outputs();
    let names: Vec<String> = devices.iter().map(|(n, _)| n.clone()).collect();
    let headset = ring.headset.as_ref().map(|h| h.as_deref());
    targets(&names, default.as_deref(), (ring.device.as_deref(), ring.volume), headset.map(|h| (h, ring.headset_volume)))
        .into_iter()
        .filter_map(|(name, volume)| {
            let device = devices.iter().find(|(n, _)| *n == name)?.1.clone();
            let mut sink = DeviceSinkBuilder::from_device(device).and_then(|b| b.open_sink_or_fallback()).map_err(|e| eprintln!("ring: cannot open {name}: {e}")).ok()?;
            sink.log_on_drop(false);
            sink.mixer().add(samples.clone().repeat_infinite().amplify(volume));
            Some(sink)
        })
        .collect()
}

/// Devices to ring on with their gain, without duplicates: the ring output (`ring`, the default output when None or
/// unplugged), then the call playback device when `headset` is Some (PJSIP name, None = default output), skipped when it
/// cannot be found. A device that is both plays once, at the ring output gain.
fn targets(outputs: &[String], default: Option<&str>, ring: (Option<&str>, f32), headset: Option<(Option<&str>, f32)>) -> Vec<(String, f32)> {
    let ring = ring.0.filter(|r| outputs.iter().any(|o| o == r)).or(default).map(|d| (d, ring.1));
    let headset = headset.and_then(|(h, v)| {
        match h {
            None => default,
            Some(pjsip) => pjsip_match(outputs, pjsip),
        }
        .map(|d| (d, v))
    });
    let mut out: Vec<(String, f32)> = ring.into_iter().chain(headset).map(|(d, v)| (d.to_string(), v)).collect();
    out.dedup_by(|b, a| a.0 == b.0);
    out
}

/// The WASAPI name of a PJSIP device: WMME truncates names to 31 characters, so a prefix match after the exact one.
fn pjsip_match<'a>(outputs: &'a [String], pjsip: &str) -> Option<&'a str> {
    if pjsip.is_empty() {
        return None;
    }
    outputs.iter().find(|o| *o == pjsip).or_else(|| outputs.iter().find(|o| o.starts_with(pjsip))).map(String::as_str)
}

/// Decoded up front: rodio 0.23 resamples a streamed Vorbis decoder to nothing (a 44.1 kHz ogg on a 48 kHz device
/// played silence), while a decoded buffer resamples fine. None when the data does not decode to any sample.
fn decode(tone: &Arc<[u8]>) -> Option<SamplesBuffer> {
    let len = tone.len() as u64;
    let d = Decoder::builder().with_data(Cursor::new(tone.clone())).with_byte_len(len).with_seekable(true).build().ok()?;
    let (channels, rate) = (d.channels(), d.sample_rate());
    let samples: Vec<f32> = d.take(MAX_SECONDS * rate.get() as usize * channels.get() as usize).collect();
    (!samples.is_empty()).then(|| SamplesBuffer::new(channels, rate, samples))
}

/// True when the data decodes to at least one sample.
fn decodes(tone: &Arc<[u8]>) -> bool {
    let len = tone.len() as u64;
    Decoder::builder().with_data(Cursor::new(tone.clone())).with_byte_len(len).with_seekable(true).build().is_ok_and(|mut d| d.next().is_some())
}

/// Reads and test-decodes a ringtone file; the error is shown when the user picks the file.
pub fn read_tone(path: &str) -> Result<Arc<[u8]>, String> {
    let len = std::fs::metadata(path).map_err(|_| "fichier introuvable".to_string())?.len();
    if len > MAX_FILE {
        return Err("fichier trop volumineux (20 Mo au maximum)".into());
    }
    let tone: Arc<[u8]> = std::fs::read(path).map_err(|_| "fichier illisible".to_string())?.into();
    if !decodes(&tone) {
        return Err("format audio non reconnu".into());
    }
    Ok(tone)
}

/// The custom ringtone when it reads and decodes, else the default one with the message to show.
fn load_tone(path: Option<&str>) -> (Arc<[u8]>, Option<String>) {
    match path.map(read_tone) {
        None => (DEFAULT_TONE.into(), None),
        Some(Ok(tone)) => (tone, None),
        Some(Err(e)) => {
            eprintln!("ring: custom ringtone: {e}");
            (DEFAULT_TONE.into(), Some(UNREADABLE.into()))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names() -> Vec<String> {
        ["Haut-parleurs (Realtek(R) Audio)", "Casque (Jabra Evolve2 65 Stereo)", "Casque (Jabra Evolve2 65 Mono)"].map(String::from).to_vec()
    }

    #[test]
    fn pjsip_name_matches_exact_or_truncated() {
        let n = names();
        assert_eq!(pjsip_match(&n, "Haut-parleurs (Realtek(R) Audio)"), Some("Haut-parleurs (Realtek(R) Audio)"));
        // WMME keeps 31 characters.
        let truncated: String = "Casque (Jabra Evolve2 65 Stereo)".chars().take(31).collect();
        assert_eq!(pjsip_match(&n, &truncated), Some("Casque (Jabra Evolve2 65 Stereo)"));
        assert_eq!(pjsip_match(&n, "Absent"), None);
        assert_eq!(pjsip_match(&n, ""), None);
    }

    #[test]
    fn exact_name_wins_over_prefix() {
        let n = ["Casque (USB) 2".to_string(), "Casque (USB)".to_string()];
        assert_eq!(pjsip_match(&n, "Casque (USB)"), Some("Casque (USB)"));
    }

    #[test]
    fn ring_targets() {
        let n = names();
        let (spk, jabra) = ("Haut-parleurs (Realtek(R) Audio)", "Casque (Jabra Evolve2 65 Stereo)");
        let t = |default, ring, headset: Option<Option<&str>>| -> Vec<(String, f32)> { targets(&n, default, (ring, 0.8), headset.map(|h| (h, 0.3))) };
        let out = |v: &[(&str, f32)]| -> Vec<(String, f32)> { v.iter().map(|(d, g)| (d.to_string(), *g)).collect() };
        // Default output only.
        assert_eq!(t(Some(spk), None, None), out(&[(spk, 0.8)]));
        // Unplugged ring device falls back to the default output.
        assert_eq!(t(Some(spk), Some("Gone"), None), out(&[(spk, 0.8)]));
        // Headset too, from its truncated PJSIP name, at its own gain.
        assert_eq!(t(Some(spk), None, Some(Some("Casque (Jabra Evolve2 65 Stereo"))), out(&[(spk, 0.8), (jabra, 0.3)]));
        // Same device twice plays once at the ring output gain: default + default playback, or the chosen ring device equal to the headset.
        assert_eq!(t(Some(spk), None, Some(None)), out(&[(spk, 0.8)]));
        assert_eq!(t(Some(spk), Some(jabra), Some(Some(jabra))), out(&[(jabra, 0.8)]));
        assert_eq!(t(Some(jabra), Some(jabra), Some(None)), out(&[(jabra, 0.8)]));
        // A headset that cannot be found is skipped.
        assert_eq!(t(Some(spk), Some(jabra), Some(Some("Absent"))), out(&[(jabra, 0.8)]));
        // No ring output but a headset: the headset keeps its own gain.
        assert_eq!(targets(&n, None, (None, 0.8), Some((Some(jabra), 0.3))), out(&[(jabra, 0.3)]));
        // No device at all.
        assert!(targets(&[], None, (None, 0.8), Some((None, 0.3))).is_empty());
    }

    #[test]
    fn ring_volumes_from_settings() {
        let s = Settings {
            ring_volume: 40,
            headset_ring_volume: 250,
            ..Settings::default()
        };
        let r = ring(&s, None);
        assert_eq!((r.volume, r.headset_volume), (0.4, 1.0));
    }

    /// Pulls a few seconds of the ringtone through a 48 kHz stereo mixer, like a device sink, and counts audible samples.
    fn audible_through_mixer(tone: &Arc<[u8]>) -> usize {
        let (mixer, out) = rodio::mixer::mixer(std::num::NonZero::new(2).unwrap(), std::num::NonZero::new(48000).unwrap());
        mixer.add(decode(tone).unwrap().repeat_infinite());
        out.take(48000 * 2 * 3).filter(|x| x.abs() > 0.001).count()
    }

    #[test]
    fn tones_play_through_a_48k_mixer() {
        assert!(audible_through_mixer(&DEFAULT_TONE.into()) > 0);
        let ogg = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/tone-44100.ogg");
        assert!(audible_through_mixer(&std::fs::read(ogg).unwrap().into()) > 0);
    }

    #[test]
    fn default_tone_decodes() {
        // The mp3 starts with an ID3v2 tag.
        assert!(DEFAULT_TONE.starts_with(b"ID3"));
        assert!(decodes(&DEFAULT_TONE.into()));
    }

    #[test]
    fn custom_tone_or_fallback() {
        let d = tempfile::tempdir().unwrap();
        let good = d.path().join("good.mp3");
        let bad = d.path().join("bad.ogg");
        std::fs::write(&good, DEFAULT_TONE).unwrap();
        std::fs::write(&bad, b"not audio at all").unwrap();
        let path = |p: &std::path::Path| p.to_string_lossy().into_owned();

        assert_eq!(load_tone(None), (DEFAULT_TONE.into(), None));
        assert_eq!(load_tone(Some(&path(&good))).1, None);
        assert_eq!(load_tone(Some(&path(&bad))), (DEFAULT_TONE.into(), Some(UNREADABLE.into())));
        assert_eq!(load_tone(Some(&path(&d.path().join("missing.wav")))), (DEFAULT_TONE.into(), Some(UNREADABLE.into())));
        assert_eq!(read_tone(&path(&bad)), Err("format audio non reconnu".into()));
    }
}
