//! A process that ended leaves nothing behind: the bytes a node holds follow
//! the processes that are alive, whatever way the others lived and died.
//!
//! This binary installs `blue_lang_runtime::alloc::Counting`, so what is
//! compared is the exact count of live bytes and never the size of the
//! process. Each life in [`LIVES`] is run 200 times and then 2,000 times on one
//! node; what the longer run left beyond the shorter one is what each extra
//! life leaked. One process id is eight bytes, so [`PER_LIFE`] below that
//! refuses a leak of even one.
//!
//! A new way for a process to live or die is a new row.

mod support;

use blue_lang_proc::{ClockKind, NodeConfig};
use blue_lang_runtime::alloc::{allocations, Counting};
use support::{configure, node, show};
use tatara_lisp_eval::Interpreter;

#[global_allocator]
static ALLOC: Counting = Counting;

/// Bytes one life may leave: room for a ring's slots to change shape.
const PER_LIFE: i64 = 2;

/// The node keeps its last 1,024 slices and 16 crashes; past this many lives
/// both rings are full and only what leaks still grows.
const FILL: usize = 1_200;
const SHORT: usize = 200;
const LONG: usize = 2_000;

struct Life {
    name: &'static str,
    /// Runs once: what lives as long as the node.
    before: &'static str,
    /// The body of one life, run by the root.
    round: &'static str,
}

const LIVES: &[Life] = &[
    Life {
        name: "spawned, and finishes",
        before: "",
        round: "spawn(fn() send(me, :done) end)\nreceive(:done)",
    },
    Life {
        name: "adopted by a supervisor that stays, and finishes",
        before: "sup = supervisor(:one_for_one, [], 3)",
        round: "supervisor_adopt(sup, fn() send(me, :done) end)\nreceive(:done)",
    },
    Life {
        name: "has a supervisor of its own, stopped after its answer",
        before: "",
        round: "own = supervisor(:one_for_one, [], 3, {window_ms: 60000, backoff_ms: [10]})\n\
                supervisor_adopt(own, fn() send(me, :done) end)\n\
                receive(:done)\n\
                exit(own, :shutdown)",
    },
    Life {
        name: "crashes until its supervisor gives up",
        before: "def bad(parent)\n  send(parent, :up)\n  throw(error(:asked, \"x\"))\nend",
        round: "own = supervisor(:one_for_one, [[bad, [me]]], 2, {window_ms: 60000, backoff_ms: [5]})\n\
                receive(:up)\nreceive(:up)\nreceive(:up)\n\
                receive(:_, 50, :none)",
    },
    Life {
        name: "crashes, and its supervisor is stopped while it is owed a restart",
        before: "def bad(parent)\n  send(parent, :up)\n  throw(error(:asked, \"x\"))\nend",
        round: "own = supervisor(:one_for_one, [[bad, [me]]], 9, {window_ms: 60000, backoff_ms: [500000000]})\n\
                receive(:up)\n\
                receive(:_, 5, :none)\n\
                exit(own, :shutdown)",
    },
    Life {
        name: "is killed while it waits",
        before: "",
        round: "p = spawn(fn() receive(:never) end)\nreceive(:_, 1, :none)\nexit(p, :kill)",
    },
    Life {
        name: "watches a process that stays, and finishes",
        before: "stays = spawn(fn() receive(:never) end)",
        round: "spawn(fn() monitor(stays)\n  send(me, :done) end)\nreceive(:done)",
    },
    Life {
        name: "watches a process that stays, and crashes under a supervisor",
        before: "stays = spawn(fn() receive(:never) end)\n\
                 def looks(parent, at)\n  monitor(at)\n  send(parent, :up)\n  if receive() == :crash\n    throw(error(:asked, \"x\"))\n  end\nend\n\
                 sup = supervisor(:one_for_one, [], 1000000, {window_ms: 1, backoff_ms: [5]})",
        round: "c = supervisor_adopt(sup, looks, [me, stays])\n\
                receive(:up)\nsend(c, :crash)\n\
                receive(:up)\nsend(c, :finish)\n\
                receive(:_, 1, :none)",
    },
    Life {
        name: "is linked to a process that stays, and finishes",
        before: "stays = spawn(fn() trap_exit(true)\n  def drain()\n    receive()\n    drain()\n  end\n  drain() end)",
        round: "spawn(fn() link(stays)\n  send(me, :done) end)\nreceive(:done)",
    },
    Life {
        name: "is watched by a process that stays, and finishes",
        before: "",
        round: "p = spawn(fn() receive(:go) end)\nr = monitor(p)\nsend(p, :go)\nreceive([:down, r, :_, :_])",
    },
    Life {
        name: "ends before a timer addressed to it fires",
        before: "",
        round: "p = spawn(fn() receive(:go) end)\nafter(500000000, :late, p)\nsend(p, :go)\n\
                receive(:_, 1, :none)\nafter(500000000, :later, p)",
    },
    Life {
        name: "is migrated by a process that cannot wait for the answer",
        before: "def one(m, n)\n  if m == :stop\n    throw(error(:asked, \"x\"))\n  end\n  n\nend\n\
                 def two(m, n)\n  if m == :stop\n    throw(error(:asked, \"x\"))\n  end\n  n + 1\nend",
        round: "s = spawn_server(one, 0)\n\
                spawn(fn() defmigrate(s, two)\n  send(me, :asked) end)\n\
                receive(:asked)\n\
                receive(:_, 1, :none)\n\
                exit(s, :kill)",
    },
    Life {
        name: "gets mail after it finished, under a supervisor that could restart it",
        before: "sup = supervisor(:one_for_all, [[fn() nil end, []], [fn() receive(:never) end, []]], 3)\n\
                 receive(:_, 1, :none)\n\
                 ended = first(children(sup))",
        round: "send(ended, [:a, :letter, :nobody, :opens])",
    },
];

/// A node whose tapes fill inside [`FILL`] lives, as its rings do.
fn bounded() -> (Interpreter<()>, std::sync::Arc<blue_lang_proc::Node>) {
    let mut config = NodeConfig::new(std::sync::Arc::new(blue_lang_runtime::interpreter_hostless));
    config.budget.quantum = Some(50);
    config.clock = ClockKind::Virtual;
    config.trace_dir = None;
    config.max_tape_bytes = 64 << 10;
    configure(config)
}

fn held_after(root: &mut Interpreter<()>, name: &str, rounds: usize) -> i64 {
    let src = format!("go({rounds})\nreceive(:_, 1000, :quiet)");
    let before = allocations().expect("this binary counts");
    let out = show(root, &src);
    let after = allocations().expect("this binary counts");
    assert_eq!(out, ":quiet", "{name}: a life leaves no mail");
    after.since(before).retained()
}

#[test]
fn an_ended_process_leaves_no_byte_whatever_way_it_lived_and_died() {
    let mut leaks = Vec::new();
    for life in LIVES {
        let (mut root, node) = bounded();
        let ready = show(
            &mut root,
            &format!(
                "me = self()\n{}\ndef life()\n{}\nend\n\
                 def go(n)\n  if n > 0\n    life()\n    go(n - 1)\n  end\nend\n:ready",
                life.before, life.round
            ),
        );
        assert_eq!(ready, ":ready", "{}", life.name);
        held_after(&mut root, life.name, FILL);
        let short = held_after(&mut root, life.name, SHORT);
        let long = held_after(&mut root, life.name, LONG);
        let each = (long - short) / i64::try_from(LONG - SHORT).expect("small");
        let strays = node.strays();
        if each > PER_LIFE || !strays.is_empty() {
            leaks.push(format!(
                "{}: {each} bytes a life, {} strays",
                life.name,
                strays.len()
            ));
        }
    }
    assert!(leaks.is_empty(), "{}", leaks.join("\n"));
}

#[test]
fn a_process_that_goes_on_receiving_holds_a_bounded_recording_of_itself() {
    let (mut root, _) = node(50);
    show(
        &mut root,
        "me = self()\n\
         def loop()\n  m = receive()\n  send(me, :ack)\n  loop()\nend\n\
         p = spawn(loop)\n\
         def go(n)\n  if n > 0\n    send(p, [n, :small])\n    receive(:ack)\n    go(n - 1)\n  end\nend",
    );
    let limit = i64::try_from(blue_lang_proc::node::DEFAULT_MAX_TAPE_BYTES).expect("small");
    for sent in [1_000, 1_000, 4_000] {
        let held = held_after(&mut root, "a loop", sent);
        assert!(
            held < limit + limit / 4,
            "{sent} messages left {held} bytes"
        );
    }
    assert!(held_after(&mut root, "a loop", LONG) < 4096);
}

#[test]
fn a_leak_of_one_process_id_a_life_is_seen() {
    let (mut root, _) = node(50);
    show(
        &mut root,
        "me = self()\ndef go(n)\n  if n > 0\n    send(me, n)\n    go(n - 1)\n  end\nend",
    );
    let src = |n: usize| format!("go({n})\n:quiet");
    let mut held = |n: usize| {
        let before = allocations().expect("this binary counts");
        show(&mut root, &src(n));
        allocations()
            .expect("this binary counts")
            .since(before)
            .retained()
    };
    held(FILL);
    let each = (held(LONG) - held(SHORT)) / i64::try_from(LONG - SHORT).expect("small");
    assert!(each > PER_LIFE, "one kept number a life reads as {each}");
}
