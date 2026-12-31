//! One helper thread with a large stack that works out the cells: a long chain of cells goes deep.
//!
//! It stays for as long as the app runs. Once each calculation started a thread of its own, some 200 in a second, and
//! drivers that Windows loads into every app (NVIDIA's for one) keep a little memory for each thread that ever started.
use std::{
    any::Any,
    cell::RefCell,
    panic::{AssertUnwindSafe, catch_unwind, resume_unwind},
    sync::mpsc::{Receiver, Sender, channel},
};

const STACK: usize = 1 << 29;
type Job = Box<dyn FnOnce() + Send>;
type Done = Result<(), Box<dyn Any + Send>>;
thread_local!(static HELPER: RefCell<Option<(Sender<Job>, Receiver<Done>)>> = const { RefCell::new(None) });

fn start() -> std::io::Result<(Sender<Job>, Receiver<Done>)> {
    let ((give, jobs), (tell, done)) = (channel::<Job>(), channel());
    std::thread::Builder::new().name("calculation".into()).stack_size(STACK).spawn(move || {
        // Ends by itself when the thread it works for is gone.
        for job in jobs {
            if tell.send(catch_unwind(AssertUnwindSafe(job))).is_err() {
                break;
            }
        }
    })?;
    Ok((give, done))
}

/// Runs `job` on the helper of this thread and waits until it is done.
pub fn run<'a>(job: impl FnOnce() + Send + 'a) {
    // Taken out while it works, so a job that itself asks for a helper gets another one.
    let helper = match HELPER.take().map_or_else(start, Ok) {
        Ok(h) => h,
        Err(e) => return eprintln!("Could not start the calculation: {e}"),
    };
    let job: Box<dyn FnOnce() + Send + 'a> = Box::new(job);
    // SAFETY: only the lifetime changes. What the job borrows stays borrowed until this function returns, and it
    // returns only after the helper has said that the job is over and gone, or after the helper itself has ended.
    let job: Job = unsafe { std::mem::transmute(job) };
    let done = helper.0.send(job).ok().and_then(|()| helper.1.recv().ok());
    HELPER.set(Some(helper));
    if let Some(Err(e)) = done {
        resume_unwind(e);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn one_helper_does_all() {
        let mut seen = std::collections::HashSet::new();
        let mut sum = 0u64;
        for i in 0..5000 {
            super::run(|| {
                seen.insert(std::thread::current().id());
                sum += i;
            });
        }
        assert_eq!((seen.len(), sum), (1, 4999 * 5000 / 2));
        assert!(!seen.contains(&std::thread::current().id()));
        // A job that goes wrong is reported to whoever asked, and the helper goes on.
        let bad = std::panic::catch_unwind(|| super::run(|| panic!("on purpose")));
        assert!(bad.is_err());
        super::run(|| sum = 7);
        assert_eq!(sum, 7);
    }
}
