//! Kill then wait, on every path out.

use std::process::Child;

pub(crate) struct ReapOnDrop(pub(crate) Child);

impl ReapOnDrop {
    pub(crate) fn kill_then_wait(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

impl Drop for ReapOnDrop {
    fn drop(&mut self) {
        self.kill_then_wait();
    }
}
