# wchisp

The Disled app updates the lamp firmware with wchisp, a flasher for WCH
microcontrollers by the ch32-rs project
(<https://github.com/ch32-rs/wchisp>). It is a separate program, installed
next to the Disled app, which runs it; it is not linked with the app.

wchisp is free software under the GNU General Public License, version 2:
see `LICENSE`, next to this file. It comes with no warranty.

**Source.** `wchisp-X.Y.Z-source.tar.gz`, attached to every Disled app
release (<https://github.com/Oui-Dev/Disled/releases>), is the crates.io
package of wchisp that the release workflow builds, unchanged. X.Y.Z is the
version of wchisp, held by the file `VERSION` that goes with `LICENSE`. Its
`Cargo.lock` pins the libraries compiled into wchisp, published on
<https://crates.io>; among them libusb (in `libusb1-sys`), under the GNU
Lesser General Public License, version 2.1 or later.

**Build.** `cargo install wchisp@X.Y.Z --locked`, with
`RUSTFLAGS="-C target-feature=+crt-static"` on Windows.
