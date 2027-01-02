#!/usr/bin/env -S blue --allow host
use(
  "hadome",
  %i[
    failures_within
    judge_within
    measurement
    parse
    receipt_refusal
    receipted
    recorded
    render
    shrunk
  ]
)

use("hikisuu", [:flag])
use("jisho")
use("kazu", %i[abs max])
use("kuzushi", [:REFUSED_EXIT])
use("kyohi", [:refusal])
use("moji", %i[after_first before_first includes lines trim])
use("retsu", %i[first is_empty size])
use("shisutemu", %i[read_or status_of stderr_of])

@doc """
BASELINE: The file of the recorded costs.
"""
BASELINE = "bench/cost.baseline"

@doc """
record: One record of the made-up data.
"""
def record(i)
  "{\"id\": #{i}, \"value\": #{i % 1000}, \"name\": \"item-#{i}\", \"tags\": [\"alpha\", \"beta\"]}"
end

@doc """
json_text: A file of such records.
"""
def json_text(n)
  unlines(["[#{join(map(record, range(n)), unlines([","]))}]"])
end

@doc """
vocabulary: The words of the made-up text.
"""
def vocabulary()
  map((i) -> "w#{i * 7919 % 1009}x", range(600))
end

@doc """
word: A word by its number, the same each time.
"""
def word(words, i)
  words[i * 2_654_435_761 % 4_294_967_296 % length(words)]
end

@doc """
text: A text of so many words.
"""
def text(words, n)
  join(map((i) -> word(words, i), range(n)), " ")
end

@doc """
write_data: Writes the made-up data.
"""
def write_data(dir)
  mkdir_p(dir)
  write_file(path_join(dir, "records.json"), json_text(17000))
  write_file(path_join(dir, "words.txt"), unlines([text(vocabulary, 800_000)]))
end

@doc """
workloads: The programs that are measured, with what they read.
"""
def workloads()
  [
    ["empty", nil],
    ["hello", nil],
    ["fib", nil],
    ["pipeline", nil],
    ["strbuild", nil],
    %w[json_sum records.json],
    %w[wordfreq words.txt],
    ["spawn", nil]
  ]
end

@doc """
hyperfine: Times a command.
"""
def hyperfine(command, runs, out)
  exec_capture(
    "hyperfine",
    "-N",
    "--warmup",
    "2",
    "--runs",
    to_s(runs),
    "--export-json",
    out,
    command
  )
  json_get(json_parse(read_file(out)), :results)[0]
end

@doc """
ms: Seconds as milliseconds.
"""
def ms(seconds)
  round(seconds * 10000) / 10
end

@doc """
measure: The time of a command.
"""
def measure(command, runs, out)
  r = hyperfine(command, runs, out)
  {
    mean: ms(json_get(r, :mean)),
    sd: ms(json_get(r, :stddev)),
    user: ms(json_get(r, :user))
  }
end

@doc """
command: The call that runs a program.
"""
def command(exe, file, arg, data)
  if arg.nil?
    "#{exe} #{file}"
  else
    "#{exe} #{file} #{path_join(data, arg)}"
  end
end

@doc """
cell: A time as text.
"""
def cell(m)
  "#{m.mean} ± #{m.sd} (user #{m.user})"
end

@doc """
ratio: How many times longer one took than another.
"""
def ratio(a, b)
  round(a.mean / max(b.mean, 0.1) * 10) / 10
end

@doc """
language_row: One program in every language, as a row.
"""
def language_row(langs, w, work, runs)
  name = w[0]
  arg = w[1]
  data = path_join(work, "data")
  timed = map(
    fn(l)
      file = path_join(work, "#{name}.#{l[0]}")
      measure(
        command(l[1], file, arg, data),
        runs,
        path_join(work, "#{name}-#{l[0]}.json")
      )
    end,
    langs
  )
  b = timed[0]
  py = timed[1]
  rb = timed[2]
  unlines(
    [
      "| #{name} | #{cell(b)} | #{cell(py)} | #{cell(rb)} | #{ratio(b, py)}× | #{ratio(b, rb)}× |"
    ]
  )
end

@doc """
copy_workloads: Copies the programs to where they run.
"""
def copy_workloads(src, work, names)
  map(
    fn(n)
      map(
        fn(ext)
          write_file(
            path_join(work, "#{n}.#{ext}"),
            read_file(path_join(src, "#{n}.#{ext}"))
          )
        end,
        %w[b py rb]
      )
    end,
    names
  )
end

@doc """
tooling_rows: The time of blue's own tools.
"""
def tooling_rows(blue, work)
  files = filter(
    (f) -> f != "",
    split(stdout_of(exec_capture("git", "ls-files", "*.b")), line_break)
  )
  large = "bidamas/kueri/kueri.b"
  one = measure(
    "#{blue} fmt --check #{large}",
    10,
    path_join(work, "fmt-one.json")
  )
  all = measure(
    "#{blue} fmt --check #{join(files, " ")}",
    3,
    path_join(work, "fmt-all.json")
  )
  started = now_ms
  map((f) -> exec_capture(blue, "check", f), files)
  checked = now_ms - started
  join(
    [
      unlines(["| `fmt --check` #{large} | #{cell(one)} |"]),
      unlines(
        ["| `fmt --check` all #{length(files)} tracked files | #{cell(all)} |"]
      ),
      unlines(
        [
          "| `check`, one process per file, #{length(files)} files | #{checked} (one run) |"
        ]
      )
    ],
    ""
  )
end

@doc """
stdout_of: What a command printed.
"""
def stdout_of(cap)
  json_get(cap, :stdout)
end

@doc """
timed_build: How long a build takes.
"""
def timed_build(target, profile)
  started = now_ms
  cap = exec_with_env(
    [
      ["RUSTC_WRAPPER", ""],
      ["CARGO_BUILD_RUSTC_WRAPPER", ""],
      ["CARGO_TARGET_DIR", target]
    ],
    "cargo",
    "build",
    "--profile",
    profile,
    "-p",
    "blue-lang-cli"
  )
  if json_get(cap, :status) != 0
    raise(:build, json_get(cap, :stderr))
  end
  (now_ms - started) / 1000
end

@doc """
touched: A file, written again so that it counts as changed.
"""
def touched(file)
  write_file(file, read_file(file))
  file
end

@doc """
compile_row: The time of a clean build and of two small ones.
"""
def compile_row(target, profile)
  rm_rf(target)
  clean = timed_build(target, profile)
  touched("crates/blue-lang-art/src/lib.rs")
  leaf = timed_build(target, profile)
  touched("crates/blue-lang-runtime/src/lib.rs")
  runtime = timed_build(target, profile)
  rm_rf(target)
  unlines(["| #{profile} | #{clean} | #{leaf} | #{runtime} |"])
end

@doc """
compile_rows: Those times for each kind of build.
"""
def compile_rows(target)
  join(
    [
      unlines(
        ["| profile | clean s | leaf crate touched s | blue-lang-runtime touched s |"]
      ),
      unlines(["|---|---|---|---|"]),
      compile_row(target, "dev"),
      compile_row(target, "release")
    ],
    ""
  )
end

@doc """
scripts: Compares blue with other languages.
"""
def scripts(blue, langs, work, runs)
  names = map((w) -> w[0], workloads)
  write_data(path_join(work, "data"))
  copy_workloads("bench/workloads", work, names)
  write_stdout(
    unlines(
      ["| workload | blue ms | python ms | ruby ms | blue/python | blue/ruby |"]
    )
  )
  write_stdout(unlines(["|---|---|---|---|---|---|"]))
  map((w) -> write_stdout(language_row(langs, w, work, runs)), workloads)
  write_stdout(unlines(["", "| tooling | ms |", "|---|---|"]))
  write_stdout(tooling_rows(blue, work))
end

@doc """
gated: Each cost a workload's run is judged on, its baseline kind and its tolerance in per mille. Steps are the evaluator's and the same on every host; allocations and bytes are keyed by host.

    map((g) -> g[:kind], gated) #=> ["bench-steps", "bench-allocs", "bench-bytes"]
"""
def gated()
  [
    {field: :steps, kind: "bench-steps", permille: 5, hosted: false},
    {field: :allocs, kind: "bench-allocs", permille: 20, hosted: true},
    {field: :bytes, kind: "bench-bytes", permille: 20, hosted: true}
  ]
end

@doc """
quick: The workloads the pre-push gate runs: no data to write, under a second.

    quick #=> ["empty", "hello", "fib"]
"""
def quick()
  %w[empty hello fib]
end

@doc """
timing_rows: A `blue run --timings` report read by its first word, every row's number kept.

    timing_rows(unlines(["total        4.8 ms", "steps    7"])) #=> {"total" => "4.8", "steps" => "7"}
"""
def timing_rows(text)
  reduce(
    fn(acc, l)
      t = trim(l)
      if includes(t, " ")
        assoc(
          acc,
          before_first(t, " "),
          first(split(trim(after_first(t, " ")), " "))
        )
      else
        acc
      end
    end,
    {},
    lines(text)
  )
end

@doc """
cost_of: One workload's run as its costs: steps, allocations and bytes as counts, wall time in ms. A count the report lacks is nil, never zero.

    cost_of("fib", {"steps" => "7", "allocs" => "3", "bytes" => "9", "total" => "4.5"}) #=> {name: "fib", steps: 7, allocs: 3, bytes: 9, ms: 4.5}
"""
def count_of(text)
  if text.nil?
    nil
  else
    to_int(text)
  end
end

@doc """
cost_of: What a program cost, from blue's own count.
"""
def cost_of(name, rows)
  {
    name:,
    steps: count_of(rows["steps"]),
    allocs: count_of(rows["allocs"]),
    bytes: count_of(rows["bytes"]),
    ms: if rows["total"].nil?
      nil
    else
      to_float(rows["total"])
    end
  }
end

@doc """
run_cost: Runs a program, and counts what it cost.
"""
def run_cost(blue, w, work)
  name = w[0]
  data = path_join(work, "data")
  file = path_join(work, "#{name}.b")
  write_program(file, read_file("bench/workloads/#{name}.b"))
  args = if w[1].nil?
    [file]
  else
    [file, path_join(data, w[1])]
  end
  cap = exec_capture(
    blue,
    "run",
    "--quiet",
    "--no-memo",
    "--door",
    "walker",
    "--timings",
    "--allow",
    "host",
    *args
  )
  if status_of(cap) != 0
    raise(:bench, "#{name}: #{stderr_of(cap)}")
  end
  cost_of(name, timing_rows(stderr_of(cap)))
end

@doc """
levers: The lever rows of docs/PERFORMANCE.md section 3.0: each a blue program (bench/levers,
or a workload at another size) that does less work by a lever blue's knowledge enables, and a plain
Rust twin in bench/native that does the whole job every run. `memo` answers
repeated pure calls in process; `bake` runs against a store a build already filled
(nothing changed); `incremental` runs after one of the program's 64 inputs changed,
so one chunk is computed and 63 are answered from the store; `hexmsg` is the
hex round trip of a framed message, the hot path a decoder run showed. Each is a
cost row (steps on the walker door) and a ratio row against its twin.

    map((l) -> l.name, levers) #=> ["memo", "bake", "incremental", "hexmsg"]
"""
def levers()
  [
    {
      name: "memo",
      lever: "memo by identity",
      source: "bench/workloads/fib.b",
      line: "N = ",
      value: 38,
      memo: "process",
      primed: nil,
      rust: "fib",
      rust_args: ["38"]
    },
    {
      name: "bake",
      lever: "bake",
      source: "bench/levers/incremental.b",
      line: "EDIT = ",
      value: 0,
      memo: "on",
      primed: 0,
      rust: "incremental",
      rust_args: ["0"]
    },
    {
      name: "incremental",
      lever: "incremental",
      source: "bench/levers/incremental.b",
      line: "EDIT = ",
      value: 1,
      memo: "on",
      primed: 0,
      rust: "incremental",
      rust_args: ["1"]
    },
    {
      name: "hexmsg",
      lever: "linear library word",
      source: "bench/levers/hexmsg.b",
      line: nil,
      value: nil,
      memo: nil,
      primed: nil,
      rust: "hexmsg",
      rust_args: []
    }
  ]
end

@doc """
with_line: The text with the line that starts with `prefix` set to `prefix` and `value`.

    with_line(unlines(["EDIT = 0", "f(EDIT)"]), "EDIT = ", 1) #=> unlines(["EDIT = 1", "f(EDIT)"])
"""
def with_line(text, prefix, value)
  unlines(
    map(
      fn(l)
        if starts_with?(l, prefix)
          "#{prefix}#{to_s(value)}"
        else
          l
        end
      end,
      lines(text)
    )
  )
end

@doc """
lever_file: A program with one number changed.
"""
def lever_file(spec, work, value)
  file = path_join(work, "levers", "#{spec.name}-#{to_s(value)}.b")
  mkdir_p(path_join(work, "levers"))
  text = read_file(spec.source)
  write_program(
    file,
    if spec.line.nil?
      text
    else
      with_line(text, spec.line, value)
    end
  )
  file
end

@doc """
lever_store: Where such a program keeps what it remembers.
"""
def lever_store(spec, work)
  path_join(work, "store-#{spec.name}")
end

@doc """
lever_run: The command that runs a lever's program: its memo mode and store, the walker
door, and `extra` flags before the file.

    lever_run("blue", {memo: nil}, "/w/s", ["--timings"], "/w/p.b") #=> ["env", "BLUE_MEMO=off", "blue", "run", "--quiet", "--door", "walker", "--allow", "host", "--no-memo", "--timings", "/w/p.b"]
"""
def lever_run(blue, spec, store, extra, file)
  memo = if spec.memo.nil?
    ["BLUE_MEMO=off"]
  else
    ["BLUE_MEMO=#{spec.memo}", "XDG_CACHE_HOME=#{store}"]
  end
  off = if spec.memo.nil?
    ["--no-memo"]
  else
    []
  end
  append(
    ["env"],
    memo,
    [blue, "run", "--quiet", "--door", "walker", "--allow", "host"],
    off,
    extra,
    [file]
  )
end

@doc """
run_checked: A command's result. It raises when the command failed.
"""
def run_checked(command, what)
  cap = exec_capture(*command)
  if status_of(cap) != 0
    raise(:bench, "#{what}: #{stderr_of(cap)}")
  end
  cap
end

@doc """
prime: Runs a program once before it is measured.
"""
def prime(blue, spec, work)
  store = lever_store(spec, work)
  rm_rf(store)
  if not spec.primed.nil?
    run_checked(
      lever_run(blue, spec, store, [], lever_file(spec, work, spec.primed)),
      "#{spec.name} (priming the store)"
    )
  end
  store
end

@doc """
lever_cost: What a program costs after such a change.
"""
def lever_cost(blue, spec, work)
  store = prime(blue, spec, work)
  cap = run_checked(
    lever_run(
      blue,
      spec,
      store,
      ["--timings"],
      lever_file(spec, work, spec.value)
    ),
    spec.name
  )
  cost_of(spec.name, timing_rows(stderr_of(cap)))
end

@doc """
row_key: A cost's baseline key: the workload, and the host for a hosted cost.

    row_key({hosted: true}, "fib", "darwin") #=> "fib darwin"
"""
def row_key(g, name, host)
  if g[:hosted]
    "#{name} #{host}"
  else
    name
  end
end

@doc """
measures_of: The costs as rows.
"""
def measures_of(g, costs, host)
  map((c) -> measurement(row_key(g, c[:name], host), get(c, g[:field])), costs)
end

@doc """
hosted_here: Whether a baseline holds any row of a hosted kind for this host. Until it does, that kind is advisory here, never read as held.

    hosted_here([], {kind: "bench-allocs", hosted: true}, "linux") #=> false
"""
def hosted_here(rows, g, host)
  if not g[:hosted]
    true
  else
    not is_empty(
      filter(
        (r) -> r[:kind] == g[:kind] and ends_with?(r[:key], " #{host}"),
        rows
      )
    )
  end
end

@doc """
fell: The measures below their row by more than the tolerance, worth banking; a fall inside it is noise.

    fell([], {kind: "bench-steps", permille: 5}, []) #=> []
"""
def fell(rows, g, ms)
  filter(
    fn(m)
      m[:size] * 1000 <
        recorded(rows, g[:kind], m[:key]) * (1000 - g[:permille])
    end,
    shrunk(rows, g[:kind], ms)
  )
end

@doc """
judged: Every gated cost of every workload against the baseline rows: the refusals, the falls past the tolerance, and the kinds this host has no rows for yet.

    judged([], [], "darwin")[:refusals] #=> []
"""
def judged(rows, costs, host)
  reduce(
    fn(acc, g)
      ms = measures_of(g, costs, host)
      if hosted_here(rows, g, host)
        {
          refusals: append(
            acc[:refusals],
            failures_within(rows, g[:kind], ms, g[:permille])
          ),
          fell: append(acc[:fell], fell(rows, g, ms)),
          unhosted: acc[:unhosted]
        }
      else
        assoc(acc, :unhosted, append(acc[:unhosted], [g[:kind]]))
      end
    end,
    {refusals: [], fell: [], unhosted: []},
    gated
  )
end

@doc """
banked: The size a record writes for one measure: a fall is banked, a rise within the tolerance keeps the old row so the baseline cannot creep, and anything else is the measure.

    banked([], {kind: "bench-steps", permille: 5}, measurement("fib", 9)) #=> {key: "fib", size: 9}
"""
def banked(rows, g, m)
  r = recorded(rows, g[:kind], m[:key])
  held = get(
    judge_within(rows, g[:kind], m[:key], m[:size], g[:permille]),
    :verdict
  ) == :held
  if held and m[:size] > r
    measurement(m[:key], r)
  else
    m
  end
end

@doc """
recorded_rows: The rows a record writes for one kind: this run's measures, banked, and every other host's rows of a hosted kind kept as they were.

    recorded_rows([], {kind: "bench-steps", permille: 5, hosted: false, field: :steps}, [], "darwin") #=> []
"""
def recorded_rows(rows, g, costs, host)
  here = map((m) -> banked(rows, g, m), measures_of(g, costs, host))
  others = if g[:hosted]
    map(
      (r) -> measurement(r[:key], r[:size]),
      filter(
        (r) -> r[:kind] == g[:kind] and not ends_with?(r[:key], " #{host}"),
        rows
      )
    )
  else
    []
  end
  append(here, others)
end

@doc """
raises: Every measure a record would raise or add: new, or past its row's tolerance. A rise within the tolerance keeps the old row, so it needs no reason.

    raises([], [], "darwin") #=> []
"""
def raises(rows, costs, host)
  reduce(
    fn(acc, g)
      append(
        acc,
        failures_within(
          rows,
          g[:kind],
          measures_of(g, costs, host),
          g[:permille]
        )
      )
    end,
    [],
    gated
  )
end

@doc """
baseline_text: The record with new costs.
"""
def baseline_text(old, receipt, rows, costs, host)
  receipted(
    old,
    receipt,
    join(
      map((g) -> render(g[:kind], recorded_rows(rows, g, costs, host)), gated),
      ""
    )
  )
end

@doc """
cost_line: A cost as a line.
"""
def cost_line(c)
  "| #{c[:name]} | #{to_s(c[:steps])} | #{to_s(c[:allocs])} | #{to_s(c[:bytes])} | #{to_s(c[:ms])} |"
end

@doc """
host_name: The system this runs on.
"""
def host_name()
  downcase(trim(json_get(exec_capture("uname", "-s"), :stdout)))
end

@doc """
chosen: The programs to measure.
"""
def chosen(flags)
  if member?("--quick", flags)
    filter((w) -> member?(w[0], quick), workloads)
  else
    workloads
  end
end

@doc """
chosen_levers: The changes to measure.
"""
def chosen_levers(flags)
  if member?("--quick", flags)
    []
  else
    levers
  end
end

@doc """
needs_data: Whether some program reads the made-up data.
"""
def needs_data(ws)
  not is_empty(filter((w) -> not w[1].nil?, ws))
end

@doc """
cost_command: Counts every cost, and compares it with the record.
"""
def cost_command(blue, work, flags)
  ws = chosen(flags)
  data = path_join(work, "data")
  mkdir_p(work)
  if needs_data(ws)
    write_data(data)
  end
  host = host_name
  costs = append(
    map((w) -> run_cost(blue, w, work), ws),
    map((l) -> lever_cost(blue, l, work), chosen_levers(flags))
  )
  write_stdout(
    unlines(
      append(
        [
          "| workload | steps | allocations | bytes | wall ms (not gated) |",
          "|---|---|---|---|---|"
        ],
        map(cost_line, costs)
      )
    )
  )
  old = read_or(cost_book.path, "")
  rows = parse(old)
  if member?("--record", flags)
    record_costs(cost_book, old, rows, costs, host, flags)
  else
    check_costs(cost_book, rows, costs, host, size(costs))
  end
end

@doc """
cost_book: Where the cost ratchet keeps its rows, and the command that measures them.

    cost_book.path #=> "bench/cost.baseline"
"""
def cost_book()
  {path: BASELINE, run: "blue bench/bench.b cost BLUE WORKDIR"}
end

@doc """
unhosted_advice: What bench says of a kind the baseline has no row for on this
host: it is not judged here, and the record that starts judging it, with a
receipt receipt_refusal takes.

    includes(unhosted_advice(cost_book, "bench-allocs", "linux"), "--receipt \"first-measure: linux bench-allocs\"") #=> true
"""
def unhosted_advice(book, k, host)
  "advisory: #{book.path} has no #{k} row for #{host}, so #{k} is not judged here; record it: #{book.run} --record --receipt \"first-measure: #{host} #{k}\""
end

@doc """
record_costs: Records the costs, and refuses a rise without a reason.
"""
def record_costs(book, old, rows, costs, host, flags)
  receipt = flag(flags, "--receipt")
  up = raises(rows, costs, host)
  refused = receipt_refusal(receipt)
  if not refused.nil?
    write_stdout(unlines(["bench: #{second(refused)}"]))
    false
  elsif member?("--quick", flags) or member?("--rows", flags)
    write_stdout(
      unlines(["bench: --record measures every row; drop --quick and --rows"])
    )
    false
  elsif size(up) > 0 and receipt.nil?
    write_stdout(
      unlines(
        append(
          map(second, up),
          [
            "bench: a raised or new row needs a reason: #{book.run} --record --receipt \"<kind>: <why>\""
          ]
        )
      )
    )
    false
  else
    write_file(book.path, baseline_text(old, receipt, rows, costs, host))
    write_stdout(
      unlines(["recorded #{to_s(size(costs))} row(s) to #{book.path}"])
    )
    true
  end
end

@doc """
check_costs: Whether no cost rose.
"""
def check_costs(book, rows, costs, host, n)
  j = judged(rows, costs, host)
  bad = j[:refusals]
  write_stdout(
    unlines(
      [
        "ratchet bench (#{host}): #{to_s(n)} row(s), #{to_s(size(bad))} grew or new, #{to_s(size(j[:fell]))} fell"
      ]
    )
  )
  map(
    (k) -> write_stdout(unlines([unhosted_advice(book, k, host)])),
    j[:unhosted]
  )
  if size(j[:fell]) > 0
    write_stdout(unlines(["bank it: #{book.run} --record"]))
  end
  if size(bad) > 0
    write_stdout(
      unlines(
        append(
          map(second, bad),
          [
            "fix: make it cheaper, or raise the row: #{book.run} --record --receipt \"<kind>: <why>\" against #{book.path}"
          ]
        )
      )
    )
    false
  else
    true
  end
end

@doc """
NATIVE_BASELINE: The file of the recorded native times.
"""
NATIVE_BASELINE = "bench/native.baseline"

@doc """
native_programs: The programs measured on every execution path: each is a corpus program
the interpreter and chuuzou run (native/corpus) with a hand-written Rust twin
(bench/native) that takes the program's `N` as its argument. The interpreter
runs the program at its own `N`; chuuzou and Rust run it at `big`, `work`
times the work, so a native run is long enough to time and not process
start. A program with no `N` runs as written on every path.

    map((p) -> p[:name], native_programs) #=> ["fib", "loop", "mutual", "shapes", "sums"]
"""
def native_programs()
  [
    {name: "fib", n: 30, big: 38, work: 39_088_169 / 832_040},
    {name: "loop", n: 3_000_000, big: 300_000_000, work: 100},
    {name: "mutual", n: nil, big: nil, work: 1},
    {name: "shapes", n: 1_000_000, big: 100_000_000, work: 100},
    {name: "sums", n: 100_000, big: 10_000_000, work: 100}
  ]
end

@doc """
scaled_source: The program's text with its `N = …` line set to `n`.

    scaled_source(unlines(["N = 3", "f(N)"]), 7) #=> unlines(["N = 7", "f(N)"])
"""
def scaled_source(text, n)
  with_line(text, "N = ", n)
end

@doc """
native_paths: The execution paths a native row compares with Rust, each gated as its
time over Rust's, in per mille, with a tolerance wide enough for a loaded
machine's noise. A path with `hosts` runs only there: bluec is blue's own
compiler (hashiru, through gen/native-row.b, as the conformance native column
compiles a row), whose executables are x86-64 Linux ELF.

    map((p) -> p[:name], native_paths) #=> ["tree", "vm", "chuuzou", "bluec"]
"""
def native_paths()
  [
    {name: "tree", field: :tree, permille: 500, scaled: true, hosts: nil},
    {name: "vm", field: :vm, permille: 500, scaled: true, hosts: nil},
    {
      name: "chuuzou",
      field: :chuuzou,
      permille: 500,
      scaled: false,
      hosts: nil
    },
    {
      name: "bluec",
      field: :bluec,
      permille: 500,
      scaled: false,
      hosts: ["linux"]
    }
  ]
end

@doc """
paths_on: The native paths that run on `host`.

    map((p) -> p[:name], paths_on("darwin")) #=> ["tree", "vm", "chuuzou"]
    map((p) -> p[:name], paths_on("linux")) #=> ["tree", "vm", "chuuzou", "bluec"]
"""
def paths_on(host)
  filter((p) -> p.hosts.nil? or member?(host, p.hosts), native_paths)
end

@doc """
bluec_image: The blue program at `program` compiled by bluec to the executable `out`:
`blue ast` lowers it and gen/native-row.b compiles the tree in :run mode.
Answers `{image: out}`, or `{refused: why}` naming what bluec has no code for
(the driver's REFUSED_EXIT); a lowering or a compile that fails any other way is a
crash, raised, never a refusal.
"""
def bluec_image(blue, program, out)
  lowered = "#{out}.lisp"
  ast = exec_capture(blue, "ast", program)
  if status_of(ast) != 0
    raise(
      :bench,
      "#{path_basename(program)}: blue ast does not lower it: #{trim(stderr_of(ast))}"
    )
  else
    write_file(lowered, stdout_of(ast))
    built = exec_capture(
      "env",
      "BLUE_PATH=#{path_join(cwd, "bidamas")}",
      blue,
      "run",
      "--quiet",
      "gen/native-row.b",
      "--",
      lowered,
      out,
      "run"
    )
    if status_of(built) == REFUSED_EXIT
      {refused: trim(stderr_of(built))}
    elsif status_of(built) != 0
      raise(
        :bench,
        "#{path_basename(program)}: bluec crashed compiling it: #{trim(stderr_of(built))}"
      )
    else
      output_of(["chmod", "+x", out])
      {image: out}
    end
  end
end

@doc """
cpu_ms: The processor time of a run.
"""
def cpu_ms(r)
  ms(json_get(r, :user) + json_get(r, :system))
end

@doc """
timed: The time of a command, on the clock and on the processor.
"""
def timed(command, runs, out)
  r = hyperfine(command, runs, out)
  {wall: ms(json_get(r, :mean)), cpu: cpu_ms(r)}
end

@doc """
per_mille: `a` over `b` in per mille, rounded; a zero `b` counts as 0.1 ms.

    per_mille(5, 2.5) #=> 2000
"""
def per_mille(a, b)
  round(a * 1000 / max(b, 0.1))
end

@doc """
output_of: What a command printed. It raises when the command failed.
"""
def output_of(command)
  cap = exec_capture(*command)
  if status_of(cap) != 0
    raise(:bench, "#{join(command, " ")} failed: #{stderr_of(cap)}")
  end
  stdout_of(cap)
end

@doc """
rust_twin: Build the Rust twin `bench/native/<name>.rs` into `out`, at opt-level 3 with one
codegen unit, and answer its path.
"""
def rust_twin(name, out)
  output_of(
    [
      "rustc",
      "--edition",
      "2021",
      "-C",
      "opt-level=3",
      "-C",
      "codegen-units=1",
      "-o",
      out,
      "bench/native/#{name}.rs"
    ]
  )
  out
end

@doc """
tree_command: The run that times the tree-walker: the native tier off, so a machine that holds artifacts for the program still times the walker.

    tree_command("blue", "BLUE_PATH=b", "fib.b") #=> ["env", "BLUE_PATH=b", "BLUE_NATIVE=off", "blue", "run", "--quiet", "fib.b"]
"""
def tree_command(blue, bidamas, program)
  ["env", bidamas, "BLUE_NATIVE=off", blue, "run", "--quiet", program]
end

@doc """
native_commands: The calls that run a program in every way.
"""
def native_commands(blue, spec, work, host)
  name = spec.name
  bidamas = "BLUE_PATH=#{path_join(cwd, "native/bidamas")}"
  program = path_join(cwd, "native/corpus/#{name}.b")
  big_program = if spec.big.nil?
    program
  else
    mkdir_p(path_join(work, "big"))
    p = path_join(work, "big", "#{name}.b")
    write_program(p, scaled_source(read_file(program), spec.big))
    p
  end
  image = trim(
    output_of(
      [
        "env",
        bidamas,
        blue,
        "run",
        "--quiet",
        "native/build/host.b",
        big_program,
        path_join(work, name),
        path_join(cwd, "native/seam")
      ]
    )
  )
  rust = path_join(work, "#{name}-rust")
  rust_twin(name, rust)
  arg = fn(n)
    if n.nil?
      []
    else
      [to_s(n)]
    end
  end
  bluec = if member?("bluec", map((p) -> p.name, paths_on(host)))
    bluec_image(blue, big_program, path_join(work, "#{name}-bluec"))
  end
  {
    tree: tree_command(blue, bidamas, program),
    vm: ["env", bidamas, blue, "run", "--quiet", "--vm", program],
    chuuzou: [image],
    bluec:,
    rust: append([rust], arg(spec.big)),
    rust_small: append([rust], arg(spec.n))
  }
end

@doc """
native_row: One program on every path of the host: each agrees with the Rust twin on
what it prints, then each is timed; wall and CPU (user + system) in ms. A
program bluec refuses has no bluec time and carries why under `refused`.
"""
def native_row(blue, spec, work, runs, host)
  name = spec.name
  c = native_commands(blue, spec, work, host)
  if output_of(c.tree) != output_of(c.rust_small)
    raise(:bench, "#{name}: the interpreter prints other than the Rust twin")
  end
  if output_of(c.vm) != output_of(c.rust_small)
    raise(:bench, "#{name}: the VM prints other than the Rust twin")
  end
  if output_of(c.chuuzou) != output_of(c.rust)
    raise(:bench, "#{name}: chuuzou's image prints other than the Rust twin")
  end
  out = path_join(work, "#{name}.json")
  bluec = if c.bluec.nil? or c.bluec[:image].nil?
    nil
  else
    if output_of([c.bluec.image]) != output_of(c.rust)
      raise(
        :bench,
        "#{name}: bluec's executable prints other than the Rust twin"
      )
    end
    timed(c.bluec.image, runs, out)
  end
  {
    name:,
    work: spec.work,
    startup: spec.n.nil?,
    tree: timed(join(c.tree, " "), runs, out),
    vm: timed(join(c.vm, " "), runs, out),
    chuuzou: timed(join(c.chuuzou, " "), runs, out),
    bluec:,
    refused: {
      bluec: if c.bluec.nil?
        nil
      else
        c.bluec[:refused]
      end
    },
    rust: timed(join(c.rust, " "), runs, out)
  }
end

@doc """
bluec_line: A program's bluec row: its time and its ratio to Rust, or what bluec
refuses in it.

    bluec_line({name: "fib", bluec: nil, refused: {bluec: "no code for `x`"}, rust: {wall: 1, cpu: 1}}) #=> "| fib | refused: no code for `x` | 1 (cpu 1) | - |"
"""
def bluec_line(r)
  if r.bluec.nil?
    "| #{r.name} | refused: #{r.refused.bluec} | #{native_cell(r.rust)} | - |"
  else
    "| #{r.name} | #{native_cell(r.bluec)} | #{native_cell(r.rust)} | #{per_mille(r.bluec.cpu, r.rust.cpu)} |"
  end
end

@doc """
native_cell: A time as text.
"""
def native_cell(t)
  "#{t.wall} (cpu #{t.cpu})"
end

@doc """
native_line: The times of a program as a line.
"""
def native_line(r)
  "| #{r.name} | #{native_cell(r.tree)} | #{native_cell(r.vm)} | #{native_cell(r.chuuzou)} | #{native_cell(r.rust)} | #{per_mille(r.chuuzou.cpu, r.rust.cpu)} | #{per_mille(r.vm.cpu * r.work, r.rust.cpu)} | #{per_mille(r.tree.cpu * r.work, r.rust.cpu)} |"
end

@doc """
native_measures: A path's rows: each program's CPU time over Rust's, keyed by program,
path and host.

    native_measures([{name: "fib", work: 2, tree: {cpu: 30}, rust: {cpu: 3}}], {name: "tree", field: :tree, scaled: true}, "darwin") #=> [{key: "fib tree darwin", size: 20000}]
"""
def native_measures(results, path, host)
  map(
    fn(r)
      measurement(
        "#{r.name} #{path.name} #{host}",
        per_mille(get(r, path.field).cpu * work_of(r, path), r.rust.cpu)
      )
    end,
    filter((r) -> get(r, path.field) != nil and r[:startup] != true, results)
  )
end

@doc """
native_lost: The recorded rows of a path whose program now has no time on it (bluec
refuses it): a path that stops compiling a program regresses as surely as one
that slows it.

    native_lost([{kind: "native-ratio", key: "fib bluec linux", size: 900}], [{name: "fib", bluec: nil, refused: {bluec: "no code"}}], {name: "bluec", field: :bluec}, "linux") #=> [[:lost, "native-ratio: fib bluec linux is recorded at 900 and bluec has no time for fib now: no code"]]
"""
def native_lost(rows, results, path, host)
  map(
    fn(r)
      key = "#{r.name} #{path.name} #{host}"
      refusal(
        :lost,
        "native-ratio: #{key} is recorded at #{recorded(rows, "native-ratio", key)} and #{path.name} has no time for #{r.name} now: #{get(r[:refused] or {}, path.field)}"
      )
    end,
    filter(
      fn(r)
        get(r, path.field).nil? and
          recorded(rows, "native-ratio", "#{r.name} #{path.name} #{host}") !=
            nil
      end,
      results
    )
  )
end

@doc """
work_of: How many units of the Rust run's work one run on `path` is: the program's
`work` for a path run at the small `N`, else 1.

    work_of({work: 100}, {scaled: true}) #=> 100
    work_of({work: 100}, {scaled: false}) #=> 1
"""
def work_of(r, path)
  if path.scaled
    r.work
  else
    1
  end
end

@doc """
native_refusals: The times that rose.
"""
def native_refusals(rows, results, host)
  reduce(
    fn(acc, p)
      append(
        append(
          acc,
          failures_within(
            rows,
            "native-ratio",
            native_measures(results, p, host),
            p.permille
          )
        ),
        native_lost(rows, results, p, host)
      )
    end,
    [],
    paths_on(host)
  )
end

@doc """
other_hosts: The recorded native rows of every host but `host`, as measurements, so
recording on one host keeps the others' rows.

    other_hosts([{kind: "native-ratio", key: "fib vm darwin", size: 7}, {kind: "native-ratio", key: "fib vm linux", size: 9}], "linux") #=> [{key: "fib vm darwin", size: 7}]
"""
def other_hosts(rows, host)
  map(
    (r) -> measurement(r.key, r.size),
    filter(
      (r) -> r.kind == "native-ratio" and not ends_with?(r.key, " #{host}"),
      rows
    )
  )
end

@doc """
cpu_slug: A CPU model name as one key word: lower case, each run of other
characters one dash.

    cpu_slug("AMD Ryzen 9 9955HX 16-Core Processor") #=> "amd-ryzen-9-9955hx-16-core-processor"
"""
def cpu_slug(text)
  words = filter(
    (w) -> w != "",
    split(
      join(
        map(
          fn(c)
            if contains?("abcdefghijklmnopqrstuvwxyz0123456789", c)
              c
            else
              " "
            end
          end,
          chars(downcase(trim(text)))
        ),
        ""
      ),
      " "
    )
  )
  join(words, "-")
end

@doc """
machine_name: This machine's CPU model as a slug: the first `model name` of
/proc/cpuinfo on Linux, `machdep.cpu.brand_string` on macOS, or "unknown".

    member?(machine_name("plan9"), ["unknown"]) #=> true
"""
def machine_name(host)
  text = if host == "linux"
    lines = filter(
      (l) -> starts_with?(l, "model name"),
      split(read_or("/proc/cpuinfo", ""), line_break)
    )
    if lines == []
      ""
    else
      trim(after_first(first(lines), ":"))
    end
  elsif host == "darwin"
    json_get(exec_capture("sysctl", "-n", "machdep.cpu.brand_string"), :stdout)
  else
    ""
  end
  if trim(text) == ""
    "unknown"
  else
    cpu_slug(text)
  end
end

@doc """
native_machine: The machine a host's native rows were measured on, as its
baseline records it, or nil when it records none.

    native_machine([{kind: "native-machine", key: "linux amd-x", size: 1}], "linux") #=> "amd-x"
"""
def native_machine(rows, host)
  found = filter(
    (r) -> r.kind == "native-machine" and starts_with?(r.key, "#{host} "),
    rows
  )
  if found != []
    after_first(first(found).key, " ")
  end
end

@doc """
native_gated?: Whether this machine's native ratios are judged against the
host's rows: when the baseline records no machine for the host, or records
this one. Another machine's ratios are advisory, since a ratio to Rust moves
with the CPU (C3's rio rows read 1.5 to 3 times higher on a hosted runner).

    native_gated?([{kind: "native-machine", key: "linux amd-x", size: 1}], "linux", "intel-y") #=> false
"""
def native_gated?(rows, host, machine)
  m = native_machine(rows, host)
  m.nil? or m == machine
end

@doc """
native_judged: The native refusals this machine judges. On the machine the
host's rows were measured on, every ratio past its row and every program a path
stopped running; on any other, only the stopped programs, since a program a path
no longer runs is lost on every CPU and a ratio to Rust is not.

    native_judged([{kind: "native-machine", key: "linux amd-x", size: 1}], [], "linux", "intel-y") #=> []
"""
def native_judged(rows, results, host, machine)
  if native_gated?(rows, host, machine)
    native_refusals(rows, results, host)
  else
    reduce(
      (acc, p) -> append(acc, native_lost(rows, results, p, host)),
      [],
      paths_on(host)
    )
  end
end

@doc """
native_verdict: What the native gate prints and whether it holds, from the rows,
this run's results, the host and the machine: off the machine the host's rows
were measured on, an advisory line first; then every refusal native_judged
names. It holds only when nothing is refused, so a program a path stopped
running is red on every machine.

    native_verdict([], [], "linux", "amd-x") #=> {lines: [], held: true}
"""
def native_verdict(rows, results, host, machine)
  advice = if native_gated?(rows, host, machine)
    []
  else
    [
      "advisory: the #{host} native rows were measured on #{native_machine(rows, host)}; this is #{machine}, so its ratios are shown, not judged, and a program a path stopped running is judged here as everywhere"
    ]
  end
  bad = native_judged(rows, results, host, machine)
  {lines: append(advice, map((b) -> second(b), bad)), held: is_empty(bad)}
end

@doc """
native_command: Compares native programs with the other ways.
"""
def native_command(blue, work, flags)
  runs = 3
  host = host_name
  machine = machine_name(host)
  results = map((n) -> native_row(blue, n, work, runs, host), native_programs)
  write_stdout(
    unlines(
      [
        "| program | tree-walker ms (N) | VM ms (N) | chuuzou ms (big N) | Rust ms (big N) | chuuzou/Rust ‰ | VM/Rust ‰ per unit of work | tree/Rust ‰ per unit of work |",
        "|---|---|---|---|---|---|---|---|"
      ]
    )
  )
  map((r) -> write_stdout(unlines([native_line(r)])), results)
  if member?("bluec", map((p) -> p.name, paths_on(host)))
    write_stdout(
      unlines(
        [
          "",
          "| program | bluec ms (big N) | Rust ms (big N) | bluec/Rust ‰ |",
          "|---|---|---|---|"
        ]
      )
    )
    map((r) -> write_stdout(unlines([bluec_line(r)])), results)
  end
  old = read_or(NATIVE_BASELINE, "")
  rows = parse(old)
  if member?("--record", flags)
    measures = reduce(
      (acc, p) -> append(acc, native_measures(results, p, host)),
      other_hosts(rows, host),
      paths_on(host)
    )
    refused = receipt_refusal(flag(flags, "--receipt"))
    if refused.nil?
      machines = append(
        map(
          (r) -> measurement(r.key, r.size),
          filter(
            fn(r)
              r.kind == "native-machine" and not starts_with?(r.key, "#{host} ")
            end,
            rows
          )
        ),
        [measurement("#{host} #{machine}", 1)]
      )
      write_file(
        NATIVE_BASELINE,
        receipted(
          old,
          flag(flags, "--receipt"),
          concat(
            render("native-machine", machines),
            render("native-ratio", measures)
          )
        )
      )
      true
    else
      write_stdout(unlines(["bench: #{second(refused)}"]))
      false
    end
  else
    v = native_verdict(rows, results, host, machine)
    map((l) -> write_stdout(unlines([l])), v.lines)
    v.held
  end
end

@doc """
LEVER_BASELINE: The file of the recorded changes.
"""
LEVER_BASELINE = "bench/lever.baseline"

@doc """
timed_prepared: The time of a command that needs something done before.
"""
def timed_prepared(command, prepare, runs, out)
  exec_capture(
    "hyperfine",
    "-N",
    "--warmup",
    "1",
    "--runs",
    to_s(runs),
    "--prepare",
    prepare,
    "--export-json",
    out,
    command
  )
  r = json_get(json_parse(read_file(out)), :results)[0]
  {wall: ms(json_get(r, :mean)), cpu: cpu_ms(r)}
end

@doc """
lever_row: One lever on its blue program and its Rust twin: the two print the same,
then each is timed; the blue run starts every time from the store its build left
(a copy restored before each run), so a run never answers from its own last run.
"""
def lever_row(blue, spec, work, runs)
  store = prime(blue, spec, work)
  snapshot = "#{store}-built"
  mkdir_p(store)
  rm_rf(snapshot)
  output_of(["cp", "-R", store, snapshot])
  restore = "rsync -a --delete #{snapshot}/ #{store}/"
  rust = path_join(work, "#{spec.rust}-rust")
  rust_twin(spec.rust, rust)
  file = lever_file(spec, work, spec.value)
  b = lever_run(blue, spec, store, [], file)
  r = append([rust], spec.rust_args)
  if output_of(b) != output_of(r)
    raise(:bench, "#{spec.name}: blue prints other than the Rust twin")
  end
  out = path_join(work, "#{spec.name}.json")
  {
    name: spec.name,
    lever: spec.lever,
    blue: timed_prepared(join(b, " "), restore, runs, out),
    rust: timed(join(r, " "), runs, out)
  }
end

@doc """
lever_measures: Each lever's blue CPU time over its Rust twin's, in per mille, keyed by
lever and host. Below 1000 is faster than Rust.

    lever_measures([{name: "memo", blue: {cpu: 30}, rust: {cpu: 300}}], "darwin") #=> [{key: "memo darwin", size: 100}]
"""
def lever_measures(results, host)
  map(
    (r) -> measurement("#{r.name} #{host}", per_mille(r.blue.cpu, r.rust.cpu)),
    results
  )
end

@doc """
lever_line: The time of a change as a line.
"""
def lever_line(r)
  "| #{r.name} | #{r.lever} | #{native_cell(r.blue)} | #{native_cell(r.rust)} | #{per_mille(r.blue.cpu, r.rust.cpu)} |"
end

@doc """
lever_command: Compares small changes with the same in Rust.
"""
def lever_command(blue, work, flags)
  results = map((l) -> lever_row(blue, l, work, 5), levers)
  write_stdout(
    unlines(
      [
        "| lever row | lever | blue ms | Rust ms | blue/Rust CPU ‰ |",
        "|---|---|---|---|---|"
      ]
    )
  )
  map((r) -> write_stdout(unlines([lever_line(r)])), results)
  host = host_name
  old = read_or(LEVER_BASELINE, "")
  rows = parse(old)
  measures = lever_measures(results, host)
  if member?("--record", flags)
    refused = receipt_refusal(flag(flags, "--receipt"))
    if refused.nil?
      write_file(
        LEVER_BASELINE,
        receipted(
          old,
          flag(flags, "--receipt"),
          render("lever-ratio", measures)
        )
      )
      true
    else
      write_stdout(unlines(["bench: #{second(refused)}"]))
      false
    end
  else
    bad = failures_within(rows, "lever-ratio", measures, 500)
    map((b) -> write_stdout(unlines([second(b)])), bad)
    is_empty(bad)
  end
end

@doc """
REALTIME_BASELINE: The file of the recorded times of a live program.
"""
REALTIME_BASELINE = "bench/realtime.baseline"

@doc """
realtime_book: Where the cab bench (docs/REALTIME-PACK.md, RT.0) keeps its rows, and the command that measures them.

    realtime_book.path #=> "bench/realtime.baseline"
"""
def realtime_book()
  {
    path: REALTIME_BASELINE,
    run: "blue bench/bench.b realtime BLUE CABINE WORKDIR"
  }
end

@doc """
cabine_pin: The cabine commit the cab bench runs: the code the 2026-12-20 upload receipt measured, held fixed so a row moves only when blue does.

    count(cabine_pin) #=> 40
"""
def cabine_pin()
  "385aef2561d600935258d8f7052b00a374df868f"
end

@doc """
upload_receipt: The 2026-12-20 receipt of cabine's mesh upload of casa-praia (33,852 triangles): the blue that measured it and what it cost on the walker.

    upload_receipt.steps #=> 305_181_912
"""
def upload_receipt()
  {
    blue: "/nix/store/lvl6gvzjbk13s3vzaq1zx77j85ldmpzp-blue-with-bidamas/bin/blue",
    steps: 305_181_912,
    bytes: 66_535_550_345,
    permille: 10
  }
end

@doc """
realtime_rows: The cab bench's row set: each a program in bench/realtime (`.cab`, since it reads cabine's words and only resolves inside cabine) run inside the pinned cabine. tessellation reads the casa-praia artifact, expands its shapes and writes the world triangles; normals reads them and builds each GPU mesh (smoothed normals and feature lines); upload is the whole upload the receipt timed, to a scene server that draws nothing; face-normals reads the triangles and takes each face's raw normal through a typed `List(Float)` definition, the row the native tier can answer (RT.3a).

    map((r) -> r.name, realtime_rows) #=> ["tessellation", "normals", "upload", "face-normals"]
"""
def realtime_rows()
  [
    {name: "tessellation", input: :tris},
    {name: "normals", input: :tris},
    {name: "upload", input: :scene},
    {name: "face-normals", input: :tris}
  ]
end

@doc """
realtime_switches: The configuration a cab bench run takes as input, each a switch with its default; `auto` leaves blue's own default. memo is off by default, as the receipt ran it.

    map((s) -> s.name, realtime_switches) #=> %i[door memo native fuse fold]
"""
def realtime_switches()
  [
    {name: :door, default: "auto", env: nil},
    {name: :memo, default: "off", env: "BLUE_MEMO"},
    {name: :native, default: "auto", env: "BLUE_NATIVE"},
    {name: :fuse, default: "auto", env: "BLUE_FUSE"},
    {name: :fold, default: "auto", env: "BLUE_FOLD"}
  ]
end

@doc """
realtime_config: The configuration the flags name: each switch's `--NAME VALUE`, else its default.

    realtime_config(["--door", "vm"]) #=> {door: "vm", memo: "off", native: "auto", fuse: "auto", fold: "auto"}
"""
def realtime_config(flags)
  reduce(
    (acc, s) -> assoc(acc, s.name, flag(flags, "--#{s.name}") or s.default),
    {},
    realtime_switches
  )
end

@doc """
config_label: A configuration as one word: each switch that is not `auto`, as NAME-VALUE, joined by `+`; `auto` when every switch is.

    config_label(realtime_config([])) #=> "memo-off"
    config_label(realtime_config(["--memo", "auto"])) #=> "auto"
    config_label(realtime_config(["--door", "vm", "--native", "on"])) #=> "door-vm+memo-off+native-on"
"""
def config_label(c)
  said = filter((s) -> get(c, s.name) != "auto", realtime_switches)
  if is_empty(said)
    "auto"
  else
    join(map((s) -> "#{s.name}-#{get(c, s.name)}", said), "+")
  end
end

@doc """
config_env: The environment a configuration sets for the measured run: each switch with a variable and a value other than `auto`.

    config_env(realtime_config([])) #=> ["BLUE_MEMO=off"]
"""
def config_env(c)
  map(
    (s) -> "#{s.env}=#{get(c, s.name)}",
    filter(
      (s) -> not s.env.nil? and get(c, s.name) != "auto",
      realtime_switches
    )
  )
end

@doc """
realtime_run: The command that measures one row under a configuration: its environment, the door when one is named, and `--timings`.

    realtime_run("blue", realtime_config(["--door", "vm"]), "/w", "/w/rt-upload.b", ["a"]) #=> ["env", "CABINE_HOME=/w/home", "BLUE_PATH=bidamas", "BLUE_MEMO=off", "blue", "run", "--quiet", "--timings", "--allow", "host", "--door", "vm", "/w/rt-upload.b", "a"]
"""
def realtime_run(blue, c, work, file, args)
  door = if c.door == "auto"
    []
  else
    ["--door", c.door]
  end
  append(
    ["env", "CABINE_HOME=#{path_join(work, "home")}", "BLUE_PATH=bidamas"],
    config_env(c),
    [blue, "run", "--quiet", "--timings", "--allow", "host"],
    door,
    [file],
    args
  )
end

@doc """
realtime_chosen: The rows `--rows a,b` names, in the row set's order; every row without the flag, none when it names none.

    map((r) -> r.name, realtime_chosen(["--rows", "upload,normals"])) #=> ["normals", "upload"]
    realtime_chosen(["--rows", ""]) #=> []
"""
def realtime_chosen(flags)
  named = flag(flags, "--rows")
  if named.nil?
    realtime_rows
  else
    wanted = split(named, ",")
    filter((r) -> member?(r.name, wanted), realtime_rows)
  end
end

@doc """
cab_fixture: The cab the rows load: one artifact layer, casa-praia from the pinned cabine, at the receipt's revision and camera.

    cab_fixture("/c")[:layers][0][:source] #=> "/c/models/casa-praia.tlisp"
"""
def cab_fixture(cabine)
  {
    name: "casa-praia",
    rev: 90,
    layers: [
      {
        kind: "artifact",
        name: "casa-praia",
        source: path_join(cabine, "models/casa-praia.tlisp"),
        strength: "payloads"
      }
    ],
    opinions: [],
    camera: {eye: [24.0, 7.0, -16.0], fov: 70.0, target: [9.0, 2.5, 5.0]},
    history: [],
    future: []
  }
end

@doc """
pinned_cabine: The live program, at a fixed revision.
"""
def pinned_cabine(repo, work)
  dir = path_join(work, "cabine")
  if not path_exists(path_join(dir, "Bluefile"))
    rm_rf(dir)
    mkdir_p(dir)
    tar = path_join(work, "cabine.tar")
    output_of(
      ["git", "-C", repo, "archive", "--format=tar", "-o", tar, cabine_pin]
    )
    output_of(["tar", "-xf", tar, "-C", dir])
  end
  mkdir_p(path_join(work, "home/cabs"))
  write_file(
    path_join(work, "home/cabs/casa-praia.json"),
    json_write(cab_fixture(dir))
  )
  map(
    fn(r)
      write_program(
        path_join(dir, "rt-#{r.name}.b"),
        read_file("bench/realtime/#{r.name}.cab")
      )
    end,
    realtime_rows
  )
  dir
end

@doc """
realtime_cost: A row's measured run as its costs, keyed by row and configuration, with the tier it ran on: the door the run reports.

    realtime_cost("upload", "memo-off", {"steps" => "7", "allocs" => "3", "bytes" => "9", "total" => "4.5", "door" => "walker"}) #=> {name: "upload memo-off", steps: 7, allocs: 3, bytes: 9, ms: 4.5, row: "upload", config: "memo-off", tier: "walker"}
"""
def realtime_cost(row, label, rows)
  jisho::merge(
    cost_of("#{row} #{label}", rows),
    {row:, config: label, tier: rows["door"]}
  )
end

@doc """
launcher: A small project that starts it.
"""
def launcher(blue, work)
  dir = path_join(work, "launch")
  mkdir_p(dir)
  write_file(
    path_join(dir, "Bluefile"),
    unlines(["package(\"cab-bench-launch\", \"0.1.0\")", "schedulers(2)"])
  )
  write_program(
    path_join(dir, "launch.b"),
    read_file("bench/realtime/launch.b")
  )
  output_of([blue, "lock", dir])
  dir
end

@doc """
scened: Runs it with a window that only listens.
"""
def scened(blue, work, command, what)
  dir = launcher(blue, work)
  out = path_join(work, "launch.json")
  rm_rf(out)
  rm_rf(path_join(work, "sink.port"))
  run_checked(
    append(
      [
        "env",
        "-C",
        dir,
        blue,
        "run",
        "--quiet",
        "--allow",
        "host",
        "launch.b",
        blue,
        path_join(cwd, "bench/realtime/sink.b"),
        path_join(work, "sink.port"),
        out
      ],
      command
    ),
    "#{what} (the launcher)"
  )
  cap = json_read(read_file(out))
  if cap["status"] != 0
    raise(:bench, "#{what}: #{cap["stderr"]}")
  end
  {stderr: cap["stderr"]}
end

@doc """
realtime_measure: The cost of one part of it.
"""
def realtime_measure(blue, c, work, dir, r)
  tris = path_join(work, "tris.json")
  if r.name != "tessellation" and r.input == :tris and not path_exists(tris)
    run_in(
      dir,
      realtime_run(blue, c, work, "rt-tessellation.b", [tris]),
      "tessellation"
    )
  end
  stderr = if r.input == :scene
    get(
      scened(
        blue,
        work,
        in_dir(dir, realtime_run(blue, c, work, "rt-#{r.name}.b", ["{scene}"])),
        r.name
      ),
      :stderr
    )
  else
    stderr_of(
      run_in(dir, realtime_run(blue, c, work, "rt-#{r.name}.b", [tris]), r.name)
    )
  end
  realtime_cost(r.name, config_label(c), timing_rows(stderr))
end

@doc """
in_dir: A command run from `dir`, through `env -C`, keeping the command's own environment.

    in_dir("/c", ["env", "A=1", "blue"]) #=> ["env", "-C", "/c", "A=1", "blue"]
"""
def in_dir(dir, command)
  append(["env", "-C", dir], drop(1, command))
end

@doc """
run_in: Runs a command in a directory.
"""
def run_in(dir, command, what)
  run_checked(in_dir(dir, command), what)
end

@doc """
receipt_verdict: The upload row against the 2026-12-20 receipt: its steps and bytes each within the receipt's tolerance, or the misses named.

    receipt_verdict({steps: 305_179_130, bytes: 66_533_787_775}) #=> []
    receipt_verdict({steps: 236_066_480, bytes: 66_533_787_775}) #=> ["steps 236066480 against the receipt's 305181912, past 10 per mille"]
"""
def receipt_verdict(cost)
  r = upload_receipt
  filter(
    (x) -> not x.nil?,
    map(
      fn(k)
        got = get(cost, k)
        want = get(r, k)
        if abs(got - want) * 1000 <= want * r.permille
          nil
        else
          "#{k} #{to_s(got)} against the receipt's #{to_s(want)}, past #{to_s(r.permille)} per mille"
        end
      end,
      %i[steps bytes]
    )
  )
end

@doc """
realtime_line: Such a cost as a line.
"""
def realtime_line(c)
  "| #{c[:row]} | #{c[:config]} | #{c[:tier]} | #{to_s(c[:ms])} | #{to_s(c[:steps])} | #{to_s(c[:allocs])} | #{to_s(c[:bytes])} |"
end

@doc """
realtime_report: Prints those costs, and writes them down.
"""
def realtime_report(costs, out)
  write_stdout(
    unlines(
      append(
        [
          "| row | configuration | tier | ms (not gated) | steps | allocations | bytes |",
          "|---|---|---|---|---|---|---|"
        ],
        map(realtime_line, costs)
      )
    )
  )
  if not out.nil?
    write_file(out, unlines(map(json_write, costs)))
  end
end

@doc """
receipt_check: Whether the costs are those of the receipt.
"""
def receipt_check(costs)
  up = retsu::find_first((c) -> c[:row] == "upload", costs)
  if up.nil?
    write_stdout(unlines(["bench: --against-receipt needs the upload row"]))
    false
  else
    misses = receipt_verdict(up)
    write_stdout(
      unlines(
        append(
          [
            "the upload row against the 2026-12-20 receipt: #{to_s(size(misses))} miss(es)"
          ],
          misses
        )
      )
    )
    is_empty(misses)
  end
end

@doc """
realtime_command: The cab bench: each chosen row under the configuration the flags name, reported with the tier it ran on (`--json FILE` writes one JSON line a row, for DuckDB and the configuration search), then judged against bench/realtime.baseline, recorded with `--record`, or judged against the upload receipt with `--against-receipt`.
"""
def realtime_command(blue, repo, work, flags)
  c = realtime_config(flags)
  mkdir_p(work)
  dir = pinned_cabine(repo, work)
  rm_rf(path_join(work, "tris.json"))
  costs = map(
    (r) -> realtime_measure(blue, c, work, dir, r),
    realtime_chosen(flags)
  )
  realtime_report(costs, flag(flags, "--json"))
  host = host_name
  old = read_or(REALTIME_BASELINE, "")
  rows = parse(old)
  if member?("--against-receipt", flags)
    receipt_check(costs)
  elsif member?("--record", flags)
    record_costs(realtime_book, old, rows, costs, host, flags)
  else
    check_costs(realtime_book, rows, costs, host, size(costs))
  end
end

@doc """
main: Runs the comparison the caller names.
"""
def main()
  if argv[0] == "lever"
    if not lever_command(argv[1], argv[2], drop(3, argv))
      exit_with(1)
    end
  elsif argv[0] == "compile"
    write_stdout(compile_rows(argv[1]))
  elsif argv[0] == "native"
    if not native_command(argv[1], argv[2], drop(3, argv))
      exit_with(1)
    end
  elsif argv[0] == "realtime"
    if not realtime_command(argv[1], argv[2], argv[3], drop(4, argv))
      exit_with(1)
    end
  elsif argv[0] == "cost"
    if not cost_command(argv[1], argv[2], drop(3, argv))
      exit_with(1)
    end
  else
    blue = argv[0]
    langs = [["b", blue], ["py", argv[1]], ["rb", argv[2]]]
    scripts(blue, langs, argv[3], to_int(argv[4] rescue "10"))
  end
end

@doc """
example_rows: A record for the tests.
"""
def example_rows()
  parse(
    unlines(
      [
        "# receipt: first measure",
        "bench-steps: fib 1000",
        "bench-allocs: fib darwin 500",
        "bench-allocs: fib linux 520",
        "bench-bytes: fib darwin 9000"
      ]
    )
  )
end

@doc """
example_cost: A cost for the tests.
"""
def example_cost(steps, allocs, bytes)
  {name: "fib", steps:, allocs:, bytes:, ms: 1.0}
end

test "a native path past its ratio to Rust is refused, and one within it holds"
  results = [
    {
      name: "fib",
      work: 1,
      tree: {cpu: 300},
      vm: {cpu: 250},
      chuuzou: {cpu: 11},
      rust: {cpu: 10}
    }
  ]
  rows = parse(
    unlines(
      [
        "native-ratio: fib tree darwin 30000",
        "native-ratio: fib vm darwin 25000",
        "native-ratio: fib chuuzou darwin 1000"
      ]
    )
  )
  assert native_refusals(rows, results, "darwin") == []
  slow = [
    {
      name: "fib",
      work: 1,
      tree: {cpu: 300},
      vm: {cpu: 250},
      chuuzou: {cpu: 16},
      rust: {cpu: 10}
    }
  ]
  assert size(native_refusals(rows, slow, "darwin")) == 1
  assert size(native_refusals([], results, "darwin")) == 3
end

test "bluec is gated on linux only, and a program it stops compiling is lost"
  fast = {
    name: "fib",
    work: 1,
    tree: {cpu: 300},
    vm: {cpu: 250},
    chuuzou: {cpu: 11},
    bluec: {cpu: 20},
    refused: {bluec: nil},
    rust: {cpu: 10}
  }
  rows = parse(
    unlines(
      [
        "native-ratio: fib tree linux 30000",
        "native-ratio: fib vm linux 25000",
        "native-ratio: fib chuuzou linux 1100",
        "native-ratio: fib bluec linux 2000"
      ]
    )
  )
  assert native_refusals(rows, [fast], "linux") == []
  slow = {**fast, bluec: {cpu: 40}}
  assert size(native_refusals(rows, [slow], "linux")) == 1
  gone = {**fast, bluec: nil, refused: {bluec: "no code for `x`"}}
  assert map(first, native_refusals(rows, [gone], "linux")) == [:lost]
  assert size(native_refusals([], [fast], "darwin")) == 3
end

test "a cost within every tolerance holds"
  j = judged(example_rows, [example_cost(1005, 510, 9180)], "darwin")
  assert j[:refusals] == []
  assert j[:fell] == []
  assert get(
    judged(example_rows, [example_cost(996, 499, 8990)], "darwin"),
    :fell
  ) == []
  assert get(
    judged(example_rows, [example_cost(900, 500, 9000)], "darwin"),
    :fell
  ) == [{key: "fib", size: 900}]
  assert j[:unhosted] == []
end

test "steps past their tolerance name the workload and the delta"
  j = judged(example_rows, [example_cost(1200, 500, 9000)], "darwin")
  assert size(j[:refusals]) == 1
  assert second(j[:refusals][0]) ==
    "bench-steps: fib measures 1200, past its recorded 1000 by 200, beyond its 5 per mille tolerance"
end

test "allocations are judged against this host's row only"
  j = judged(example_rows, [example_cost(1000, 530, 9000)], "darwin")
  assert includes(
    second(j[:refusals][0]),
    "bench-allocs: fib darwin measures 530"
  )
  held = judged(example_rows, [example_cost(1000, 530, 9000)], "linux")
  assert held[:unhosted] == ["bench-bytes"]
  assert held[:refusals] == []
end

test "a host with no hosted rows is advisory for them, and steps still gate"
  j = judged(example_rows, [example_cost(2000, 1, 1)], "freebsd")
  assert j[:unhosted] == %w[bench-allocs bench-bytes]
  assert size(j[:refusals]) == 1
end

test "a new workload is refused, never read as held"
  j = judged(
    example_rows,
    [
      example_cost(1000, 500, 9000),
      {name: "new", steps: 1, allocs: 1, bytes: 1, ms: 1.0}
    ],
    "darwin"
  )
  assert size(j[:refusals]) == 3
end

test "a record banks a fall, keeps the row for a rise within tolerance, and refuses a raise without a reason"
  assert raises(example_rows, [example_cost(900, 505, 9000)], "darwin") == []
  text = baseline_text(
    unlines(["# receipt: first measure"]),
    nil,
    example_rows,
    [example_cost(900, 505, 9000)],
    "darwin"
  )
  assert text ==
    unlines(
      [
        "# receipt: first measure",
        "bench-steps: fib 900",
        "bench-allocs: fib darwin 500",
        "bench-allocs: fib linux 520",
        "bench-bytes: fib darwin 9000"
      ]
    )
  assert raises(example_rows, [example_cost(1004, 500, 9000)], "darwin") == []
  up = raises(example_rows, [example_cost(1100, 500, 9000)], "darwin")
  assert size(up) == 1
  assert includes(second(up[0]), "past its recorded 1000 by 100")
end

test "a timings report reads by key, so a moved row does not shift a count"
  rows = timing_rows(
    unlines(
      ["eval        1.0 ms", "allocs   12", "steps    7", "total  3.5 ms"]
    )
  )
  assert cost_of("x", rows) ==
    {name: "x", steps: 7, allocs: 12, bytes: nil, ms: 3.5}
end

test "a raised row needs a typed reason, and an untyped one is refused by name"
  assert receipt_refusal(nil).nil?
  assert receipt_refusal("capability: hex words").nil?
  assert includes(
    second(receipt_refusal("slower is fine")),
    "got \"slower is fine\""
  )
  assert not receipt_refusal("speed: why").nil?
  assert not receipt_refusal("measurement:").nil?
  assert not record_costs(
    cost_book,
    "",
    example_rows,
    [example_cost(1100, 500, 9000)],
    "darwin",
    ["--receipt", "faster later"]
  )
end

test "a lever slower than its recorded ratio to Rust is refused"
  rows = parse(unlines(["lever-ratio: memo darwin 100"]))
  fast = [{name: "memo", blue: {cpu: 30}, rust: {cpu: 300}}]
  slow = [{name: "memo", blue: {cpu: 300}, rust: {cpu: 300}}]
  assert failures_within(
    rows,
    "lever-ratio",
    lever_measures(fast, "darwin"),
    500
  ) == []
  assert size(
    failures_within(rows, "lever-ratio", lever_measures(slow, "darwin"), 500)
  ) == 1
end

test "a program with no N is not timed against its Rust twin", {kind: :unit}
  path = {name: "tree", field: :tree, scaled: true}
  timed_one = {name: "fib", work: 2, tree: {cpu: 30}, rust: {cpu: 3}}
  startup = {
    name: "mutual",
    work: 1,
    startup: true,
    tree: {cpu: 1},
    rust: {cpu: 1}
  }
  assert native_measures([timed_one, startup], path, "linux") ==
    [{key: "fib tree linux", size: 20000}]
end

test "the receipt bench advises for an unhosted kind is one its own validator takes"
  advice = unhosted_advice(cost_book, "bench-allocs", "linux")
  given = before_first(after_first(advice, "--receipt \""), "\"")
  assert given == "first-measure: linux bench-allocs"
  assert receipt_refusal(given).nil?
end

test "off the machine that measured the rows, a program a path stopped running is still red, and a slower ratio is shown, not judged"
  rows = parse(
    unlines(
      [
        "native-machine: linux amd-x 1",
        "native-ratio: fib tree linux 30000",
        "native-ratio: fib vm linux 25000",
        "native-ratio: fib chuuzou linux 1100",
        "native-ratio: fib bluec linux 2000"
      ]
    )
  )
  fast = {
    name: "fib",
    work: 1,
    tree: {cpu: 300},
    vm: {cpu: 250},
    chuuzou: {cpu: 11},
    bluec: {cpu: 20},
    refused: {bluec: nil},
    rust: {cpu: 10}
  }
  slow = {**fast, bluec: {cpu: 40}}
  gone = {**fast, bluec: nil, refused: {bluec: "no code for `x`"}}
  assert native_judged(rows, [slow], "linux", "intel-y") == []
  assert map(first, native_judged(rows, [gone], "linux", "intel-y")) == [:lost]
  assert size(native_judged(rows, [slow], "linux", "amd-x")) == 1
  assert map(first, native_judged(rows, [gone], "linux", "amd-x")) == [:lost]
  assert native_judged(rows, [fast], "linux", "intel-y") == []
end

test "the native gate holds off the recorded machine only when no program is lost, and says its ratios are advisory there"
  rows = parse(
    unlines(
      ["native-machine: linux amd-x 1", "native-ratio: fib bluec linux 2000"]
    )
  )
  fast = {
    name: "fib",
    work: 1,
    tree: {cpu: 300},
    vm: {cpu: 250},
    chuuzou: {cpu: 11},
    bluec: {cpu: 20},
    refused: {bluec: nil},
    rust: {cpu: 10}
  }
  gone = {**fast, bluec: nil, refused: {bluec: "no code for `x`"}}
  slow = {**fast, bluec: {cpu: 40}}
  off = native_verdict(rows, [gone], "linux", "intel-y")
  assert not off.held
  assert starts_with?(
    first(off.lines),
    "advisory: the linux native rows were measured on amd-x"
  )
  assert includes(retsu::last(off.lines), "bluec has no time for fib now")
  shown = native_verdict(rows, [slow], "linux", "intel-y")
  assert shown.held
  assert size(shown.lines) == 1
  judged = native_verdict(rows, [slow], "linux", "amd-x")
  assert not judged.held
  assert not starts_with?(first(judged.lines), "advisory")
end

test "native rows are judged only on the machine that measured them", {
  kind: :unit
}
  rows = [{kind: "native-machine", key: "linux amd-ryzen-9", size: 1}]
  assert native_gated?(rows, "linux", "amd-ryzen-9")
  assert not native_gated?(rows, "linux", "amd-epyc-7763")
  assert native_gated?(rows, "darwin", "apple-m1-max")
  assert native_gated?([], "linux", "anything")
  assert native_machine(rows, "linux") == "amd-ryzen-9"
  assert native_machine(rows, "darwin").nil?
  assert cpu_slug("  Apple M1 Max ") == "apple-m1-max"
  assert machine_name("plan9") == "unknown"
end

test "the cab bench with no rows chosen reports none and holds"
  assert realtime_chosen(["--rows", ""]) == []
  assert check_costs(realtime_book, [], [], "darwin", 0)
end

test "a cab bench row past its ratchet is red and names the row"
  rows = parse(
    unlines(
      [
        "bench-steps: upload memo-off 1000",
        "bench-allocs: upload memo-off darwin 500",
        "bench-bytes: upload memo-off darwin 9000"
      ]
    )
  )
  held = realtime_cost(
    "upload",
    "memo-off",
    {
      "steps" => "1000",
      "allocs" => "500",
      "bytes" => "9000",
      "total" => "1.0",
      "door" => "walker"
    }
  )
  risen = assoc(held, :steps, 1100)
  assert judged(rows, [held], "darwin")[:refusals] == []
  bad = judged(rows, [risen], "darwin")[:refusals]
  assert size(bad) == 1
  assert includes(second(bad[0]), "upload memo-off")
end

test "the upload row is held to the receipt in steps and bytes alike"
  r = upload_receipt
  assert receipt_verdict({steps: r.steps, bytes: r.bytes}) == []
  assert size(receipt_verdict({steps: r.steps, bytes: r.bytes * 2})) == 1
end
