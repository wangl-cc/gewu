#![allow(clippy::unwrap_used)]

// The native benchmark owns main. Use libtest here to run its simulated window tests.
include!("../benches/ui/main.rs");
