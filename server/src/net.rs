//! 非阻塞 UDP 封装。

use std::io;
use std::net::{SocketAddr, ToSocketAddrs, UdpSocket};

pub struct UdpSocketNonBlocking {
    inner: UdpSocket,
}

impl UdpSocketNonBlocking {
    pub fn bind(addr: impl ToSocketAddrs) -> io::Result<Self> {
        let inner = UdpSocket::bind(addr)?;
        inner.set_nonblocking(true)?;
        // 增大缓冲，降低突发丢包概率（具体效果因 OS 而异）
        let _ = inner.set_recv_buffer_size(1 << 20);
        let _ = inner.set_send_buffer_size(1 << 20);
        Ok(Self { inner })
    }

    pub fn recv_from(&self, buf: &mut [u8]) -> io::Result<(usize, SocketAddr)> {
        self.inner.recv_from(buf)
    }

    pub fn send_to(&self, buf: &[u8], addr: SocketAddr) -> io::Result<usize> {
        self.inner.send_to(buf, addr)
    }
}
