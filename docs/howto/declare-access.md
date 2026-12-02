---
kind: howto
order: 3
summary: hold a program to the host capabilities it needs with --allow, in a run or in a script's shebang
---

# Declare what a program may touch

A file that is not a script, run with no flag, may reach every host
capability. `--allow` holds a run to the ones you name: `none`, `host`, or
any host capability, in snake case (`blue run --help` lists them all).

Here is a program that reads a file:

```blue file=peek.b
write_stdout(read_file("note.txt"))
```

```blue file=note.txt
a note
```

With `--allow none`, blue refuses it before it runs, and names the flag that
grants it:

```console fails
$ blue run --allow none --quiet peek.b
refused: `read_file` reaches the host (filesystem)
```

Grant exactly what it needs:

```console
$ blue run --allow filesystem --quiet peek.b
a note
```

A script states its capabilities in its shebang, one `--allow` each, so the
file carries them with it:

```blue file=peek2.b
#!/usr/bin/env -S blue --allow filesystem
write_stdout(read_file("note.txt"))
```

Line 1 holds the script whenever it runs as a program: `blue peek2.b`,
`blue run peek2.b`, an installed program and `./peek2.b` alike.
`blue test`, `blue profile` and `blue trace` do not read line 1 yet. An
`--allow` on the command line only narrows line 1, and the refusal names
where to grant:

```console fails
$ blue --allow clock peek2.b
refused: `read_file` reaches the host (filesystem), which this run does not allow; pass --allow filesystem to grant it
```

A script that declares nothing reaches nothing on the host, unless a
command-line `--allow` or a Bluefile holds it:

```blue file=bare.b
#!/usr/bin/env -S blue
write_stdout(read_file("note.txt"))
```

```console fails
$ blue bare.b
refused: `read_file` reaches the host (filesystem), which this script does not declare; add `--allow filesystem` to line 1 to grant it
```

```console
$ blue --allow filesystem bare.b
a note
```

`BLUE_SCRIPTS=ambient` stops blue reading line 1, so `blue peek2.b` and
`blue run peek2.b` run with every capability, as before. `./peek2.b` stays
held, since its line 1 passes `--allow filesystem` on the command line, and
a command-line `--allow` or a Bluefile `allow` still holds any run.

Every Rust guarantee, the blue gate that matches it and its off switch are in
[SAFETY.md](../SAFETY.md). A whole service declares its access once, in the
`access` of its `service(...)` entry. The ledger in
[SERVICE-ACCESS.md](../SERVICE-ACCESS.md) shows which layers render it today.
