fn main() {
    if build_preview() {
        stdout(text("Preview only. Build sample, copy About.txt, seal and verify Sample.app.\n"));
        return;
    }
    let version = toml_string(read_file("Cargo.toml"), "package", "version");
    let minimum = text("14.0");
    let info = cargo_binary("sample", minimum, false);
    if !equal(json_string(json_key(info, "version")), version) {
        stderr(text("The binary and manifest versions differ.\n"));
        status(2);
        return;
    }
    let identifier = text("org.example.rustic-sample");
    bundle_begin("Sample");
    bundle_field("bundle_id", identifier);
    plist_text("CFBundleIdentifier", identifier);
    plist_text("CFBundleName", text("Sample"));
    plist_text("CFBundleDisplayName", text("Sample"));
    plist_text("CFBundleExecutable", text("sample"));
    plist_text("CFBundlePackageType", text("APPL"));
    plist_text("CFBundleShortVersionString", version);
    plist_text("CFBundleVersion", version);
    plist_text("LSMinimumSystemVersion", minimum);
    plist_bool("NSHighResolutionCapable", true);
    bundle_copy("About.txt", "About.txt");
    bundle_seal();
}
