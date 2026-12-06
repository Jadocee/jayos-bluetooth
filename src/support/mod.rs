//! Output and paths, for `jayos-bluetooth`.
//!
//! WHY A COPY AND NOT A DEPENDENCY
//!
//! These two files are jayos's `rust/crates/jayos-core/src/{emit,paths}.rs`
//! at jayos commit cf8c928, copied whole with their tests, when the daemon
//! moved out of that tree with everything of Bluetooth's but what draws it.
//! A git dependency on jayos's workspace would make this repository's build
//! depend on the one it moved out of -- the coupling the move exists to
//! remove -- and jayos-sony-xm5 and jayos-audio made the same choice for the
//! same reason.
//!
//! `paths` is here for `run_dir("bluetooth")` and `home()`: the socket and
//! lock have to land where the shell's Paths.qml and paths.sh look for them,
//! `$XDG_RUNTIME_DIR/quickshell/bluetooth/`, so the copy keeps jayos's
//! resolution order exactly rather than a simplified one that would agree on
//! most machines. The one edit is a doc link in `emit` that named a jayos
//! module this copy does not carry.
//!
//! A fix to one copy is a fix to one copy: a change to either file in jayos
//! is carried here by hand, diffed from the commit above.
//!
//! `paths.rs` was carried again from jayos commit 7de4e12: its layout test
//! cleared four of the seven names the module reads, so a desktop session's
//! QS_HYPR_DIR, which paths.sh exports into every terminal, failed it on a
//! real machine and refused jayos-bluetooth's first release. It clears all
//! seven now, and a second test holds the list to the code. It is jayos's
//! file at commit 64b12e6c, comments and all.
//!
//! `emit.rs` was carried again from jayos commit bf986f50, which joins the
//! unknown-option warning's clauses with a comma, since jayos's messages
//! carry no semicolons, and again from c398cfae, whose one change is to the
//! comment on `REFUSED`: jayos-localsend is its own package's now. It is
//! jayos's file at c398cfae but for the doc link above.

pub mod emit;
pub mod paths;
