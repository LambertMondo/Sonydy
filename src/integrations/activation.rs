//! Même session graphique, même lecteur, y compris sous dbus-run-session.
use std::os::unix::fs::FileTypeExt;
use std::{fs::File, io, os::unix::net::UnixDatagram, path::Path};

pub struct Activation {
    socket: UnixDatagram,
    _lock: File,
}

impl Activation {
    /// Le verrou est libéré par le noyau, même après un crash.
    pub fn bind(runtime: &Path) -> io::Result<Option<Self>> {
        let lock = File::options()
            .create(true)
            .write(true)
            .truncate(false)
            .open(runtime.join("sonydy.lock"))?;
        let path = runtime.join("sonydy.sock");
        for _ in 0..50 {
            match lock.try_lock() {
                Ok(()) => {
                    match path.symlink_metadata() {
                        Ok(meta) if meta.file_type().is_socket() => std::fs::remove_file(&path)?,
                        Ok(_) => return Err(io::ErrorKind::AlreadyExists.into()),
                        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                        Err(e) => return Err(e),
                    }
                    let socket = UnixDatagram::bind(path)?;
                    socket.set_nonblocking(true)?;
                    return Ok(Some(Self {
                        socket,
                        _lock: lock,
                    }));
                }
                Err(std::fs::TryLockError::WouldBlock) => {
                    let client = UnixDatagram::unbound()?;
                    client.set_nonblocking(true)?;
                    match client.send_to(b"raise", &path) {
                        Ok(_) => return Ok(None),
                        Err(e)
                            if matches!(
                                e.kind(),
                                io::ErrorKind::NotFound
                                    | io::ErrorKind::ConnectionRefused
                                    | io::ErrorKind::WouldBlock
                            ) =>
                        {
                            std::thread::sleep(std::time::Duration::from_millis(20));
                        }
                        Err(e) => return Err(e),
                    }
                }
                Err(std::fs::TryLockError::Error(e)) => return Err(e),
            }
        }
        Err(io::ErrorKind::TimedOut.into())
    }

    pub fn requested(&self) -> bool {
        let mut buf = [0; 6];
        let mut raise = false;
        for _ in 0..32 {
            let Ok(n) = self.socket.recv(&mut buf) else {
                break;
            };
            raise |= &buf[..n] == b"raise";
        }
        raise
    }
}

#[test]
fn activation_survives_relaunch_and_stale_socket() {
    let dir = tempfile::tempdir().unwrap();
    let launch = || Activation::bind(dir.path()).unwrap();
    let owner = launch().unwrap();
    assert!(!owner.requested());
    assert!(launch().is_none());
    assert!(owner.requested());
    assert!(!owner.requested());
    drop(owner);
    assert!(launch().is_some());
}
