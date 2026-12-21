//! Kapan dan bagaimana kurs diperbarui. Tidak bergantung pada UI sehingga bisa diuji.
//!
//! Aturan: kurs lama tidak pernah dibuang. Bila pembaruan gagal, tabel tersimpan tetap
//! dipakai dan statusnya menjadi `Failed`.

use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::Arc;

use chrono::{DateTime, Duration, Utc};

use super::fetch::{self, FailKind, FetchError, RateSource};
use super::{RateStatus, RateTable, RatesState};

/// Kurs lebih lama dari ini dianggap perlu diperbarui (bila pembaruan otomatis aktif).
pub const REFRESH_AFTER: Duration = Duration::hours(6);
/// Setelah satu percobaan (berhasil atau gagal), jangan otomatis mencoba lagi sebelum ini.
pub const RETRY_AFTER: Duration = Duration::minutes(15);

type Answer = Result<RateTable, FetchError>;

pub struct RateSync {
    source: Arc<dyn RateSource>,
    pending: Option<Receiver<Answer>>,
    /// Pembaruan yang sedang berjalan diminta pengguna (untuk memberi notifikasi).
    pub manual: bool,
}

impl RateSync {
    pub fn new(source: Arc<dyn RateSource>) -> Self {
        Self {
            source,
            pending: None,
            manual: false,
        }
    }

    pub fn is_updating(&self) -> bool {
        self.pending.is_some()
    }

    /// Perlu memperbarui otomatis sekarang?
    pub fn due(&self, auto_update: bool, state: &RatesState, now: DateTime<Utc>) -> bool {
        if !auto_update || self.is_updating() {
            return false;
        }
        let waited_enough = state.last_attempt.is_none_or(|t| now - t >= RETRY_AFTER);
        let stale = state
            .table
            .as_ref()
            .is_none_or(|t| now - t.fetched_at >= REFRESH_AFTER);
        waited_enough && stale
    }

    /// Mulai mengambil kurs di thread terpisah. Tidak melakukan apa-apa bila sudah berjalan.
    pub fn start(
        &mut self,
        ctx: &egui::Context,
        state: &mut RatesState,
        manual: bool,
        now: DateTime<Utc>,
    ) {
        if self.is_updating() {
            return;
        }
        self.pending = Some(fetch::spawn(self.source.clone(), ctx.clone()));
        self.manual = manual;
        state.status = RateStatus::Updating;
        state.last_attempt = Some(now);
    }

    /// Ambil hasil bila sudah siap. Pada keberhasilan, tabel baru langsung menggantikan yang
    /// lama; pada kegagalan, tabel lama tetap. `Some(..)` berarti pembaruan baru saja selesai.
    pub fn poll(&mut self, state: &mut RatesState) -> Option<Result<(), FetchError>> {
        let rx = self.pending.as_ref()?;
        let answer = match rx.try_recv() {
            Ok(answer) => answer,
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => Err(FetchError {
                kind: FailKind::Network,
                detail: "fetch thread ended without an answer".into(),
            }),
        };
        self.pending = None;
        Some(match answer {
            Ok(table) => {
                state.table = Some(table);
                state.status = RateStatus::Updated;
                Ok(())
            }
            Err(e) => {
                state.status = RateStatus::Failed(e.clone());
                Err(e)
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration as Wait, Instant};

    use super::*;
    use crate::currency::fetch::testing::{network_error, FakeSource};
    use crate::currency::rates::testing::sample_table;
    use crate::currency::Currency;

    fn now() -> DateTime<Utc> {
        "2026-12-20T09:00:00Z".parse().unwrap()
    }

    fn table_from(hours_ago: i64) -> RateTable {
        let mut t = sample_table();
        t.fetched_at = now() - Duration::hours(hours_ago);
        t
    }

    fn sync_with(answers: Vec<Answer>) -> RateSync {
        RateSync::new(Arc::new(FakeSource::new(answers)))
    }

    fn wait(sync: &mut RateSync, state: &mut RatesState) -> Result<(), FetchError> {
        let deadline = Instant::now() + Wait::from_secs(5);
        loop {
            if let Some(result) = sync.poll(state) {
                return result;
            }
            assert!(Instant::now() < deadline, "no answer from the fetch thread");
            std::thread::sleep(Wait::from_millis(5));
        }
    }

    #[test]
    fn due_only_when_enabled_stale_and_not_retried_recently() {
        let sync = sync_with(vec![]);
        let none = RatesState::new(None);
        assert!(sync.due(true, &none, now()));
        assert!(
            !sync.due(false, &none, now()),
            "auto update is switched off"
        );

        let fresh = RatesState::new(Some(table_from(1)));
        assert!(!sync.due(true, &fresh, now()));
        let stale = RatesState::new(Some(table_from(7)));
        assert!(sync.due(true, &stale, now()));

        let mut retried = RatesState::new(Some(table_from(7)));
        retried.last_attempt = Some(now() - Duration::minutes(5));
        assert!(
            !sync.due(true, &retried, now()),
            "too soon after the last attempt"
        );
        retried.last_attempt = Some(now() - Duration::minutes(16));
        assert!(sync.due(true, &retried, now()));
    }

    #[test]
    fn successful_update_replaces_rates_and_sets_status() {
        let mut fresh = table_from(0);
        fresh.rates.insert(Currency::Idr, 17_000.0);
        let mut sync = sync_with(vec![Ok(fresh.clone())]);
        let mut state = RatesState::new(Some(table_from(10)));
        let ctx = egui::Context::default();
        sync.start(&ctx, &mut state, false, now());
        assert_eq!(state.status, RateStatus::Updating);
        assert!(sync.is_updating());
        assert!(
            !sync.due(true, &state, now()),
            "never starts two updates at once"
        );
        assert_eq!(wait(&mut sync, &mut state), Ok(()));
        assert_eq!(state.status, RateStatus::Updated);
        assert_eq!(state.table, Some(fresh));
        assert!(!sync.is_updating());
        assert_eq!(state.last_attempt, Some(now()));
    }

    #[test]
    fn failed_update_keeps_the_saved_rates_and_reports_why() {
        let old = table_from(10);
        let mut sync = sync_with(vec![Err(network_error())]);
        let mut state = RatesState::new(Some(old.clone()));
        sync.start(&egui::Context::default(), &mut state, true, now());
        assert!(sync.manual);
        let err = wait(&mut sync, &mut state).unwrap_err();
        assert_eq!(err.kind, FailKind::Network);
        assert_eq!(state.table, Some(old), "saved rates stay in use");
        assert_eq!(state.status, RateStatus::Failed(err));
        // Percobaan otomatis berikutnya menunggu, tidak langsung menghantam server lagi.
        assert!(!sync.due(true, &state, now() + Duration::minutes(1)));
        assert!(sync.due(true, &state, now() + Duration::minutes(16)));
    }

    #[test]
    fn failure_without_any_saved_rates_leaves_none() {
        let mut sync = sync_with(vec![]);
        let mut state = RatesState::new(None);
        sync.start(&egui::Context::default(), &mut state, false, now());
        assert!(wait(&mut sync, &mut state).is_err());
        assert_eq!(state.table, None);
    }

    #[test]
    fn starting_again_while_updating_does_nothing() {
        let mut sync = sync_with(vec![Ok(table_from(0))]);
        let mut state = RatesState::new(None);
        let ctx = egui::Context::default();
        sync.start(&ctx, &mut state, false, now());
        sync.start(&ctx, &mut state, true, now() + Duration::minutes(1));
        assert!(!sync.manual, "second start was ignored");
        assert_eq!(state.last_attempt, Some(now()));
        assert!(wait(&mut sync, &mut state).is_ok());
        assert!(sync.poll(&mut state).is_none(), "result is delivered once");
    }
}
