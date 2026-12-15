use super::{
    defaults::{EVENT_CAPACITY, SOCKET},
    interrupt::Interrupt,
};
use crate::scanner::airscan::defaults::CANCEL_POLL;
use mio::{Events, Interest, Poll, net::TcpStream};
use std::{
    io::{self, Read, Write},
    sync::Arc,
    time::{Duration, Instant},
};
use ureq::unversioned::transport::{
    Buffers, ConnectionDetails, LazyBuffers, NextTimeout, ShutdownHandle, Transport,
};

#[derive(Debug)]
pub(super) struct Socket {
    stream: TcpStream,
    poll: Poll,
    events: Events,
    interrupt: Arc<Interrupt>,
    buffers: LazyBuffers,
}

impl Socket {
    pub(super) fn open(
        stream: std::net::TcpStream,
        details: &ConnectionDetails<'_>,
    ) -> Result<Self, ureq::Error> {
        let poll = Poll::new()?;
        let mut stream = TcpStream::from_std(stream);
        poll.registry()
            .register(&mut stream, SOCKET, Interest::READABLE | Interest::WRITABLE)?;
        let interrupt = Arc::new(Interrupt::new(&poll)?);
        let handle: Arc<dyn ShutdownHandle> = interrupt.clone();
        (details.register_shutdown)(Arc::downgrade(&handle))?;
        let buffers = LazyBuffers::new(
            details.config.input_buffer_size(),
            details.config.output_buffer_size(),
        );
        Ok(Self {
            stream,
            poll,
            events: Events::with_capacity(EVENT_CAPACITY),
            interrupt,
            buffers,
        })
    }

    fn remaining(&self, timeout: NextTimeout, start: Instant) -> Result<Duration, ureq::Error> {
        if self.interrupt.stopped() {
            return Err(io::Error::from(io::ErrorKind::ConnectionAborted).into());
        }
        let left = timeout.after.saturating_sub(start.elapsed());
        if left.is_zero() {
            return Err(ureq::Error::Timeout(timeout.reason));
        }
        Ok(left)
    }

    fn wait(&mut self, left: Duration) -> io::Result<()> {
        // A notification can be stale or for the other direction.
        // Retry the real operation after each wake without extending its deadline.
        match self
            .poll
            .poll(&mut self.events, Some(left.min(CANCEL_POLL)))
        {
            Err(error) if error.kind() == io::ErrorKind::Interrupted => Ok(()),
            result => result,
        }
    }
}

impl Transport for Socket {
    fn buffers(&mut self) -> &mut dyn Buffers {
        &mut self.buffers
    }

    fn transmit_output(&mut self, amount: usize, timeout: NextTimeout) -> Result<(), ureq::Error> {
        let start = Instant::now();
        let mut sent = 0;
        while sent < amount {
            let left = self.remaining(timeout.for_write(), start)?;
            match self.stream.write(&self.buffers.output()[sent..amount]) {
                Ok(0) => return Err(io::Error::from(io::ErrorKind::WriteZero).into()),
                Ok(count) => sent += count,
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => self.wait(left)?,
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                Err(error) => return Err(error.into()),
            }
        }
        Ok(())
    }

    fn await_input(&mut self, timeout: NextTimeout) -> Result<bool, ureq::Error> {
        let start = Instant::now();
        loop {
            let left = self.remaining(timeout.for_read(), start)?;
            match self.stream.read(self.buffers.input_append_buf()) {
                Ok(count) => {
                    self.buffers.input_appended(count);
                    return Ok(count > 0);
                }
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => self.wait(left)?,
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                Err(error) => return Err(error.into()),
            }
        }
    }

    fn is_open(&mut self) -> bool {
        !self.interrupt.stopped()
            && self
                .stream
                .peek(&mut [0])
                .is_err_and(|error| error.kind() == io::ErrorKind::WouldBlock)
    }
}
