//! Long copies: one at a time, with progress for the page and a way to stop.
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows_sys::Win32::System::Power::{SetThreadExecutionState, ES_CONTINUOUS, ES_SYSTEM_REQUIRED};

pub const STOPPED: &str = "Stopped.";
static ONE: Mutex<()> = Mutex::new(());
static BUSY: AtomicBool = AtomicBool::new(false);
static STOP: AtomicBool = AtomicBool::new(false);

pub struct Progress<'a> {
    tell: &'a dyn Fn(Value),
    what: String,
    stage: &'static str,
    done: u64,
    total: u64,
    told: Instant,
    stop: &'a AtomicBool,
}

impl Progress<'_> {
    /// What is being copied, for example "Driver (2 of 3)".
    pub fn name(&mut self, what: String) {
        self.what = what;
    }

    pub fn stage(&mut self, stage: &'static str, total: u64) {
        (self.stage, self.done, self.total) = (stage, 0, total);
        self.now();
    }

    /// Counts bytes. An error means the player pressed Stop.
    pub fn add(&mut self, bytes: u64) -> Result<(), String> {
        self.done += bytes;
        if self.told.elapsed() > Duration::from_millis(200) {
            self.now();
        }
        if self.stop.load(Relaxed) { Err(STOPPED.into()) } else { Ok(()) }
    }

    fn now(&mut self) {
        self.told = Instant::now();
        (self.tell)(json!({ "what": self.what, "stage": self.stage, "done": self.done, "total": self.total }));
    }
}

/// Runs a copy while the PC stays awake. Refuses if another one is running.
pub fn run<T>(tell: &dyn Fn(Value), work: impl FnOnce(&mut Progress) -> Result<T, String>) -> Result<T, String> {
    let Ok(_one) = ONE.try_lock() else { return Err("Another copy is running. Wait until it is done.".into()) };
    STOP.store(false, Relaxed);
    BUSY.store(true, Relaxed);
    unsafe { SetThreadExecutionState(ES_CONTINUOUS | ES_SYSTEM_REQUIRED) };
    let result = work(&mut Progress { tell, what: String::new(), stage: "", done: 0, total: 0, told: Instant::now(), stop: &STOP });
    unsafe { SetThreadExecutionState(ES_CONTINUOUS) };
    BUSY.store(false, Relaxed);
    tell(Value::Null);
    result
}

pub fn stop() {
    STOP.store(true, Relaxed);
}

pub fn busy() -> bool {
    BUSY.load(Relaxed)
}

/// Compares what is written to it with a file or other source.
pub struct Compare<R> {
    from: R,
    same: bool,
    block: Vec<u8>,
}

impl<R: Read> Compare<R> {
    pub fn with(from: R) -> Self {
        Compare { from, same: true, block: vec![] }
    }

    /// Whether everything matched and nothing is left over.
    pub fn same(mut self) -> bool {
        self.same && matches!(self.from.read(&mut [0]), Ok(0))
    }
}

impl<R: Read> Write for Compare<R> {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        if self.same {
            self.block.resize(bytes.len(), 0);
            self.same = self.from.read_exact(&mut self.block).is_ok() && self.block == bytes;
        }
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// A progress that nobody watches. The real one allows only one copy at a time, and tests run side by side.
    pub fn quiet() -> Progress<'static> {
        static GO: AtomicBool = AtomicBool::new(false);
        Progress { tell: &|_| (), what: String::new(), stage: "", done: 0, total: 0, told: Instant::now(), stop: &GO }
    }

    /// One that tells how far it is.
    pub fn watched<T>(tell: &dyn Fn(Value), work: impl FnOnce(&mut Progress) -> T) -> T {
        work(&mut Progress { tell, ..quiet() })
    }

    /// One where the player has pressed Stop.
    pub fn stopped(work: impl FnOnce(&mut Progress)) {
        work(&mut Progress { stop: &AtomicBool::new(true), ..quiet() });
    }

    #[test]
    fn compares() {
        let check = |parts: &[&[u8]], with: &[u8]| {
            let mut c = Compare::with(with);
            parts.iter().for_each(|p| c.write_all(p).unwrap());
            c.same()
        };
        assert!(check(&[b"ab", b"c"], b"abc") && check(&[], b""));
        assert!(!check(&[b"ab"], b"abc") && !check(&[b"abcd"], b"abc") && !check(&[b"abd"], b"abc"));
    }

    #[test]
    fn one_at_a_time_and_stop() {
        let told = Mutex::new(vec![]);
        let tell = |v: Value| told.lock().unwrap().push(v);
        let result = run(&tell, |p| {
            assert!(busy() && run(&|_| (), |_| Ok(())).unwrap_err().contains("Another"));
            p.name("x".into());
            p.stage("Copying", 10);
            p.add(4)?;
            stop();
            p.add(4)
        });
        assert_eq!(result, Err(STOPPED.to_string()));
        assert!(!busy());
        let told = told.into_inner().unwrap();
        assert_eq!((&told[0]["what"], &told[0]["total"], told.last().unwrap()), (&json!("x"), &json!(10), &Value::Null));
    }
}
