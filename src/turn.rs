//! Only one wallpaper at a time, where the system has no service manager. Whoever draws keeps a file locked, and the
//! system unlocks it even if the program dies.
use crate::platform::{Files, Os};
use std::{fs::{self, File, TryLockError}, path::{Path, PathBuf}, thread, time::Duration};

pub struct Turn {
    _lock: File,
    stop: PathBuf,
}

fn lock(dir: &Path) -> PathBuf {
    dir.join("vitral.lock")
}

/// Whoever creates it asks the wallpaper to turn off.
fn stop_file(dir: &Path) -> PathBuf {
    dir.join("vitral.stop")
}

fn dir() -> PathBuf {
    Os::runtime().unwrap_or_else(std::env::temp_dir)
}

impl Turn {
    pub fn take() -> Result<Self, String> {
        Self::take_in(&dir())
    }

    fn take_in(dir: &Path) -> Result<Self, String> {
        let file = File::options().create(true).append(true).open(lock(dir)).map_err(|e| format!("{}: {e}", lock(dir).display()))?;
        // The panel locks it for an instant when it looks: it is worth trying again.
        for _ in 0..5 {
            if file.try_lock().is_ok() {
                let stop = stop_file(dir);
                let _ = fs::remove_file(&stop);
                return Ok(Turn { _lock: file, stop });
            }
            thread::sleep(Duration::from_millis(20));
        }
        Err(tr!("the wallpaper is already on").into())
    }

    pub fn asked_to_stop(&self) -> bool {
        self.stop.exists()
    }

    /// Whether a wallpaper is running.
    pub fn taken() -> bool {
        taken_in(&dir())
    }

    /// Asks it to turn off, and waits for it.
    pub fn stop() -> Result<(), String> {
        let dir = dir();
        if !taken_in(&dir) {
            return Ok(());
        }
        fs::write(stop_file(&dir), "").map_err(|e| e.to_string())?;
        for _ in 0..60 {
            if !taken_in(&dir) {
                return Ok(());
            }
            thread::sleep(Duration::from_millis(50));
        }
        Err(tr!("the wallpaper did not turn off").into())
    }
}

fn taken_in(dir: &Path) -> bool {
    File::open(lock(dir)).is_ok_and(|f| matches!(f.try_lock_shared(), Err(TryLockError::WouldBlock)))
}

impl Drop for Turn {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.stop);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_at_a_time() {
        let dir = std::env::temp_dir().join(format!("vitral-turn-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        assert!(!taken_in(&dir));
        let turn = Turn::take_in(&dir).unwrap();
        assert!(taken_in(&dir) && Turn::take_in(&dir).is_err() && !turn.asked_to_stop());
        fs::write(stop_file(&dir), "").unwrap();
        assert!(turn.asked_to_stop());
        drop(turn);
        // A request that came late does not turn off the next one.
        fs::write(stop_file(&dir), "").unwrap();
        assert!(!taken_in(&dir) && !Turn::take_in(&dir).unwrap().asked_to_stop());
        fs::remove_dir_all(&dir).unwrap();
    }
}
