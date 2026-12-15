use mio::Token;

pub(super) const SOCKET: Token = Token(0);
pub(super) const STOP: Token = Token(1);
pub(super) const EVENT_CAPACITY: usize = 2;
