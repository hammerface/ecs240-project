//! Runtime library for compiled Messy programs.
//!
//! Planned (see the proposal, Section 4.3): a mailbox per process (a queue
//! behind a mutex, with a condition variable so `receive` can sleep), `send`
//! and `receive` for generated code to call, and spawning each process on
//! its own thread.
