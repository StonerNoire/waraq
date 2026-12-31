//! What differs from one operating system to the next.
#[cfg(windows)] mod windows;
#[cfg(windows)] pub use windows::*;
#[cfg(not(windows))] mod unix;
#[cfg(not(windows))] pub use unix::*;
