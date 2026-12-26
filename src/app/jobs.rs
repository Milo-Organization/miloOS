//! Other programs, in front and in the background.

use crate::split_prog_arg;

const MAX_JOBS: usize = 8;

struct Job {
    id: usize,
    name: [u8; 24],
    name_len: usize,
    handle: uno::Program,
}

impl Job {
    fn name(&self) -> &str {
        core::str::from_utf8(&self.name[..self.name_len]).unwrap_or("?")
    }
}

/// Starts a program, and waits until it ends.
pub fn run_and_wait(rest: &str) {
    let (prog, arg) = split_prog_arg(rest);
    match uno::Program::start(prog, arg) {
        Ok(handle) => match handle.wait() {
            Ok(ending) => uno::println!("program ended: {ending:?}"),
            Err(e) => uno::println!("wait error: {e:?}"),
        },
        Err(e) => uno::println!("spawn error: {e:?}"),
    }
}

/// The programs in the background.
pub struct Jobs {
    slots: [Option<Job>; MAX_JOBS],
    next_id: usize,
}

impl Jobs {
    pub const fn new() -> Self {
        Self {
            slots: [const { None }; MAX_JOBS],
            next_id: 1,
        }
    }

    pub fn start(&mut self, rest: &str) {
        let (prog, arg) = split_prog_arg(rest);
        let Some(slot) = self.slots.iter_mut().find(|j| j.is_none()) else {
            uno::println!("job table full (max {MAX_JOBS})");
            return;
        };
        match uno::Program::start(prog, arg) {
            Ok(handle) => {
                let mut name = [0u8; 24];
                let nlen = prog.len().min(24);
                name[..nlen].copy_from_slice(&prog.as_bytes()[..nlen]);
                let id = self.next_id;
                self.next_id += 1;
                *slot = Some(Job {
                    id,
                    name,
                    name_len: nlen,
                    handle,
                });
                uno::println!("started job {id}: {prog}");
            }
            Err(e) => uno::println!("bg error: {e:?}"),
        }
    }

    pub fn list(&self) {
        let mut any = false;
        for job in self.slots.iter().flatten() {
            any = true;
            uno::println!("  [{}] {}", job.id, job.name());
        }
        if !any {
            uno::println!("(no background jobs)");
        }
    }

    /// Takes the job with this number out of the table.
    fn take(&mut self, id: &str) -> Option<Job> {
        let id = id.trim().parse::<usize>().ok()?;
        let slot = self
            .slots
            .iter_mut()
            .find(|j| j.as_ref().is_some_and(|x| x.id == id));
        let job = slot.and_then(Option::take);
        if job.is_none() {
            uno::println!("job {id} not found");
        }
        job
    }

    pub fn wait(&mut self, id: &str) {
        if let Some(job) = self.take(id) {
            match job.handle.wait() {
                Ok(ending) => uno::println!("job {} ended: {ending:?}", job.id),
                Err(e) => uno::println!("wait error: {e:?}"),
            }
        }
    }

    pub fn stop(&mut self, id: &str) {
        if let Some(job) = self.take(id) {
            let _ = job.handle.stop();
            let _ = job.handle.wait();
            uno::println!("stopped job {}", job.id);
        }
    }
}
