// The web app is embedded with include_dir!, which cargo does not track by itself.
fn main() {
    println!("cargo:rerun-if-changed=../../apps/desktop/web");
}
