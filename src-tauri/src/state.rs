use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, RwLock};

use rusqlite::Connection;

use crate::models::staff::Session;

pub struct AppState {
    pub db: Arc<Mutex<Connection>>,
    pub db_path: PathBuf,
    pub session: Arc<RwLock<Option<Session>>>,
    pub data_integrity_ok: Arc<AtomicBool>,
}

impl AppState {
    pub fn new(db: Connection, db_path: PathBuf, data_integrity_ok: bool) -> Self {
        Self {
            db: Arc::new(Mutex::new(db)),
            db_path,
            session: Arc::new(RwLock::new(None)),
            data_integrity_ok: Arc::new(AtomicBool::new(data_integrity_ok)),
        }
    }

    pub fn session(&self) -> Option<Session> {
        self.session.read().ok().and_then(|guard| guard.clone())
    }

    pub fn set_session(&self, session: Option<Session>) {
        if let Ok(mut guard) = self.session.write() {
            *guard = session;
        }
    }

    pub fn data_integrity_ok(&self) -> bool {
        self.data_integrity_ok.load(Ordering::SeqCst)
    }

    pub fn set_data_integrity_ok(&self, ok: bool) {
        self.data_integrity_ok.store(ok, Ordering::SeqCst);
    }
}
