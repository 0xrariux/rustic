# Rustic 0.1.0 release checklist

Use `main` for current development. It starts from a snapshot with the
seed toolchain under `bootstrap/`. The [v0.1.0 tag](https://github.com/0xrariux/rustic/releases/tag/v0.1.0)
preserves the original release commit and its history.

To check the published archive from the repository root, run
`python3 release/check_archive.py v0.1.0`. The check uses the thermostat
example and benchmark table from the tagged README.

The checklist below records the original [release process](v0.1.0.md).
It uses historical branch names such as `release/0.1.0`. You only need
the tag to verify the archive. The public repository is
[0xrariux/rustic](https://github.com/0xrariux/rustic).
Use a fresh tag for each new release. Keep published tags on the commit
that passed validation.

## Evidence and scope

| Item | Evidence |
| --- | --- |
| Engine sources | `db9a92c5907733d3d2cdad910764e37b5d4dadeb`, delivered at `ade375ab097947070e3488e316ec43e2092e0e27` |
| Harness and results | `47759786466fa48ae2926fff5a98358a8487ab8f` and `e86621cfbf0bf2bb03aff88d41fb7875992b6d5b` |
| Candidate code and host example | The matrix covers the package metadata and [embedding example](../examples/embed.rs) in this tree. The release archive is tested separately after adding the documentation and visuals. |
| Stable test matrix | macOS ARM64, Rust 1.100.0. Debug and release, default and no default features, each with and without bytecode. Each AST run passed 224 tests, each dual-engine run passed 260. Two ignored long tests passed separately in all eight combinations. |
| Minimum Rust | Rust 1.74.0 debug tests passed for all four feature combinations, with the same counts. The host example also ran on 1.74.0. |
| Fixtures | Point checks 42. The differential tests cover 1,590 HVAC entries and 340 wide arithmetic cases. Both engines and native Rust check the seven error cases. |
| Static and host checks | No added Clippy diagnostics against the [M5 audit](../docs/m5/audit.log). Existing counts are 45 for AST and 46 with bytecode. Self regeneration matched. The host C image check passed, including 13 reference and seven chain comparisons. |
| Linux AMD64 | The [earlier complete seed run](../docs/m5/linux-m5.log) at `db9a92c` ended with `BOOTSTRAP_STATUS=0`. Check the test and bootstrap jobs for the exact release commit in [GitHub Actions](https://github.com/0xrariux/rustic/actions/workflows/ci.yml). |
| Comparative data | The original two 21-block campaigns are preserved. The release version changes package metadata, including the path dependency's lock entry. The release adapters reproduce all recorded results and traces. No new timings were spliced into the study. |

The full source archive includes third-party bootstrap tools under their
original terms and the two OFL fonts. The core manifest keeps `publish = false`.
The isolated benchmark has a separate lockfile. The [workflow](../.github/workflows/ci.yml)
runs on pull requests and pushes, including tag pushes. It uses read-only
contents permission and has test and Linux bootstrap jobs. There is no
release or registry upload job.

## Local checks

Run the following on the tree being considered for delivery. The local
protocol assumes a full Git checkout with the historical branches, Python 3,
a C toolchain, rustfmt, Clippy and Rust 1.74.0 available to rustup. It also
accepts a separate rustup home in `target/toolchains`. Run the Linux seed
job in a clean Linux AMD64 checkout if the engine, bootstrap inputs, toolchain
options or scripts change.

```sh
git status --short --branch
git diff --check e86621c HEAD
git diff --exit-code db9a92c v0.1.0 -- src self scripts ':(glob)*-boot/**' tests .cargo .github
cargo metadata --no-deps --format-version 1 --locked
sh scripts/check-m4.sh
cargo test --workspace --locked --release --no-default-features
cargo test --workspace --locked --release --no-default-features --features bytecode
cargo clippy --locked --all-targets
cargo clippy --locked --all-targets --features bytecode
python3 release/check_archive.py v0.1.0
(cd benchmarks/competitive && python3 -m unittest -v test_analysis)
python3 benchmarks/competitive/check_delivery.py
```

`release/check_archive.py` extracts the specified Git tree (HEAD by default)
to temporary storage. It checks the logo, links, paired benchmark figures,
thermostat example and CLI commands. It also edits the temporary rule and
reruns the host without recompiling. Test the public clone and Git dependency
from a clean directory once the tag is available.
Use Python 3.10 or later. To repeat the entire feature and long-test matrix,
run these additional commands in a checkout with the minimum compiler installed.

```sh
for features in "" "--features bytecode" "--no-default-features" "--no-default-features --features bytecode"
do
    cargo +1.74.0 test --locked --workspace $features || exit 1
    for profile in "" "--release"
    do
        cargo test --locked --workspace $profile $features || exit 1
        cargo test --locked $profile $features fuzz_soak -- --ignored || exit 1
    done
done
```

On the benchmark Mac, `python3 benchmarks/competitive/check_delivery.py --parity`
rebuilds the adapters separately and checks the release package against the
archived output and trace records. Follow the [brand checks](../design/brand/README.md)
to reopen the Blender file. Neither step is required to build Rustic.

## After explicit authorization only

**Stop here during preparation.** Integration, remote configuration, pushing,
tagging, opening a draft and changing the social preview are separate actions.
Review repository visibility, commit author metadata and the history before
making any remote public. The release tree omits local machine paths from
historical logs. Earlier commits retain those paths and the original author
metadata, since the history is preserved.

### 1. Confirm the GitHub destination and check the tag

Set `REPO` to the approved GitHub owner and repository, in `owner/repository`
form. Verify both fetch and push URLs for `origin` against that destination.
If it is missing, add it only after confirming the URL and permission. Leave
`upstream` unchanged. Run the following in a POSIX shell and stop on any error.

```sh
set -eu
: "${REPO:?Set REPO to the approved GitHub owner/repository}"
gh repo view "$REPO" --json nameWithOwner,url,visibility,defaultBranchRef
git remote -v
git remote get-url origin
git remote get-url --push origin
test -z "$(git status --porcelain)"
git fetch --no-tags origin
test -z "$(git tag --list v0.1.0)"
existing=$(git ls-remote --tags origin refs/tags/v0.1.0 'refs/tags/v0.1.0^{}')
test -z "$existing"
git log --oneline --left-right main...release/0.1.0
```

### 2. Integrate and validate the actual tree

For an empty destination or one with a compatible `main`, first bring local
`main` up to date by fast-forward. Use the reviewed candidate commit. The
fast-forward will refuse to discard newer commits.

```sh
git switch main
if git show-ref --verify --quiet refs/remotes/origin/main
then
    git merge --ff-only origin/main
fi
git merge --ff-only release/0.1.0
```

If either fast-forward fails, inspect the divergence. Start a fresh integration
branch from the current authoritative main, preserve any additional local main
commits, merge the reviewed candidate there and resolve conflicts with the
maintainers. Use a pull request where required. Do not reset main, force-push
or move a tag. If main contains future development that must stay out of this
release, agree on the integration scope first. Recheck all merged content and
replay affected tests and benchmarks separately. The historical source diff
in the local checks identifies changes requiring review.

Repeat the local checks on the final integrated commit. For protected branches
use the reviewed merge result and its exact SHA. When a direct main push is
authorized, the commands are

```sh
delivered=$(git rev-parse --verify 'main^{commit}')
test "$(git rev-parse HEAD)" = "$delivered"
git push origin refs/heads/main:refs/heads/main
git fetch --no-tags origin
test "$(git rev-parse origin/main)" = "$delivered"
gh run list --repo "$REPO" --commit "$delivered"
```

Wait for both workflow jobs to succeed on that SHA. Inspect the archive again
after any merge. Check that the release body still matches it. Only now can a
versioned benchmark link be added to the draft for the verified destination.

### 3. Annotated tag and draft

Only after explicit approval of the integrated SHA and publication steps,
recheck both namespaces and create a new annotated tag. A pre-existing tag
is a stop condition. GitHub CLI's [verified draft mode](https://cli.github.com/manual/gh_release_create)
requires the tag to exist remotely.

```sh
test -n "$delivered"
test "$(git rev-parse HEAD)" = "$delivered"
test -z "$(git tag --list v0.1.0)"
existing=$(git ls-remote --tags origin refs/tags/v0.1.0 'refs/tags/v0.1.0^{}')
test -z "$existing"
git tag -a v0.1.0 "$delivered" -m 'Rustic v0.1.0'
test "$(git rev-parse 'v0.1.0^{commit}')" = "$delivered"
git push origin refs/tags/v0.1.0:refs/tags/v0.1.0
gh release create v0.1.0 --repo "$REPO" --verify-tag --draft \
    --title 'Rustic v0.1.0' --notes-file release/v0.1.0.md
```

A tag push is visible even if the GitHub Release remains a draft. Review the
tag-triggered workflow and the draft separately. No publication or crates.io
operation is part of this checklist.

After approval, upload [rustic-social.png](../assets/brand/rustic-social.png)
under **Settings → General → Social preview → Edit → Upload an image**.
See [GitHub's social preview instructions](https://docs.github.com/en/repositories/managing-your-repositorys-settings-and-features/customizing-your-repository/customizing-your-repositorys-social-media-preview).

Branch 0.1.x fixes from the published `v0.1.0` tag, keep the patch line focused
and forward-port fixes to main. Start 0.2.0 features on separate topic branches.
