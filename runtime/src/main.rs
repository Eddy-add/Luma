#![cfg_attr(windows, windows_subsystem = "windows")]
#[cfg(windows)]
mod recovery;
#[cfg(windows)]
mod session;
#[cfg(windows)]
fn main() {
    session::main()
}
#[cfg(not(windows))]
fn main() {
    eprintln!("Luma requires Windows 11 x64.")
}
