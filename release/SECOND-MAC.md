# Check Rustic Automation 0.2.0 rc2 on a second Mac

Obtain the expected SHA-256 of `rustic-auto-0.2.0-rc2-second-mac.tar.gz`
through an independent trusted channel. Before opening the kit, compare
that value with the output of `shasum -a 256` on the archive. Stop on any
mismatch. Internal checksums alone cannot authenticate a kit.

Extract into a new directory. Use a native Apple Silicon terminal with
Python 3.11 or newer, Rust and Cargo 1.85.0, Rust copyright files, and
Apple command line tools already installed. No dependency download or
installation is needed. Match the exact versions in `manifest.json` for
a byte comparison. The reference has an ad hoc local signature only.
If macOS blocks execution, stop and report that fact. Keep its protections enabled.

From the extracted `second-mac` directory verify all six entries, including
the launcher, before running it. Stop if any entry fails.

```sh
shasum -a 256 -c SHA256SUMS && python3 -ISB verify_mac.py
```

The launcher checks the manifest, both archives and their member names,
rebuilds in a new temporary directory and runs both hosts. It checks the
CSV result, a changed reading, a malformed row, exact integers and profile
refusals. It removes its temporary tree and writes `report.json` in the
current directory. Move an old report before repeating. The tool sends nothing.

Exit 0 means matching tools, results and bytes. Exit 1 requires review.
`functional-only` means the examples passed under a different environment.
`different` includes the first differing byte, counted from zero. A failed
preflight can stop before a report is written. Return only the JSON through
an authorized channel, together with independent confirmation of which Mac
ran the test. The report expires after 30 days. On the originating Mac, use
`python3 -ISB verify_mac.py compare /path/to/report.json` in the trusted kit.
