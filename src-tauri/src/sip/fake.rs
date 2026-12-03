//! Recording `Shim` for engine unit tests: no PJSIP, every call is appended to a shared log.
use super::engine::{Shim, ShimEvent};
use super::{AccId, AudioDevice};
use std::sync::{Arc, Mutex};

#[derive(Clone, Default)]
pub struct FakeShim {
    pub calls: Arc<Mutex<Vec<String>>>,
    /// When set, `add_account` fails with this pj status.
    pub add_fails: Option<i32>,
    pub next_acc: AccId,
}

impl FakeShim {
    fn log(&self, s: impl Into<String>) {
        self.calls.lock().unwrap().push(s.into());
    }
}

impl Shim for FakeShim {
    fn init(&mut self, _port: u16, _sink: Box<dyn Fn(ShimEvent) + Send>) -> Result<(), i32> {
        self.log("init");
        Ok(())
    }
    fn destroy(&mut self) {
        self.log("destroy");
    }
    fn add_account(&mut self, _display: &str, user: &str, _auth_user: Option<&str>, _password: &str, _server: &str) -> Result<AccId, i32> {
        self.log(format!("add {user}"));
        if let Some(st) = self.add_fails {
            return Err(st);
        }
        self.next_acc += 1;
        Ok(self.next_acc)
    }
    fn remove_account(&mut self, acc: AccId) -> Result<(), i32> {
        self.log(format!("remove {acc}"));
        Ok(())
    }
    fn reregister_all(&mut self) -> Result<(), i32> {
        self.log("reregister_all");
        Ok(())
    }
    fn hangup_all(&mut self) {
        self.log("hangup_all");
    }
    fn call_count(&self) -> usize {
        0
    }
    fn audio_devices(&self) -> Vec<AudioDevice> {
        vec![]
    }
    fn set_audio_devs(&mut self, _capture: i32, _playback: i32) -> Result<(), i32> {
        Ok(())
    }
    fn ring(&mut self, _on: bool) -> Result<(), i32> {
        Ok(())
    }
}
