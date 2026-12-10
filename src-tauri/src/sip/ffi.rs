//! Hand-written declarations of the C shim (`pjsip/vox.h`) and the real `Shim`. The only module with `unsafe`.
use super::engine::{BuddyId, Shim, ShimEvent};
use super::{AccId, AudioDevice, CallId};
use std::ffi::{c_char, c_int, c_uint, CStr, CString};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

/// `PJ_EINVAL`, returned for strings pjsua cannot take (interior NUL).
const PJ_EINVAL: i32 = 70004;
/// `PJ_EBUSY`: pjsua is a process-wide singleton.
const PJ_EBUSY: i32 = 70011;

#[repr(C)]
struct VoxEvent {
    kind: c_int,
    acc: c_int,
    call: c_int,
    code: c_int,
    state: c_int,
    text: *const c_char,
    remote: *const c_char,
    ext: *const c_char,
}

type VoxEventCb = extern "C" fn(*const VoxEvent);

extern "C" {
    fn vox_init(cb: VoxEventCb, port: c_uint) -> c_int;
    fn vox_destroy() -> c_int;
    fn vox_add_account(display: *const c_char, user: *const c_char, auth_user: *const c_char, password: *const c_char, server: *const c_char, out_acc: *mut c_int) -> c_int;
    fn vox_remove_account(acc: c_int) -> c_int;
    fn vox_reregister_all() -> c_int;
    fn vox_hangup_all() -> c_int;
    fn vox_call_count() -> c_int;
    fn vox_audio_dev_count() -> c_int;
    fn vox_audio_dev_info(idx: c_int, name: *mut c_char, len: c_int, in_ch: *mut c_int, out_ch: *mut c_int) -> c_int;
    fn vox_set_audio_devs(capture_idx: c_int, playback_idx: c_int) -> c_int;
    fn vox_make_call(acc: c_int, uri: *const c_char, out_call: *mut c_int) -> c_int;
    fn vox_answer(call: c_int, code: c_int) -> c_int;
    fn vox_hangup(call: c_int) -> c_int;
    fn vox_hold(call: c_int, on: c_int) -> c_int;
    fn vox_mute(call: c_int, on: c_int) -> c_int;
    fn vox_dtmf(call: c_int, digits: *const c_char) -> c_int;
    fn vox_play_waiting_beep() -> c_int;
    fn vox_play_key_tone(digit: c_char) -> c_int;
    fn vox_set_levels(capture: f32, playback: f32) -> c_int;
    fn vox_set_denoise(on: c_int) -> c_int;
    fn vox_xfer(call: c_int, uri: *const c_char) -> c_int;
    fn vox_xfer_replaces(call: c_int, dest_call: c_int) -> c_int;
    fn vox_watch(acc: c_int, uri: *const c_char, presence: c_int, out_buddy: *mut c_int) -> c_int;
    fn vox_unwatch(buddy: c_int) -> c_int;
    #[cfg(test)]
    fn vox_snd_is_active() -> c_int;
}

/// Whether pjsua has a real sound device open (test check for VOX_NULL_AUDIO).
#[cfg(test)]
pub(crate) fn snd_is_active() -> bool {
    // SAFETY: no arguments; only reads a pjsua flag.
    unsafe { vox_snd_is_active() != 0 }
}

type Sink = Box<dyn Fn(ShimEvent) + Send>;

/// Where the C callback delivers events; set by `init`, cleared by `destroy`.
static SINK: Mutex<Option<Sink>> = Mutex::new(None);
static RUNNING: AtomicBool = AtomicBool::new(false);

/// Runs on PJSIP threads (registered by the shim): copy the event and hand it over, never block.
extern "C" fn on_event(ev: *const VoxEvent) {
    // SAFETY: the shim passes a valid event whose strings are NUL-terminated or null, alive for this call.
    let ev = unsafe { &*ev };
    // SAFETY: as above.
    let text = |p: *const c_char| if p.is_null() { String::new() } else { unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned() };
    let event = ShimEvent {
        kind: ev.kind,
        acc: ev.acc,
        call: ev.call,
        code: ev.code,
        state: ev.state,
        text: text(ev.text),
        remote: text(ev.remote),
    };
    if let Some(sink) = SINK.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
        sink(event);
    }
}

fn status(st: c_int) -> Result<(), i32> {
    if st == 0 {
        Ok(())
    } else {
        Err(st)
    }
}

fn cstr(s: &str) -> Result<CString, i32> {
    CString::new(s).map_err(|_| PJ_EINVAL)
}

/// The real shim over PJSIP. Only one may be initialised at a time in the process.
pub struct PjShim;

impl Shim for PjShim {
    fn init(&mut self, port: u16, sink: Sink) -> Result<(), i32> {
        if RUNNING.swap(true, Ordering::SeqCst) {
            return Err(PJ_EBUSY);
        }
        *SINK.lock().unwrap_or_else(|e| e.into_inner()) = Some(sink);
        // SAFETY: on_event matches vox_event_cb and lives for the whole program.
        let st = status(unsafe { vox_init(on_event, c_uint::from(port)) });
        if st.is_err() {
            *SINK.lock().unwrap_or_else(|e| e.into_inner()) = None;
            RUNNING.store(false, Ordering::SeqCst);
        }
        st
    }

    fn destroy(&mut self) {
        // SAFETY: called once, on the thread that ran init.
        unsafe { vox_destroy() };
        *SINK.lock().unwrap_or_else(|e| e.into_inner()) = None;
        RUNNING.store(false, Ordering::SeqCst);
    }

    fn add_account(&mut self, display: &str, user: &str, auth_user: Option<&str>, password: &str, server: &str) -> Result<AccId, i32> {
        let (display, user, password, server) = (cstr(display)?, cstr(user)?, cstr(password)?, cstr(server)?);
        let auth_user = auth_user.map(cstr).transpose()?;
        let mut acc: c_int = -1;
        // SAFETY: every pointer is a live CString (or null for auth_user) for the duration of the call; pjsua copies them.
        status(unsafe { vox_add_account(display.as_ptr(), user.as_ptr(), auth_user.as_ref().map_or(std::ptr::null(), |a| a.as_ptr()), password.as_ptr(), server.as_ptr(), &mut acc) })?;
        Ok(acc)
    }

    fn remove_account(&mut self, acc: AccId) -> Result<(), i32> {
        // SAFETY: plain integer argument.
        status(unsafe { vox_remove_account(acc) })
    }

    fn reregister_all(&mut self) -> Result<(), i32> {
        // SAFETY: no arguments.
        status(unsafe { vox_reregister_all() })
    }

    fn hangup_all(&mut self) {
        // SAFETY: no arguments.
        unsafe { vox_hangup_all() };
    }

    fn call_count(&self) -> usize {
        // SAFETY: no arguments.
        usize::try_from(unsafe { vox_call_count() }).unwrap_or(0)
    }

    fn audio_devices(&self) -> Vec<AudioDevice> {
        // SAFETY: no arguments.
        let count = unsafe { vox_audio_dev_count() };
        (0..count)
            .map(|i| {
                let mut name = [0 as c_char; 128];
                let (mut inputs, mut outputs) = (0, 0);
                // SAFETY: name is a writable buffer of the given length; the shim NUL-terminates it.
                let st = unsafe { vox_audio_dev_info(i, name.as_mut_ptr(), name.len() as c_int, &mut inputs, &mut outputs) };
                // SAFETY: zero-initialised and NUL-terminated by the shim.
                let name = unsafe { CStr::from_ptr(name.as_ptr()) }.to_string_lossy().into_owned();
                if st == 0 {
                    AudioDevice { name, input: inputs > 0, output: outputs > 0 }
                } else {
                    // Keeps positions equal to PJSIP device indexes.
                    AudioDevice {
                        name: String::new(),
                        input: false,
                        output: false,
                    }
                }
            })
            .collect()
    }

    fn set_audio_devs(&mut self, capture: i32, playback: i32) -> Result<(), i32> {
        // SAFETY: plain integer arguments.
        status(unsafe { vox_set_audio_devs(capture, playback) })
    }

    fn set_levels(&mut self, capture: f32, playback: f32) -> Result<(), i32> {
        // SAFETY: plain float arguments.
        status(unsafe { vox_set_levels(capture, playback) })
    }

    fn set_denoise(&mut self, on: bool) -> Result<(), i32> {
        // SAFETY: plain int argument.
        status(unsafe { vox_set_denoise(c_int::from(on)) })
    }

    fn make_call(&mut self, acc: AccId, uri: &str) -> Result<CallId, i32> {
        let uri = cstr(uri)?;
        let mut call: c_int = -1;
        // SAFETY: uri is a live CString for the duration of the call; pjsua copies it.
        status(unsafe { vox_make_call(acc, uri.as_ptr(), &mut call) })?;
        Ok(call)
    }

    fn answer(&mut self, call: CallId, code: u16) -> Result<(), i32> {
        // SAFETY: plain integer arguments.
        status(unsafe { vox_answer(call, c_int::from(code)) })
    }

    fn hangup(&mut self, call: CallId) -> Result<(), i32> {
        // SAFETY: plain integer argument.
        status(unsafe { vox_hangup(call) })
    }

    fn hold(&mut self, call: CallId, on: bool) -> Result<(), i32> {
        // SAFETY: plain integer arguments.
        status(unsafe { vox_hold(call, c_int::from(on)) })
    }

    fn mute(&mut self, call: CallId, on: bool) -> Result<(), i32> {
        // SAFETY: plain integer arguments.
        status(unsafe { vox_mute(call, c_int::from(on)) })
    }

    fn dtmf(&mut self, call: CallId, digits: &str) -> Result<(), i32> {
        let digits = cstr(digits)?;
        // SAFETY: digits is a live CString for the duration of the call; pjsua copies it.
        status(unsafe { vox_dtmf(call, digits.as_ptr()) })
    }

    fn play_waiting_beep(&mut self) -> Result<(), i32> {
        // SAFETY: no arguments.
        status(unsafe { vox_play_waiting_beep() })
    }

    fn play_key_tone(&mut self, digit: char) -> Result<(), i32> {
        // The engine only passes ASCII keypad keys.
        let digit = u8::try_from(digit).map_err(|_| 0)?;
        // SAFETY: plain integer argument.
        status(unsafe { vox_play_key_tone(digit as c_char) })
    }

    fn xfer(&mut self, call: CallId, uri: &str) -> Result<(), i32> {
        let uri = cstr(uri)?;
        // SAFETY: uri is a live CString for the duration of the call; pjsua copies it.
        status(unsafe { vox_xfer(call, uri.as_ptr()) })
    }

    fn xfer_replaces(&mut self, call: CallId, dest: CallId) -> Result<(), i32> {
        // SAFETY: plain integer arguments.
        status(unsafe { vox_xfer_replaces(call, dest) })
    }

    fn watch(&mut self, acc: AccId, uri: &str, presence: bool) -> Result<BuddyId, i32> {
        let uri = cstr(uri)?;
        let mut buddy: c_int = -1;
        // SAFETY: uri is a live CString for the duration of the call; pjsua copies it.
        status(unsafe { vox_watch(acc, uri.as_ptr(), presence as c_int, &mut buddy) })?;
        Ok(buddy)
    }

    fn unwatch(&mut self, buddy: BuddyId) -> Result<(), i32> {
        // SAFETY: plain integer argument.
        status(unsafe { vox_unwatch(buddy) })
    }
}

#[cfg(test)]
mod tests {
    use std::ffi::{c_int, c_uint, c_void};

    extern "C" {
        fn rnnoise_get_frame_size() -> c_int;
        fn rnnoise_create(model: *mut c_void) -> *mut c_void;
        fn rnnoise_destroy(st: *mut c_void);
        fn vox_denoise_frame(state: *mut c_void, samples: *mut i16, count: c_uint, on: c_int);
    }

    #[test]
    fn rnnoise_is_linked() {
        // SAFETY: no arguments, returns a constant.
        assert_eq!(unsafe { rnnoise_get_frame_size() }, 480);
    }

    /// Runs `samples` through a fresh RNNoise state, 960 at a time (one denoise port frame).
    fn denoise(samples: &mut [i16], on: bool) {
        // SAFETY: null = built-in model; the state is destroyed below and only used in between.
        let st = unsafe { rnnoise_create(std::ptr::null_mut()) };
        assert!(!st.is_null());
        for frame in samples.chunks_mut(960) {
            // SAFETY: frame is a writable buffer of 960 samples, a multiple of the 480-sample RNNoise frame.
            unsafe { vox_denoise_frame(st, frame.as_mut_ptr(), 960, c_int::from(on)) };
        }
        // SAFETY: created above, not used afterwards.
        unsafe { rnnoise_destroy(st) };
    }

    fn rms(samples: &[i16]) -> f64 {
        (samples.iter().map(|&s| f64::from(s) * f64::from(s)).sum::<f64>() / samples.len() as f64).sqrt()
    }

    #[test]
    fn denoise_off_passes_through() {
        let input: Vec<i16> = (0..960).map(|i| (8000.0 * (2.0 * std::f64::consts::PI * 440.0 * f64::from(i) / 48000.0).sin()) as i16).collect();
        let mut output = input.clone();
        denoise(&mut output, false);
        assert_eq!(output, input);
    }

    #[test]
    fn denoise_attenuates_noise() {
        let mut x: u32 = 1;
        let input: Vec<i16> = (0..960 * 50)
            .map(|_| {
                x = x.wrapping_mul(1_103_515_245).wrapping_add(12345);
                ((x >> 16) % 16001) as i16 - 8000
            })
            .collect();
        let mut output = input.clone();
        denoise(&mut output, true);
        let (before, after) = (rms(&input), rms(&output[output.len() - 960..]));
        assert!(after < 0.5 * before, "RMS {after} after denoising, {before} before");
    }
}
