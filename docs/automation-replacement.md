# Transactional replacement on macOS

This experimental inspection feature is for a trusted private working directory on a local macOS filesystem. Use a host built with `inspection`. Run the [two-part report](../examples/automation/bounded/save.rs) from a new private directory with absolute paths to the script and executable.

```sh
host="$PWD/automation/target/release/rustic-auto"
program="$PWD/examples/automation/bounded/save.rs"
(
  umask 077
  cd "$(mktemp -d)" || exit 1
  "$host" inspect "$program" --bounded-output --create report.txt --bounded-stats
  "$host" inspect "$program" --bounded-output --replace report.txt --bounded-stats
)
```

## Authority and lifetime

* Grant exactly one operation on one leaf name in the current directory. The inspection path policy and ordinary grant checks apply. No duplicate grant on the destination and no legacy write grant in this invocation. Existing `write_file` retains its independent semantics.
* `writer_open("report.txt")` acquires a nonblocking exclusive advisory lock on the directory. A second cooperating writer fails immediately. Open before reading the destination. For replacement, `reader_open` on this name uses the original file descriptor and the usual stream budget. Only one reader may be open. Creation requires absence. No read is available in that case.
* `writer_spool(w, spool)` writes each chunk in order to a same-directory temporary opened once with `create_new`. A collision aborts. Each byte spends the shared 16 MiB [output budget](automation-bounded.md). Repeated calls are allowed until sealing. The original is capped at 128 MiB. There are two additional sequential integrity passes over it and one over the temporary.
* `writer_commit(w)` seals the only writer. A second commit, another append, a trap, a nonzero final status or a lost handle without a commit cannot publish. A sealed empty writer requests an empty file. On success the host flushes, sets final permissions, calls `sync_all`, checks length and SHA-256 by rereading, then revalidates the files. An equal digest leaves the original inode intact.
* An existing destination is replaced with a single rename. Creation uses Darwin's exclusive rename through `rustix` with `NOREPLACE`. An unsupported operation fails. Neither path retries. Every open of the target observes the complete old or new version under the stated assumptions. Already open readers retain the old inode.

## Policy and limitations

Require a mode 0700 directory and single-link regular files owned by the effective user and effective group. Reject special bits, file flags, symbolic links, other types and inaccessible targets. The original needs both owner read and write bits and a successful read/write open without truncation. Preserve all nine ordinary permission bits, including 0600, 0644 and 0664. Creation requests 0600 filtered by umask. If owner permissions are masked out, refuse before publication. No chmod runs on the published path.

The host checks extended attributes by descriptor and checks for ACL entries with the local Darwin metadata utility `/bin/ls -ldne` in a cleared environment. Refuse visible ACLs, metadata query errors and listed attributes other than system-managed `com.apple.provenance`. No guarantee covers hidden attributes, provenance, timestamps, inode identity after replacement or metadata beyond the checked subset. No ownership changes are attempted. Other platforms are outside this contract.

Cooperating writers take the same directory lock before observing state. External writers must be excluded by the operator. Device, inode, link count, ownership, mode, size, change and modification times and original bytes are checked again. A noncooperating writer can still change a path or write through an open descriptor after the last check. This is not a compare-and-swap. Avoid automated updates in such directories. The temporary is removed on ordinary failure only if its path still points to this invocation's inode. Cleanup is best effort. A hard kill or failed unlink may leave a private stage. Inspect the directory manually before any recovery.

## Visibility and persistence

Successful completion with `--bounded-stats` reports `writer=unchanged`, `writer=replaced` or `writer=created` on stderr. Without the option normal output remains script-defined. A pre-publication error leaves the destination alone. After publication the host requests directory synchronization. Failure returns an error containing `new file visible, persistence unconfirmed`. A later stdout failure includes the writer state. An abrupt termination can preclude any diagnostic. Inspect the resulting content before taking further action. Never retry automatically.

File and directory synchronization request persistence from the operating system. They do not prove survival of a power failure, controller cache loss or a filesystem fault. See the Rust standard library references for `OpenOptions::create_new`, `File::sync_all`, `std::fs::rename` and the target's open(2), flock(2), fsync(2), fcntl(2) and rename(2) manuals.
