# Micc
Native Rust for Windows with CPAL shared mode and Win32 GDI. Keep audio processing separate from UI, file access and decoding. Never automatically transmit on startup. Preserve the idle working set target of 5-15 MB.
Run cargo fmt --check, cargo test --release and cargo build --release. The ignored hardware test needs SteelSeries headphones and microphone plus VB-CABLE. Verify the release UI at desktop DPI.
