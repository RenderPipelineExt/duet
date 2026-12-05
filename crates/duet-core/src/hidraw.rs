use std::{
    ffi::c_void,
    fs::{File, OpenOptions},
    io::{self, Read, Write},
    path::Path,
    time::Duration,
};

use rustix::{
    event::{PollFd, PollFlags, Timespec, poll},
    io::Errno,
    ioctl::{Direction, Ioctl, IoctlOutput, Opcode, ioctl, opcode},
};

use crate::error::{Error, Result};

#[derive(Debug)]
pub struct HidRaw {
    file: File,
}

struct GetFeature<'a> {
    buf: &'a mut [u8],
}

unsafe impl Ioctl for GetFeature<'_> {
    type Output = usize;

    const IS_MUTATING: bool = true;

    fn opcode(&self) -> Opcode {
        opcode::from_components(Direction::ReadWrite, b'H', 0x07, self.buf.len())
    }

    fn as_ptr(&mut self) -> *mut c_void {
        self.buf.as_mut_ptr().cast()
    }

    unsafe fn output_from_ptr(out: IoctlOutput, _: *mut c_void) -> rustix::io::Result<usize> {
        Ok(out as usize)
    }
}

impl HidRaw {
    pub fn open(path: &Path) -> Result<Self> {
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .open(path)
            .map_err(|source| Error::Open {
                path: path.to_owned(),
                source,
            })?;

        Ok(Self { file })
    }

    pub fn read_timeout(&self, buf: &mut [u8], timeout: Duration) -> Result<Option<usize>> {
        let timeout = Timespec::try_from(timeout).unwrap_or(Timespec {
            tv_sec: i64::MAX,
            tv_nsec: 0,
        });
        let mut fds = [PollFd::new(&self.file, PollFlags::IN)];

        match poll(&mut fds, Some(&timeout)) {
            Ok(0) | Err(Errno::INTR) => return Ok(None),
            Ok(_) => {}
            Err(errno) => return Err(Error::Poll(errno)),
        }
        if fds[0]
            .revents()
            .intersects(PollFlags::HUP | PollFlags::ERR | PollFlags::NVAL)
        {
            return Err(Error::Disconnected);
        }

        match (&self.file).read(buf) {
            Ok(0) => Err(Error::Disconnected),
            Ok(len) => Ok(Some(len)),
            Err(error) if is_disconnect(&error) => Err(Error::Disconnected),
            Err(error) => Err(Error::Read(error)),
        }
    }

    pub fn write(&self, report: &[u8]) -> Result<()> {
        match (&self.file).write_all(report) {
            Ok(()) => Ok(()),
            Err(error) if is_disconnect(&error) => Err(Error::Disconnected),
            Err(error) => Err(Error::Write(error)),
        }
    }

    pub fn get_feature(&self, report_id: u8, len: usize) -> Result<Vec<u8>> {
        let mut buf = vec![0; len];
        buf[0] = report_id;

        let read = unsafe { ioctl(&self.file, GetFeature { buf: &mut buf }) }
            .map_err(|source| Error::FeatureReport { report_id, source })?;
        if read < len {
            return Err(Error::ShortReport {
                report_id,
                expected: len,
                got: read,
            });
        }

        Ok(buf)
    }
}

pub(crate) fn is_disconnect(error: &io::Error) -> bool {
    matches!(
        error.raw_os_error().map(Errno::from_raw_os_error),
        Some(Errno::NODEV | Errno::IO | Errno::PIPE)
    )
}
