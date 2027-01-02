# Rustic Automation 0.2.0 for Apple Silicon

This local rc1 build targets macOS 11 or later on arm64. It has an ad hoc
signature for local testing. It has no Developer ID signature or notarization.
Respect macOS launch checks. If launch is blocked, stop and record the reason.

From the extracted directory, run the included two-row CSV report.

```sh
./bin/rustic-auto run examples/automation/report.rs < examples/automation/quick.csv
```

The program prints `{"count":2,"total":27}` and a newline. Edit 17 to 19 in
`quick.csv` and repeat for `{"count":2,"total":29}`. The script needs no
compiler, Python or Node.js. The malformed input in `invalid.csv` gives
`expected station,integer` on stderr and status 2.

Run `./bin/rustic-auto --help` for options. AST is the default. Select
`--engine bytecode` explicitly. BigInt and the sequential input reader
are compiled in. A trusted script starts with streams and arguments only.
Use a private working directory and grant distinct leaf names with
`--read`, `--stream` or `--write`. A write can overwrite an existing file.
Exclude other writers. Inputs and outputs are bounded. The source guide
covers quotas and failure behavior. Inspection, build tools, collection
transfers and experimental writers are unavailable here.

`REVISION` and `BUILD.json` identify this build. Check `SHA256SUMS` from
this directory with `shasum -a 256 -c SHA256SUMS` after authenticating the
archive separately. The source kit includes the full guides and tests.
See NOTICE, LICENSE-MIT, LICENSE-APACHE and THIRD-PARTY.txt for credits.
