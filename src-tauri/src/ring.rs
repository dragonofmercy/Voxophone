//! Incoming-call ringtone, played with rodio on its own thread (WASAPI output devices through cpal).
//! Also the one-shot sounds: busy then hang-up (rejected outgoing call) and hang-up (end of an answered call). The waiting beep and the ringback stay PJSIP tones (vox.c).
use crate::i18n::t;
use crate::store::{volume_level, Settings, MAX_CALL_VOLUME, MAX_RING_VOLUME};
use rodio::buffer::SamplesBuffer;
use rodio::cpal::traits::{DeviceTrait, HostTrait};
use rodio::{Decoder, DeviceSinkBuilder, MixerDeviceSink, Source};
use std::io::Cursor;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Default ringtone, used when no custom file is set or when it cannot be played.
const DEFAULT_TONE: &[u8] = include_bytes!("../sounds/ring.ogg");
/// Played once when an outgoing call is rejected or busy.
const BUSY_TONE: &[u8] = include_bytes!("../sounds/busy.ogg");
/// Played once when an answered call ends.
const HANG_UP_TONE: &[u8] = include_bytes!("../sounds/hang-up.ogg");
/// Ringtones are read whole into memory.
const MAX_FILE: u64 = 20 * 1024 * 1024;
const TEST_LENGTH: Duration = Duration::from_secs(5);
/// Longer files are cut: a ringtone loops anyway, and this bounds the decoded memory (~20 MB at 48 kHz stereo).
const MAX_SECONDS: usize = 60;

/// What to play and where, resolved on the ring thread (file read and device lookup can take time).
struct Ring {
    ringtone: Option<String>,
    /// The call playback device (PJSIP name, None = Windows default): the ring follows the call audio.
    device: Option<String>,
    /// Gain (1.0 = file as is).
    volume: f32,
}

enum Cmd {
    /// Loops until `Stop`, or for the given time (test).
    Play(Ring, Option<Duration>),
    /// One-shot sounds played in a row (busy, hang-up); never cuts a real ring.
    Once(Ring, &'static [&'static [u8]]),
    Stop,
    /// Stops a test only, never a real ring.
    StopTest,
}

pub struct Ringer {
    tx: Sender<Cmd>,
    /// Current gain (f32 bits), read by the playing tone every few ms so a volume drag is heard at once.
    gain: Arc<AtomicU32>,
}

impl Ringer {
    /// `report` gets the error to show after each play (None when the chosen ringtone played).
    pub fn start(report: impl Fn(Option<String>) + Send + 'static) -> Ringer {
        let (tx, rx) = channel();
        let gain = Arc::new(AtomicU32::new(1.0f32.to_bits()));
        let shared = gain.clone();
        if let Err(e) = std::thread::Builder::new().name("ring".into()).spawn(move || run(rx, shared, report)) {
            eprintln!("ring: thread failed to start: {e}");
        }
        Ringer { tx, gain }
    }

    pub fn ring(&self, s: &Settings) {
        self.send(Cmd::Play(ring(s), None));
    }

    /// Plays the ringtone for a few seconds; ignored while a call rings.
    pub fn test(&self, s: &Settings) {
        self.send(Cmd::Play(ring(s), Some(TEST_LENGTH)));
    }

    /// Busy sound at the speaker (call) volume, on the call playback device.
    pub fn busy(&self, s: &Settings) {
        self.once(s, &[BUSY_TONE, HANG_UP_TONE]);
    }

    /// Hang-up sound, like the busy one.
    pub fn hang_up(&self, s: &Settings) {
        self.once(s, &[HANG_UP_TONE]);
    }

    fn once(&self, s: &Settings, tones: &'static [&'static [u8]]) {
        self.send(Cmd::Once(
            Ring {
                volume: volume_level(s.speaker_volume, MAX_CALL_VOLUME),
                ..ring(s)
            },
            tones,
        ));
    }

    pub fn stop(&self) {
        self.send(Cmd::Stop);
    }

    pub fn stop_test(&self) {
        self.send(Cmd::StopTest);
    }

    /// Live ring volume (percent) while dragging the slider, without saving; the next play uses the saved one.
    pub fn set_volume(&self, percent: u16) {
        self.gain.store(volume_level(percent, MAX_RING_VOLUME).to_bits(), Ordering::Relaxed);
    }

    fn send(&self, cmd: Cmd) {
        let _ = self.tx.send(cmd);
    }
}

fn ring(s: &Settings) -> Ring {
    Ring {
        ringtone: s.ringtone.clone(),
        device: s.playback.clone(),
        volume: volume_level(s.ring_volume, MAX_RING_VOLUME),
    }
}

fn run(rx: Receiver<Cmd>, gain: Arc<AtomicU32>, report: impl Fn(Option<String>)) {
    // Dropping the sink closes its stream: stopping is immediate.
    let mut sink: Option<MixerDeviceSink> = None;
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
                sink = None;
                until = None;
            }
            // A test or a one-shot sound never cuts a real ring.
            Cmd::Play(_, Some(_)) | Cmd::Once(..) if sink.is_some() && until.is_none() => {}
            Cmd::Once(ring, tones) => {
                drop(sink.take());
                let samples: Vec<SamplesBuffer> = tones.iter().filter_map(|t| decode(&(*t).into())).collect();
                let length = samples.iter().filter_map(|s| s.total_duration()).sum::<Duration>();
                gain.store(ring.volume.to_bits(), Ordering::Relaxed);
                sink = (!samples.is_empty()).then(|| open_sink(&ring, rodio::source::from_iter(samples), gain.clone())).flatten();
                until = Some(Instant::now() + length + Duration::from_millis(200));
            }
            Cmd::Play(ring, limit) => {
                // Stop the previous tone before decoding the new one.
                drop(sink.take());
                let (tone, error) = load_tone(ring.ringtone.as_deref());
                report(error);
                gain.store(ring.volume.to_bits(), Ordering::Relaxed);
                sink = decode(&tone).and_then(|s| open_sink(&ring, s.repeat_infinite(), gain.clone()));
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

fn open_sink<S: Source + Send + 'static>(ring: &Ring, tone: S, gain: Arc<AtomicU32>) -> Option<MixerDeviceSink> {
    let (devices, default) = outputs();
    let names: Vec<String> = devices.iter().map(|(n, _)| n.clone()).collect();
    let name = target(&names, default.as_deref(), ring.device.as_deref())?;
    let device = devices.iter().find(|(n, _)| *n == name)?.1.clone();
    let mut sink = DeviceSinkBuilder::from_device(device).and_then(|b| b.open_sink_or_fallback()).map_err(|e| eprintln!("ring: cannot open {name}: {e}")).ok()?;
    sink.log_on_drop(false);
    sink.mixer().add(live(tone, ring.volume, gain));
    Some(sink)
}

/// The tone at the given volume, following the live gain.
fn live<S: Source + Send + 'static>(tone: S, volume: f32, gain: Arc<AtomicU32>) -> impl Source + Send + 'static {
    tone.amplify(volume).periodic_access(Duration::from_millis(20), move |a| a.set_factor(f32::from_bits(gain.load(Ordering::Relaxed)) as _))
}

/// The WASAPI output matching the PJSIP playback name (exact, then by prefix: WMME truncates names to 31 characters), or
/// the default output when None, empty or unplugged.
fn target(outputs: &[String], default: Option<&str>, playback: Option<&str>) -> Option<String> {
    let pjsip = playback.filter(|p| !p.is_empty());
    let found = pjsip.and_then(|p| outputs.iter().find(|o| *o == p).or_else(|| outputs.iter().find(|o| o.starts_with(p))));
    found.map(String::as_str).or(default).map(String::from)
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
    let len = std::fs::metadata(path).map_err(|_| t("ring.notFound"))?.len();
    if len > MAX_FILE {
        return Err(t("ring.tooLarge"));
    }
    let tone: Arc<[u8]> = std::fs::read(path).map_err(|_| t("ring.readFailed"))?.into();
    if !decodes(&tone) {
        return Err(t("ring.unknownFormat"));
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
            (DEFAULT_TONE.into(), Some(t("ring.unreadable")))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ring_target() {
        let n = ["Haut-parleurs (Realtek(R) Audio)".to_string(), "Casque (Jabra Evolve2 65 Stereo)".into()];
        let (spk, jabra) = (n[0].as_str(), n[1].as_str());
        assert_eq!(target(&n, Some(spk), None).as_deref(), Some(spk));
        assert_eq!(target(&n, Some(spk), Some(jabra)).as_deref(), Some(jabra));
        // WMME keeps 31 characters of the name.
        let truncated: String = jabra.chars().take(31).collect();
        assert_eq!(target(&n, Some(spk), Some(&truncated)).as_deref(), Some(jabra));
        // An exact name wins over a longer one sharing its prefix.
        let usb = ["Casque (USB) 2".to_string(), "Casque (USB)".into()];
        assert_eq!(target(&usb, None, Some("Casque (USB)")).as_deref(), Some("Casque (USB)"));
        // Unplugged playback device falls back to the default output.
        assert_eq!(target(&n, Some(spk), Some("Gone")).as_deref(), Some(spk));
        assert_eq!(target(&[], None, Some("Gone")), None);
    }

    #[test]
    fn ring_volume_from_settings() {
        let s = Settings { ring_volume: 40, ..Settings::default() };
        assert_eq!(ring(&s).volume, 0.4);
        let s = Settings { ring_volume: 250, ..Settings::default() };
        assert_eq!(ring(&s).volume, 1.0);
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
        assert!(audible_through_mixer(&BUSY_TONE.into()) > 0);
        assert!(audible_through_mixer(&HANG_UP_TONE.into()) > 0);
        let ogg = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/tone-44100.ogg");
        assert!(audible_through_mixer(&std::fs::read(ogg).unwrap().into()) > 0);
    }

    #[test]
    fn default_tone_decodes() {
        // An Ogg stream starts with its capture pattern.
        assert!(DEFAULT_TONE.starts_with(b"OggS"));
        assert!(decodes(&DEFAULT_TONE.into()));
    }

    #[test]
    fn custom_tone_or_fallback() {
        let d = tempfile::tempdir().unwrap();
        let good = d.path().join("good.ogg");
        let bad = d.path().join("bad.ogg");
        std::fs::write(&good, DEFAULT_TONE).unwrap();
        std::fs::write(&bad, b"not audio at all").unwrap();
        let path = |p: &std::path::Path| p.to_string_lossy().into_owned();

        assert_eq!(load_tone(None), (DEFAULT_TONE.into(), None));
        assert_eq!(load_tone(Some(&path(&good))).1, None);
        assert_eq!(load_tone(Some(&path(&bad))), (DEFAULT_TONE.into(), Some(t("ring.unreadable"))));
        assert_eq!(load_tone(Some(&path(&d.path().join("missing.wav")))), (DEFAULT_TONE.into(), Some(t("ring.unreadable"))));
        assert_eq!(read_tone(&path(&bad)), Err(t("ring.unknownFormat")));
    }
}
