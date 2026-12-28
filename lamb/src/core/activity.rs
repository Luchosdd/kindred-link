use std::collections::VecDeque;
use std::sync::RwLock;
use tokio::sync::watch;

pub const MAX_ACTIVITY_ENTRIES: usize = 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActivityOutcome {
    Info,
    Ok,
    Fail,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActivityEntry {
    pub time_hm: String,
    pub text: String,
    pub outcome: ActivityOutcome,
}

impl ActivityEntry {
    pub fn format_line(&self) -> String {
        match self.outcome {
            ActivityOutcome::Info => format!("{} · {}", self.time_hm, self.text),
            ActivityOutcome::Ok => format!("{} · {} ✓", self.time_hm, self.text),
            ActivityOutcome::Fail => format!("{} · {} ✕", self.time_hm, self.text),
        }
    }
}

/// Ring buffer en memoria de los últimos movimientos (sin persistencia en disco
/// ni nombres ocultos de Ranked).
pub struct ActivityLog {
    entries: RwLock<VecDeque<ActivityEntry>>,
    tx: watch::Sender<u64>,
}

impl ActivityLog {
    pub fn new() -> Self {
        let (tx, _) = watch::channel(0u64);
        Self {
            entries: RwLock::new(VecDeque::with_capacity(MAX_ACTIVITY_ENTRIES)),
            tx,
        }
    }

    pub fn push(&self, text: impl Into<String>, outcome: ActivityOutcome) {
        self.push_at(local_time_hm(), text.into(), outcome);
    }

    pub fn push_at(&self, time_hm: String, text: String, outcome: ActivityOutcome) {
        let clean: String = text.trim().chars().take(72).collect();
        if clean.is_empty() {
            return;
        }
        if let Ok(mut guard) = self.entries.write() {
            guard.push_front(ActivityEntry {
                time_hm,
                text: clean,
                outcome,
            });
            while guard.len() > MAX_ACTIVITY_ENTRIES {
                guard.pop_back();
            }
        }
        self.tx.send_modify(|seq| {
            *seq = seq.saturating_add(1);
        });
    }

    pub fn snapshot(&self) -> Vec<ActivityEntry> {
        self.entries
            .read()
            .map(|g| g.iter().cloned().collect())
            .unwrap_or_default()
    }

    pub fn subscribe(&self) -> watch::Receiver<u64> {
        self.tx.subscribe()
    }
}

#[cfg(windows)]
fn local_time_hm() -> String {
    #[repr(C)]
    struct SystemTime {
        year: u16,
        month: u16,
        day_of_week: u16,
        day: u16,
        hour: u16,
        minute: u16,
        second: u16,
        milliseconds: u16,
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GetLocalTime(lp_system_time: *mut SystemTime);
    }

    let mut st = SystemTime {
        year: 0,
        month: 0,
        day_of_week: 0,
        day: 0,
        hour: 0,
        minute: 0,
        second: 0,
        milliseconds: 0,
    };
    unsafe {
        GetLocalTime(&mut st);
    }
    format!("{:02}:{:02}", st.hour, st.minute)
}

#[cfg(not(windows))]
fn local_time_hm() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let mins_in_day = (secs / 60) % (24 * 60);
    format!("{:02}:{:02}", mins_in_day / 60, mins_in_day % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_latest_entries_within_ring_buffer_and_formats_outcomes() {
        let log = ActivityLog::new();
        log.push_at("18:45".into(), "Dispositivo vinculado (Android · Brave)".into(), ActivityOutcome::Info);
        log.push_at("18:48".into(), "Wolf: buscar partida".into(), ActivityOutcome::Ok);
        log.push_at("18:49".into(), "Wolf: ban Blitzcrank".into(), ActivityOutcome::Fail);

        let snap = log.snapshot();
        assert_eq!(snap.len(), 3);
        assert_eq!(snap[0].format_line(), "18:49 · Wolf: ban Blitzcrank ✕");
        assert_eq!(snap[1].format_line(), "18:48 · Wolf: buscar partida ✓");
        assert_eq!(
            snap[2].format_line(),
            "18:45 · Dispositivo vinculado (Android · Brave)"
        );

        for i in 0..25 {
            log.push_at("19:00".into(), format!("evento {i}"), ActivityOutcome::Info);
        }
        let capped = log.snapshot();
        assert_eq!(capped.len(), MAX_ACTIVITY_ENTRIES);
        assert_eq!(capped[0].text, "evento 24");
    }
}
