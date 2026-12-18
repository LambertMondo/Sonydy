//! One player per graphical session, even under dbus-run-session.
use std::os::unix::{ffi::OsStrExt, fs::FileTypeExt};
use std::os::unix::net::UnixDatagram;
use std::{ffi::OsStr, fs::File, io, path::{Path, PathBuf}};

// Keep each selection atomic. Larger requests use the D-Bus fallback.
const MAX_MESSAGE: usize = 192 * 1024;

pub struct Activation {
    socket: UnixDatagram,
    buffer: Vec<u8>,
    _lock: File,
}

impl Activation {
    /// The kernel releases the lock, even after a crash.
    pub fn bind(runtime: &Path, files: &[PathBuf]) -> io::Result<Option<Self>> {
        let lock = File::options()
            .create(true)
            .write(true)
            .truncate(false)
            .open(runtime.join("sonydy.lock"))?;
        let path = runtime.join("sonydy.sock");
        let mut message = if files.is_empty() {
            b"raise".to_vec()
        } else {
            b"open".to_vec()
        };
        for file in files {
            message.push(0);
            message.extend_from_slice(file.as_os_str().as_bytes());
        }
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
                        buffer: vec![0; MAX_MESSAGE + 1],
                        _lock: lock,
                    }));
                }
                Err(std::fs::TryLockError::WouldBlock) => {
                    let client = UnixDatagram::unbound()?;
                    client.set_nonblocking(true)?;
                    if message.len() > MAX_MESSAGE {
                        return Err(io::ErrorKind::InvalidInput.into());
                    }
                    match client.send_to(&message, &path) {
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

    /// An empty list means a regular launcher activation.
    pub fn receive(&mut self) -> Option<Vec<PathBuf>> {
        while let Ok(n) = self.socket.recv(&mut self.buffer) {
            let data = &self.buffer[..n];
            if data == b"raise" {
                return Some(Vec::new());
            }
            if n <= MAX_MESSAGE
                && let Some(raw) = data.strip_prefix(b"open\0")
            {
                let files = raw
                    .split(|&byte| byte == 0)
                    .map(|bytes| PathBuf::from(OsStr::from_bytes(bytes)))
                    .filter(|path| path.is_absolute())
                    .collect();
                return Some(files);
            }
        }
        None
    }
}

#[test]
fn activation_survives_relaunch_and_stale_socket() {
    let dir = tempfile::tempdir().unwrap();
    let launch = |files: &[PathBuf]| Activation::bind(dir.path(), files).unwrap();
    let mut owner = launch(&[]).unwrap();
    assert!(owner.receive().is_none());
    assert!(launch(&[]).is_none());
    assert_eq!(owner.receive(), Some(Vec::new()));
    let files = [
        PathBuf::from("/Music/été 1.mp3"),
        PathBuf::from(OsStr::from_bytes(b"/music/\xff\n.flac")),
    ];
    assert!(launch(&files).is_none());
    assert_eq!(owner.receive().unwrap(), files);
    assert!(owner.receive().is_none());
    drop(owner);
    // Another parallel test can briefly inherit the descriptor between fork and exec.
    for _ in 0..50 {
        if launch(&[]).is_some() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("Could not reclaim the stale socket");
}
