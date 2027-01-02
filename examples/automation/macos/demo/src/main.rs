fn main() {
    if std::env::args().nth(1).as_deref() == Some("--release-info") {
        println!(r#"{{"version":"{}"}}"#, env!("CARGO_PKG_VERSION"));
    } else {
        println!("Sample application");
    }
}
