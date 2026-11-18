//! Keeps each service running: start it, and when it exits start it again after a pause
//! that doubles with each quick failure (1 s up to 30 s). A run longer than a minute
//! resets the pause.

use crate::config::Service;
use std::time::{Duration, Instant};

const FIRST_PAUSE: Duration = Duration::from_secs(1);
const MAX_PAUSE: Duration = Duration::from_secs(30);
const HEALTHY_RUN: Duration = Duration::from_secs(60);

/// Starting and checking processes, so the timing rules can be tested without them.
pub trait Runner {
    type Handle;
    fn start(&mut self, s: &Service) -> std::io::Result<Self::Handle>;
    /// True once the process has exited.
    fn exited(&mut self, h: &mut Self::Handle) -> bool;
}

struct Slot<H> {
    service: Service,
    running: Option<(H, Instant)>,
    pause: Duration,
    next_start: Instant,
}

pub struct Supervisor<R: Runner> {
    runner: R,
    slots: Vec<Slot<R::Handle>>,
    pub log: Vec<String>,
}

impl<R: Runner> Supervisor<R> {
    pub fn new(runner: R, services: Vec<Service>, now: Instant) -> Self {
        let slots = services
            .into_iter()
            .map(|service| Slot {
                service,
                running: None,
                pause: FIRST_PAUSE,
                next_start: now,
            })
            .collect();
        Supervisor {
            runner,
            slots,
            log: vec![],
        }
    }

    /// Check every service once: note exits and start what is due.
    pub fn tick(&mut self, now: Instant) {
        for s in &mut self.slots {
            if let Some((h, started)) = &mut s.running {
                if !self.runner.exited(h) {
                    continue;
                }
                let ran = now - *started;
                s.pause = if ran >= HEALTHY_RUN {
                    FIRST_PAUSE
                } else {
                    s.pause
                };
                s.next_start = now + s.pause;
                self.log.push(format!(
                    "{} exited after {}s; restarting in {}s",
                    s.service.name,
                    ran.as_secs(),
                    s.pause.as_secs()
                ));
                s.pause = (s.pause * 2).min(MAX_PAUSE);
                s.running = None;
            }
            if s.running.is_none() && now >= s.next_start {
                match self.runner.start(&s.service) {
                    Ok(h) => {
                        self.log.push(format!("{} started", s.service.name));
                        s.running = Some((h, now));
                    }
                    Err(e) => {
                        self.log
                            .push(format!("{} failed to start: {e}", s.service.name));
                        s.next_start = now + s.pause;
                        s.pause = (s.pause * 2).min(MAX_PAUSE);
                    }
                }
            }
        }
    }

    #[cfg(test)]
    pub fn runner_mut(&mut self) -> &mut R {
        &mut self.runner
    }

    #[cfg(test)]
    pub fn running(&self) -> Vec<&str> {
        self.slots
            .iter()
            .filter(|s| s.running.is_some())
            .map(|s| s.service.name.as_str())
            .collect()
    }
}

/// Real processes.
pub struct Processes;

impl Runner for Processes {
    type Handle = std::process::Child;

    fn start(&mut self, s: &Service) -> std::io::Result<Self::Handle> {
        std::process::Command::new(&s.program)
            .args(&s.args)
            .envs(s.env.iter().map(|(k, v)| (k, v)))
            .spawn()
    }

    fn exited(&mut self, h: &mut Self::Handle) -> bool {
        !matches!(h.try_wait(), Ok(None))
    }
}
