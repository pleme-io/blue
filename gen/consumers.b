use("hadome", %i[failures orphans parse shrunk])
use("moji", %i[after_first after_last before_first trim])
use("retsu", %i[concat_lists flat_map is_empty reject size])
use("shisutemu", %i[status_of stderr_of stdout_of])
use("tesuto", %i[level level_of settle])
use("yomi")

@doc """
entries: How strictly each consumer is held.
"""
def entries()
  [
    level(
      "*",
      :enforce,
      "a repository that runs blue stays green at this blue: a canonical or format rule lands on main only after every consumer is written in it"
    )
  ]
end

@doc """
recorded: The failures that were known when the record was made.
"""
def recorded()
  unlines(
    [
      "refused: arnes:gen/kernel-ratchet.b:B0085 1",
      "refused: bidama-fuuin:bidamas/fuuin/fuuin.b:B0083 4",
      "refused: bidama-fuuin:gen/heni-gate.b:B0092 1",
      "refused: bidama-fuuin:tests/synod.b:B0092 1",
      "refused: bidama-houshi:bidamas/houshi/chozou/kiibariu/kiibariu.b:B0083 12",
      "refused: bidama-houshi:bidamas/houshi/chozou/sutoriimu/sutoriimu.b:B0083 11",
      "refused: bidama-houshi:bidamas/houshi/chozou/teeburu/teeburu.b:B0083 3",
      "refused: bidama-houshi:bidamas/houshi/mitoshi/rogu/rogu.b:B0083 2",
      "refused: bidama-houshi:bidamas/houshi/mitoshi/tsuiseki/tsuiseki.b:B0083 1",
      "refused: bidama-houshi:bidamas/houshi/shinchoku/shinchoku.b:B0083 1",
      "refused: bidama-houshi:bidamas/houshi/shinchoku/shinchoku.b:B0084 4",
      "refused: bidama-houshi:checks/heni.b:B0092 1",
      "refused: bidama-houshi:checks/peers.b:B0092 1",
      "refused: bidama-hyouji:bidamas/hyouji/kodou/kodou.b:B0083 7",
      "refused: bidama-hyouji:gen/heni-gate.b:B0092 1",
      "refused: bidama-hyouji:tests/wire.b:B0092 1",
      "refused: bidama-hyouji:tests/wire/gossip.b:B0001 2",
      "refused: bidama-sendan:bidamas/sendan/kakehashi/hyouka/hyouka.b:B0083 1",
      "refused: bidama-sendan:bidamas/sendan/kakehashi/kijun/kijun.b:B0083 4",
      "refused: bidama-sendan:bidamas/sendan/kakehashi/kirikae/kirikae.b:B0083 6",
      "refused: bidama-sendan:bidamas/sendan/kakehashi/kirikae/kirikae.b:B0084 5",
      "refused: bidama-sendan:bidamas/sendan/kakehashi/souji/souji.b:B0083 4",
      "refused: bidama-sendan:bidamas/sendan/kakehashi/souji/souji.b:B0084 1",
      "refused: bidama-sendan:bidamas/sendan/kakehashi/tehai/tehai.b:B0083 3",
      "refused: bidama-sendan:bidamas/sendan/keiyu/keiyu.b:B0083 1",
      "refused: bidama-sendan:bidamas/sendan/toride/toride.b:B0083 1",
      "refused: bidama-sendan:bidamas/sendan/toride/toride.b:B0084 1",
      "refused: bidama-sendan:bidamas/sendan/ukai/ukai.b:B0083 1",
      "refused: bidama-sendan:bidamas/sendan/utsushi/utsushi.b:B0083 3",
      "refused: bidama-sendan:bidamas/sendan/utsushi/utsushi.b:B0084 6",
      "refused: bidama-sendan:gen/heni-gate.b:B0092 1",
      "refused: bidama-shiryou:bidamas/shiryou/toriyose/kyasshu/kyasshu.b:B0083 1",
      "refused: bidama-shiryou:bidamas/shiryou/toriyose/kyasshu/kyasshu.b:B0084 1",
      "refused: bidama-shiryou:gen/heni-gate.b:B0092 1",
      "refused: bidama-shiryou:gen/kyasshu-keys.b:B0085 1",
      "refused: hanshi:crates/hanshi-core/rules/heartbeat.b:B0001 3",
      "refused: ola-mundo:catalog.b:B0085 1",
      "refused: ola-mundo:ola.b:B0086 1",
      "refused: ola-mundo:ola.b:B0087 1",
      "refused: ola-mundo:ola.b:B0092 1",
      "refused: zukai:crates/zukai-confluence/tests/pages.b:B0001 31",
      "refused: zukai:crates/zukai-kata/tests/patterns.b:B0001 20"
    ]
  )
end

@doc """
producer: The repository the others use.
"""
def producer()
  "blue"
end

@doc """
registry_path: Where the consumers are listed.
"""
def registry_path()
  path_join(getenv("GEN_ROOT", "."), "gen/consumers.json")
end

@doc """
private_path: Where a private consumer's rows live, outside this public tree.
`BLUE_CONSUMERS_PRIVATE` names it; an empty value turns the private registry off,
and then no private row is written or read anywhere.

    ends_with?(private_path, ".json") or private_path == "" #=> true
"""
def private_path()
  getenv(
    "BLUE_CONSUMERS_PRIVATE",
    path_join(
      getenv("HOME", "/"),
      "code/github/pleme-io/nix/docs/knowledge/pleme-io/blue/consumers-private.json"
    )
  )
end

@doc """
public?: A consumer is public only when its recorded visibility says so; a
missing or unknown visibility is private.

    public?({visibility: "public"}) #=> true
    public?({visibility: "private"}) #=> false
    public?({}) #=> false
"""
def public?(c)
  c[:visibility] == "public"
end

@doc """
visibility_from: A repository anyone can read is public; one only a
credential reads is private; one neither reads is unknown.

    visibility_from(true, false) #=> "public"
    visibility_from(false, true) #=> "private"
    visibility_from(false, false) #=> "unknown"
"""
def visibility_from(open, signed)
  if open
    "public"
  elsif signed
    "private"
  else
    "unknown"
  end
end

@doc """
ls_remote_argv: The `git ls-remote` that asks whether a repository answers,
over git, so no REST quota is spent. Anonymous, it reads no git configuration
and no credential, so only a public repository answers it; either way it can
never stop to prompt.

    ls_remote_argv("https://github.com/pleme-io/x.git", true) #=> ["env", "GIT_TERMINAL_PROMPT=0", "GIT_ASKPASS=true", "GIT_SSH_COMMAND=ssh -o BatchMode=yes", "GIT_CONFIG_GLOBAL=/dev/null", "GIT_CONFIG_NOSYSTEM=1", "git", "-c", "credential.helper=", "ls-remote", "--", "https://github.com/pleme-io/x.git", "HEAD"]
    ls_remote_argv("https://github.com/pleme-io/x.git", false) #=> ["env", "GIT_TERMINAL_PROMPT=0", "GIT_ASKPASS=true", "GIT_SSH_COMMAND=ssh -o BatchMode=yes", "git", "ls-remote", "--", "https://github.com/pleme-io/x.git", "HEAD"]
"""
def ls_remote_argv(remote, open)
  quiet = [
    "env",
    "GIT_TERMINAL_PROMPT=0",
    "GIT_ASKPASS=true",
    "GIT_SSH_COMMAND=ssh -o BatchMode=yes"
  ]
  if open
    concat_lists(
      quiet,
      [
        "GIT_CONFIG_GLOBAL=/dev/null",
        "GIT_CONFIG_NOSYSTEM=1",
        "git",
        "-c",
        "credential.helper=",
        "ls-remote",
        "--",
        remote,
        "HEAD"
      ]
    )
  else
    concat_lists(quiet, ["git", "ls-remote", "--", remote, "HEAD"])
  end
end

@doc """
answers?: Whether a repository can be read, with or without a credential.
"""
def answers?(remote, open)
  status_of(exec_capture(*ls_remote_argv(remote, open))) == 0
end

@doc """
visibility_of: Whether a repository is public, private or not to be seen.
"""
def visibility_of(name)
  remote = "https://github.com/pleme-io/#{name}.git"
  open = answers?(remote, true)
  visibility_from(open, not open and answers?(remote, false))
end

@doc """
with_visibility: A consumer with that answer.
"""
def with_visibility(c)
  {**c, visibility: visibility_of(c[:name])}
end

@doc """
lines_of: The lines of a text that are not empty.
"""
def lines_of(text)
  reject((l) -> trim(l) == "", split(text or "", line_break))
end

@doc """
blue_pin?: Whether a locked input is blue.
"""
def blue_pin?(locked)
  map?(locked) and
    locked["type"] == "github" and
    locked["owner"] == "pleme-io" and
    locked["repo"] == "blue"
end

@doc """
direct_inputs: The inputs a flake names itself.
"""
def direct_inputs(doc)
  root = get(doc["nodes"] or {}, doc["root"]) or {}
  inputs = root["inputs"] or {}
  filter(string?, map(retsu::last, map_entries(inputs)))
end

@doc """
flake_pins: The blues that a flake locks.
"""
def flake_pins(text)
  if text.nil?
    []
  else
    doc = json_read(text)
    roots = direct_inputs(doc)
    flat_map(
      sort_keyed(retsu::first, map_entries(doc["nodes"] or {})),
      fn(entry)
        locked = entry[1]["locked"]
        if blue_pin?(locked)
          [
            {
              kind: :flake,
              node: entry[0],
              rev: locked["rev"],
              direct: member?(entry[0], roots)
            }
          ]
        else
          []
        end
      end
    )
  end
end

@doc """
flake_inputs: The repositories that a flake locks.
"""
def flake_inputs(text)
  if text.nil?
    []
  else
    distinct(
      flat_map(
        map_entries(json_read(text)["nodes"] or {}),
        fn(entry)
          locked = entry[1]["locked"]
          if map?(locked) and locked["owner"] == "pleme-io"
            [locked["repo"]]
          else
            []
          end
        end
      )
    )
  end
end

@doc """
blue_source: The revision of blue in a line of a Cargo lock, or nil.
"""
def blue_source(line)
  prefix = "source = \"git+https://github.com/pleme-io/blue"
  l = trim(line)
  if starts_with?(l, prefix)
    rest = after_first(l, prefix)
    if starts_with?(rest, "?") or
        starts_with?(rest, "#") or
        starts_with?(rest, ".git")
      before_first(after_last(rest, "#"), "\"")
    end
  end
end

@doc """
field: A field of a block, or nil.
"""
def field(block, key)
  hit = filter((l) -> starts_with?(trim(l), "#{key} = \""), lines_of(block))
  if hit != []
    before_first(after_first(retsu::first(hit), "\""), "\"")
  end
end

@doc """
crate_pin: The published blue in a block of a Cargo lock, or nil.
"""
def crate_pin(block)
  name = field(block, "name") or ""
  source = field(block, "source") or ""
  if starts_with?(name, "blue-lang-") and starts_with?(source, "registry+")
    {kind: :crate, rev: field(block, "version")}
  end
end

@doc """
cargo_pins: The blues that a Cargo lock holds.
"""
def cargo_pins(text)
  revs = distinct(reject((r) -> r.nil?, map(blue_source, lines_of(text))))
  crates = distinct(
    reject((p) -> p.nil?, map(crate_pin, split(text or "", "[[package]]")))
  )
  append(map((r) -> {kind: :cargo, rev: r}, revs), crates)
end

@doc """
setup_pins: The blue that a workflow sets up.
"""
def setup_pins(texts)
  if any?((t) -> contains?(t, "pleme-io/actions/blue-setup@"), texts)
    [{kind: :setup, rev: "main"}]
  else
    []
  end
end

@doc """
consumer: A repository with its files, its blues and its inputs.
"""
def consumer(name, files, pins, inputs)
  {name:, files:, pins:, inputs:}
end

@doc """
pin_refusal: What is wrong with a pin, or nil.
"""
def pin_refusal(p)
  if not map?(p)
    "has a pin that is not an entry"
  elsif not member?(p[:kind], %i[flake cargo crate setup])
    "has a pin of kind #{to_s(p[:kind])}, not flake, cargo, crate or setup"
  elsif not string?(p[:rev]) or p[:rev] == ""
    "has a #{to_s(p[:kind])} pin with no rev"
  end
end

@doc """
consumer_refusal: What is wrong with a consumer, or nil.
"""
def consumer_refusal(c)
  if not map?(c)
    "is not an entry"
  elsif not string?(c[:name]) or c[:name] == ""
    "names no repository"
  elsif c[:name] == producer
    "is blue itself, which its own gates hold"
  elsif not list?(c[:files]) or is_empty(c[:files])
    "lists no .b file"
  elsif not every?((f) -> string?(f) and ends_with?(f, ".b"), c[:files])
    "lists a file that is not a .b file"
  elsif not list?(c[:pins])
    "has no pin list"
  else
    find_first_refusal(map(pin_refusal, c[:pins]))
  end
end

@doc """
public_refusal: A row in the public registry is refused unless it is recorded
public; its place is the private registry.

    public_refusal({name: "a", files: ["a.b"], pins: [], visibility: "private"}) #=> "is not recorded public, so its row belongs in the private registry"
"""
def public_refusal(c)
  if map?(c) and consumer_refusal(c).nil? and not public?(c)
    "is not recorded public, so its row belongs in the private registry"
  else
    consumer_refusal(c)
  end
end

@doc """
find_first_refusal: The first thing that is wrong, or nil.
"""
def find_first_refusal(rs)
  hit = reject((r) -> r.nil?, rs)
  if hit != []
    retsu::first(hit)
  end
end

@doc """
settle_consumers: The consumers that are listed right, and the refused ones.
"""
def settle_consumers(cs, judge)
  judged = map((c) -> [c, judge(c)], cs)
  names = map((j) -> j[0][:name], filter((j) -> j[1].nil?, judged))
  twice = filter(
    (n) -> count(filter((m) -> m == n, names)) > 1,
    distinct(names)
  )
  {
    consumers: map(
      retsu::first,
      filter((j) -> j[1].nil? and not member?(j[0][:name], twice), judged)
    ),
    refused: concat_lists(
      map((j) -> {entry: j[0], why: j[1]}, filter((j) -> j[1] != nil, judged)),
      map((n) -> {entry: {name: n}, why: "is listed twice"}, twice)
    )
  }
end

@doc """
carriers: The consumers through which another one gets blue.
"""
def carriers(c, cs)
  map(
    (o) -> o[:name],
    filter((o) -> member?(c[:name], o[:inputs] or []) and o[:pins] != [], cs)
  )
end

@doc """
pin_text: A pin as text.
"""
def pin_text(p)
  if p[:kind] == :flake
    "flake #{p[:node]}@#{take_text(p[:rev], 7)}"
  elsif p[:kind] == :cargo
    "cargo @#{take_text(p[:rev], 7)}"
  elsif p[:kind] == :crate
    "crates.io blue-lang @#{p[:rev]}"
  else
    "blue-setup @#{p[:rev]}"
  end
end

@doc """
take_text: The first letters of a text.
"""
def take_text(s, n)
  join(take(n, chars(s)), "")
end

@doc """
pins_text: How a consumer gets blue, as text.
"""
def pins_text(c, cs)
  if c[:pins] != []
    join(map(pin_text, c[:pins]), ", ")
  elsif carriers(c, cs) != []
    "carried by #{join(carriers(c, cs), ", ")}"
  else
    "no pin: whatever blue is on PATH"
  end
end

@doc """
to_row: A consumer as the registry keeps it.
"""
def to_row(c)
  {
    "name" => c[:name],
    "files" => c[:files],
    "inputs" => c[:inputs],
    "visibility" => c[:visibility],
    "pins" => map(
      fn(p)
        {
          "kind" => to_s(p[:kind]),
          "node" => p[:node],
          "rev" => p[:rev],
          "direct" => p[:direct]
        }
      end,
      c[:pins]
    )
  }
end

@doc """
kind_of: The kind of a pin, from its word.
"""
def kind_of(text)
  if text == "flake"
    :flake
  elsif text == "cargo"
    :cargo
  elsif text == "setup"
    :setup
  elsif text == "crate"
    :crate
  else
    text
  end
end

@doc """
from_row: A consumer read from the registry.
"""
def from_row(r)
  c = consumer(
    r["name"],
    r["files"],
    map(
      fn(p)
        {
          kind: kind_of(p["kind"]),
          node: p["node"],
          rev: p["rev"],
          direct: p["direct"]
        }
      end,
      r["pins"] or []
    ),
    r["inputs"] or []
  )
  {**c, visibility: r["visibility"]}
end

@doc """
read_registry: What the registry holds.
"""
def read_registry(text)
  doc = json_read(text)
  {
    consumers: map(from_row, doc["consumers"] or []),
    swept: doc["swept"] or {},
    held: (doc["private"] or {})["count"] or 0
  }
end

@doc """
render_registry: The public registry. Only a row recorded public is written; every
other row is counted, never named, so no path writes a private consumer here.

    json_read(render_registry([{name: "x", files: ["x.b"], pins: [], inputs: [], visibility: "private"}], 2, {}))["private"] #=> {"count" => 3}
"""
def render_registry(cs, held, swept)
  json_stringify(
    {
      "consumers" => map(
        to_row,
        sort_keyed((c) -> c[:name], filter(public?, cs))
      ),
      "private" => {"count" => held + size(reject(public?, cs))},
      "swept" => swept
    }
  )
end

@doc """
read_private: What the private registry holds, or nil when there is none.
"""
def read_private(path)
  if path != "" and is_file?(path)
    read_private_text(read_file(path))
  end
end

@doc """
read_private_text: The same, from its text.
"""
def read_private_text(text)
  doc = json_read(text)
  {
    consumers: map(from_row, doc["consumers"] or []),
    recorded: doc["recorded"] or [],
    holds: doc["levels"] or []
  }
end

@doc """
render_private: The private registry as text.
"""
def render_private(cs, recorded, holds)
  json_stringify(
    {
      "consumers" => map(to_row, sort_keyed((c) -> c[:name], cs)),
      "recorded" => sort_keyed((l) -> l, recorded),
      "levels" => holds
    }
  )
end

@doc """
held_level: The level a private hold names, or nil for a word that is no level.

    held_level("audit") #=> :audit
    held_level("loud") #=> nil
"""
def held_level(word)
  get({"enforce" => :enforce, "audit" => :audit, "off" => :off}, word)
end

@doc """
private_levels: The policy entries the private registry holds, `level(REPO,
level, why)` as `{scope:, level:, why:}` rows, each for a private consumer: a
private repository is held where its name may be written, never in the public
`entries`. A row for a name the private registry does not list, or with no
level, is dropped alone.

    private_levels(nil) #=> []
    size(private_levels({consumers: [{name: "p"}], holds: [{"scope" => "p", "level" => "audit", "why" => "w"}, {"scope" => "q", "level" => "audit", "why" => "w"}]})) #=> 1
"""
def private_levels(priv)
  if priv.nil?
    []
  else
    names = map((c) -> c[:name], priv[:consumers])
    flat_map(
      priv[:holds] or [],
      fn(h)
        lv = held_level(h["level"])
        if lv.nil? or not member?(h["scope"], names)
          []
        else
          [level(h["scope"], lv, h["why"])]
        end
      end
    )
  end
end

@doc """
recorded_name: The consumer a recorded failure is about.
"""
def recorded_name(line)
  trim(before_first(after_first(trim(line), "refused:"), ":"))
end

@doc """
unorphaned: The recorded rows left once every row nothing measures any more is
dropped, as `sweep --record` writes the private registry. A row is an orphan
only when every consumer was reached, and dropping one hides no debt, so it is
dropped whether or not another consumer is red.

    unorphaned(["refused: a:a.b:B0001 1", "refused: z:z.b:B0085 1"], ["z:z.b:B0085"]) #=> ["refused: a:a.b:B0001 1"]
    unorphaned(["refused: a:a.b:B0001 1"], []) #=> ["refused: a:a.b:B0001 1"]
"""
def unorphaned(rows, gone)
  reject(
    fn(l)
      r = hadome::parse_line(l)
      not r.nil? and member?(r[:key], gone)
    end,
    rows
  )
end

@doc """
leaked_rows: Every recorded row in this public file whose consumer is not a public
row of the registry.

    leaked_rows(["refused: a:a.b:B0001 1", "refused: z:z.b:B0001 1"], [{name: "a"}]) #=> ["refused: z:z.b:B0001 1"]
"""
def leaked_rows(lines, public_cs)
  names = map((c) -> c[:name], public_cs)
  reject((l) -> member?(recorded_name(l), names), lines)
end

@doc """
codes_of: The rules in a listing.
"""
def codes_of(listing)
  distinct(
    filter(
      (w) -> starts_with?(w, "B") and count(chars(w)) == 5,
      map((l) -> retsu::first(split(trim(l), " ")), lines_of(listing))
    )
  )
end

@doc """
unswept: The rules that no sweep has covered.
"""
def unswept(codes, swept)
  reject((c) -> member?(c, swept["codes"] or []), codes)
end

@doc """
known_codes: Every rule this blue has.
"""
def known_codes(blue)
  codes_of(stdout_of(exec_capture(blue, "explain", "--list")))
end

@doc """
unswept_line: What is said when rules were not swept.
"""
def unswept_line(missing)
  "unswept: #{join(missing, ", ")}. Run blue gen/consumers.b sweep --record once every consumer is green at this blue"
end

@doc """
swept: Refuses a rule that no sweep has covered.
"""
def swept(blue)
  missing = unswept(
    known_codes(blue),
    read_registry(read_file(registry_path))[:swept]
  )
  if missing == []
    write_stderr(
      unlines(
        ["🟢 consumers: every rule code this blue knows is in the swept set"]
      )
    )
  else
    write_stderr(unlines(["🔴 consumers: #{unswept_line(missing)}"]))
    exit_with(1)
  end
end

@doc """
error_codes: The rules that refuse a file.
"""
def error_codes(check_out)
  diags = map(
    json_read,
    filter((l) -> starts_with?(l, "{"), lines_of(check_out))
  )
  map(
    (d) -> d["code"],
    filter((d) -> d["severity"] == "error" and d["waiver"].nil?, diags)
  )
end

@doc """
node_tree: A tree in the form both readers share.
"""
def node_tree(n)
  if n[2] == :nil
    [n[0], n[1], :nil]
  elsif n[2] == :list
    [n[0], n[1], :list, map(node_tree, n[3])]
  elsif member?(n[2], %i[quote quasiquote unquote unquote_splice])
    [n[0], n[1], n[2], node_tree(n[3])]
  else
    n
  end
end

@doc """
reads_alike?: Whether blue's own reader reads a file as the Rust one does.
"""
def reads_alike?(rust_status, rust_out, text)
  mine = begin
    json_read(json_stringify(map(node_tree, yomi::parse(text))))
  rescue _e
    :refused
  end
  if rust_status != 0
    mine == :refused
  else
    mine != :refused and mine == json_read(rust_out)
  end
end

@doc """
measure: What is wrong with one file.
"""
def measure(name, file, fmt_status, check_out, alike)
  codes = error_codes(check_out)
  fmt = if fmt_status != 0
    [{key: "#{name}:#{file}:fmt", size: 1}]
  else
    []
  end
  reader = if alike
    []
  else
    [{key: "#{name}:#{file}:reader", size: 1}]
  end
  concat_lists(
    concat_lists(fmt, reader),
    map(
      fn(c)
        {key: "#{name}:#{file}:#{c}", size: count(filter((x) -> x == c, codes))}
      end,
      sort_keyed((c) -> c, distinct(codes))
    )
  )
end

@doc """
verdict: How one consumer stands.
"""
def verdict(level, rows, measurements, reached)
  if level == :off
    {state: :off, failures: []}
  elsif not reached
    {state: :blind, failures: []}
  else
    fs = failures(rows, "refused", measurements)
    if fs == []
      {state: :green, failures: []}
    elsif level == :audit
      {state: :audit, failures: fs}
    else
      {state: :red, failures: fs}
    end
  end
end

@doc """
judge_all: How every consumer stands.
"""
def judge_all(settled, rows, measured)
  verdicts = map(
    fn(m)
      {
        name: m[:name],
        **verdict(
          level_of(settled, m[:name]),
          rows,
          m[:measurements],
          m[:reached]
        )
      }
    end,
    measured
  )
  live = flat_map(measured, (m) -> map((x) -> x[:key], m[:measurements]))
  {
    verdicts:,
    red: filter((v) -> v[:state] == :red, verdicts),
    shrunk: shrunk(
      rows,
      "refused",
      flat_map(measured, (m) -> m[:measurements])
    ),
    orphans: if every?((m) -> m[:reached], measured)
      orphans(rows, "refused", live)
    else
      []
    end
  }
end

@doc """
symbol: The symbol of a state.
"""
def symbol(state)
  get({green: "✅", red: "❌", audit: "⚠️", off: "➖", blind: "➖"}, state)
end

@doc """
report_lines: The report, one line for each consumer.
"""
def report_lines(judged, cs, refused)
  append(
    map(
      fn(v)
        c = find_first_named(v[:name], cs)
        pins = if c.nil?
          ""
        else
          " (#{pins_text(c, cs)})"
        end
        head = "#{symbol(v[:state])} #{v[:name]}#{pins}: #{to_s(v[:state])}"
        join_lines(
          concat_lists([head], map((f) -> "    #{second(f)}", v[:failures]))
        )
      end,
      judged[:verdicts]
    ),
    map(
      (r) -> "⚠️ registry entry #{to_s(r[:entry][:name])} #{r[:why]}",
      refused
    ),
    map(
      fn(m)
        "⚠️ #{m[:key]} measures #{to_s(m[:size])}, below its record: tighten recorded"
      end,
      judged[:shrunk]
    ),
    map(
      fn(k)
        "⚠️ #{k} is recorded and no longer measured: drop its row; sweep --record drops a private one"
      end,
      judged[:orphans]
    )
  )
end

@doc """
find_first_named: The consumer with this name, or nil.
"""
def find_first_named(n, cs)
  hit = filter((c) -> c[:name] == n, cs)
  if hit != []
    retsu::first(hit)
  end
end

@doc """
git_in: What git did in a repository.
"""
def git_in(dir, args)
  exec_capture("git", "-C", dir, *args)
end

@doc """
ref_of: The ref that stands for a repository's main branch.
"""
def ref_of(dir)
  if status_of(git_in(dir, %w[rev-parse -q --verify origin/HEAD])) == 0
    "origin/HEAD"
  elsif status_of(git_in(dir, %w[rev-parse -q --verify origin/main])) == 0
    "origin/main"
  else
    "HEAD"
  end
end

@doc """
show: A file at a ref, or nil.
"""
def show(dir, ref, path)
  cap = git_in(dir, ["show", "#{ref}:#{path}"])
  if status_of(cap) == 0
    stdout_of(cap)
  end
end

@doc """
tracked: Every file at a ref.
"""
def tracked(dir, ref)
  lines_of(stdout_of(git_in(dir, ["ls-tree", "-r", "--name-only", ref])))
end

@doc """
probe: A repository as a consumer, or nil when it holds no blue.
"""
def probe(dir)
  ref = ref_of(dir)
  all = tracked(dir, ref)
  files = filter((f) -> ends_with?(f, ".b"), all)
  if files == []
    nil
  else
    workflows = filter(
      (f) -> ends_with?(f, ".yml") or ends_with?(f, ".yaml"),
      all
    )
    lock = show(dir, ref, "flake.lock")
    consumer(
      path_basename(dir),
      files,
      append(
        flake_pins(lock),
        cargo_pins(show(dir, ref, "Cargo.lock")),
        setup_pins(map((f) -> show(dir, ref, f) or "", workflows))
      ),
      flake_inputs(lock)
    )
  end
end

@doc """
derive: Every consumer in the workspace.
"""
def derive(root)
  dirs = filter(
    (d) -> is_dir?(path_join(d, ".git")) and path_basename(d) != producer,
    ls(root)
  )
  reject((c) -> c.nil?, map(probe, dirs))
end

@doc """
workspace: The directory of the repositories.
"""
def workspace()
  getenv(
    "BLUE_CONSUMERS_ROOT",
    path_join(getenv("HOME", "/"), "code/github/pleme-io")
  )
end

@doc """
scratch: Where a consumer's files are put for a sweep.
"""
def scratch(name)
  path_join(getenv("TMPDIR", "/tmp"), "blue-consumers", name)
end

@doc """
reach: Whether a consumer's repository is here, after a clone when one is asked for.
"""
def reach(root, name, clone)
  dir = path_join(root, name)
  if clone and not path_exists(dir)
    mkdir_p(root)
    exec_ok?(
      "git",
      "clone",
      "-q",
      "--depth",
      "1",
      "https://github.com/pleme-io/#{name}.git",
      dir
    )
  elsif path_exists(path_join(dir, ".git"))
    status_of(git_in(dir, %w[fetch -q origin])) == 0
  else
    false
  end
end

@doc """
carried?: Whether the sweep extracts tracked file `f`: blue source, a Bluefile
and its lock, and the host surface `blue-host.json` that `blue check` reads
beside them, without which every host function reads as unbound (B0001).

    carried?("bidamas/a/a.b") #=> true
    carried?("Bluefile.lock") #=> true
    carried?("blue-host.json") #=> true
    carried?("src/main.rs") #=> false
"""
def carried?(f)
  ends_with?(f, ".b") or
    member?(path_basename(f), %w[Bluefile Bluefile.lock blue-host.json])
end

@doc """
data?: Whether tracked file `f` is `.b` data, not a program: it sits in one of
blue's data directories (`blue_lang_pkg::corpus::DATA_DIRECTORIES`: spec rows,
the gap ledger, the verb graph), whose words only its reader binds. The sweep
formats and reads such a file, and never checks it, as blue's own corpus walk
does.

    data?("bidamas/mokuroku/graph/core.b") #=> true
    data?("spec/rows/testing.b") #=> true
    data?("bidamas/mokuroku/mokuroku.b") #=> false
"""
def data?(f)
  any?(
    (d) -> starts_with?(f, "#{d}/"),
    %w[spec/rows spec/gaps bidamas/mokuroku/graph]
  )
end

@doc """
checked: what `blue check --format json` says of the file at `path`, tracked
as `f`; nothing for a data file, which no check reads.

    checked("/nonexistent/blue", "spec/gaps/gaps.b", "/nonexistent/gaps.b") #=> ""
"""
def checked(blue, f, path)
  if data?(f)
    ""
  else
    stdout_of(exec_capture(blue, "check", "--format", "json", path))
  end
end

@doc """
extract: The files of a consumer, put where they can be checked.
"""
def extract(root, name)
  dir = path_join(root, name)
  ref = ref_of(dir)
  all = tracked(dir, ref)
  wanted = filter(carried?, all)
  out = scratch(name)
  rm_rf(out)
  mkdir_p(out)
  tar = "#{out}.tar"
  archived = exec_capture(
    "git",
    "-C",
    dir,
    "archive",
    "-o",
    tar,
    ref,
    "--",
    *wanted
  )
  if status_of(archived) == 0 and exec_ok?("tar", "-xf", tar, "-C", out)
    rm(tar)
    {dir: out, files: filter((f) -> ends_with?(f, ".b"), wanted)}
  end
end

@doc """
measure_one: What is wrong with one consumer.
"""
def measure_one(blue, root, name, level, clone)
  if level == :off
    {name:, reached: true, measurements: []}
  elsif not reach(root, name, clone)
    {name:, reached: false, measurements: []}
  else
    got = extract(root, name)
    if got.nil?
      {name:, reached: false, measurements: []}
    else
      ms = flat_map(
        got[:files],
        fn(f)
          path = path_join(got[:dir], f)
          tree = exec_capture(blue, "ast", "--tree-json", path)
          measure(
            name,
            f,
            status_of(exec_capture(blue, "fmt", "--check", path)),
            checked(blue, f, path),
            reads_alike?(status_of(tree), stdout_of(tree), read_file(path))
          )
        end
      )
      rm_rf(got[:dir])
      {name:, reached: true, measurements: ms}
    end
  end
end

@doc """
sweep: Checks every consumer, and exits by what it found.
"""
def sweep(blue, root, clone, record)
  reg = read_registry(read_file(registry_path))
  priv = read_private(private_path)
  pub = settle_consumers(reg[:consumers], public_refusal)
  hid = if priv.nil?
    {consumers: [], refused: []}
  else
    settle_consumers(priv[:consumers], consumer_refusal)
  end
  cs = concat_lists(pub[:consumers], hid[:consumers])
  rows = concat_lists(
    lines_of(recorded),
    if priv.nil?
      []
    else
      priv[:recorded]
    end
  )
  pol = settle(concat_lists(entries, private_levels(priv)), nil)
  measured = map(
    (c) -> measure_one(blue, root, c[:name], level_of(pol, c[:name]), clone),
    cs
  )
  judged = judge_all(pol, parse(unlines(rows)), measured)
  unseen = if priv.nil? and reg[:held] > 0
    [
      {
        name: "#{to_s(reg[:held])} private consumers",
        state: :blind,
        failures: []
      }
    ]
  else
    []
  end
  verdicts = concat_lists(judged[:verdicts], unseen)
  drift = if clone
    []
  else
    registry_drift(cs, derive(root), priv != nil or reg[:held] == 0)
  end
  leaked = leaked_rows(lines_of(recorded), pub[:consumers])
  write_stderr(
    unlines(
      append(
        report_lines(
          {**judged, verdicts:},
          cs,
          append(pub[:refused], hid[:refused], pol[:refused])
        ),
        map((d) -> "❌ #{d}", drift),
        map(
          fn(l)
            "❌ #{l} names no public consumer: move it to the private registry"
          end,
          leaked
        )
      )
    )
  )
  told = conclude(
    verdicts,
    size(judged[:red]) + size(drift) + size(leaked),
    pol[:refused] != [],
    record
  )
  if record and not priv.nil?
    kept = unorphaned(priv[:recorded], judged[:orphans])
    if kept != priv[:recorded]
      write_file(
        private_path,
        render_private(priv[:consumers], kept, priv[:holds])
      )
      write_stderr(
        unlines(
          map(
            (l) -> "➖ dropped #{l}: nothing measures it",
            reject((l) -> member?(l, kept), priv[:recorded])
          )
        )
      )
    end
  end
  if told[:record]
    codes = known_codes(blue)
    write_file(
      registry_path,
      render_registry(
        pub[:consumers],
        reg[:held],
        {"blue" => blue_rev, "codes" => sort_keyed((c) -> c, codes)}
      )
    )
  end
  write_stderr(unlines([told[:line]]))
  if told[:exit] != 0
    exit_with(told[:exit])
  end
end

@doc """
tally: How many consumers came out in each state.

    tally([{state: :green}, {state: :blind}, {state: :green}]) #=> {green: 2, red: 0, blind: 1}
"""
def tally(verdicts)
  count_of = (state) -> size(filter((v) -> v[:state] == state, verdicts))
  {green: count_of(:green), red: count_of(:red), blind: count_of(:blind)}
end

@doc """
conclude: What a sweep says and does. Green is a measurement: a sweep where no
consumer measured green is blind, says so, and fails, and `--record` writes only
when every consumer it could measure was measured.

    conclude([], 0, false, true)[:record] #=> false
    conclude([{state: :green}], 0, false, true)[:record] #=> true
"""
def conclude(verdicts, reds, refused, record)
  n = tally(verdicts)
  counts = "#{to_s(n[:green])} green, #{to_s(n[:red])} red, #{to_s(n[:blind])} blind"
  if reds > 0 or refused
    {
      record: false,
      exit: 1,
      line: "🔴 consumers: #{to_s(reds)} red at this blue (#{counts}). Write them with blue gen/consumers.b fix REPO, or hold one with level(REPO, :audit, why) in entries"
    }
  elsif n[:green] == 0
    {
      record: false,
      exit: 1,
      line: "➖ consumers: blind (#{counts}): nothing was measured, so this says nothing about this blue; check the root each repository is read from"
    }
  elsif n[:blind] > 0 and record
    {
      record: false,
      exit: 1,
      line: "➖ consumers: not recorded (#{counts}): a blind consumer was not swept"
    }
  elsif n[:blind] > 0
    {
      record: false,
      exit: 0,
      line: "🟡 consumers: #{counts}: a blind consumer says nothing"
    }
  elsif record
    {
      record: true,
      exit: 0,
      line: "🟢 consumers: #{counts}; swept codes recorded"
    }
  else
    {record: false, exit: 0, line: "🟢 consumers: #{counts} at this blue"}
  end
end

@doc """
blue_rev: The revision of this blue.
"""
def blue_rev()
  trim(stdout_of(exec_capture("git", "rev-parse", "HEAD")))
end

@doc """
registry_drift: The consumers that are missing from the registry, or wrong in it.
"""
def registry_drift(registered, derived, whole)
  have = map((c) -> c[:name], registered)
  live = map((c) -> c[:name], derived)
  unlisted = if whole
    reject((n) -> member?(n, have), live)
  else
    []
  end
  concat_lists(
    map(
      fn(n)
        "#{n} has .b files and is in no registry: run blue gen/consumers.b derive"
      end,
      unlisted
    ),
    map(
      fn(n)
        "#{n} is in gen/consumers.json and has no .b file: run blue gen/consumers.b derive"
      end,
      reject((n) -> member?(n, live), have)
    )
  )
end

@doc """
write_registry: Writes the registry from the workspace.
"""
def write_registry(root)
  old = if is_file?(registry_path)
    read_registry(read_file(registry_path))[:swept]
  else
    {}
  end
  cs = map(with_visibility, derive(root))
  store(cs, old)
  write_stderr(
    unlines(
      map(
        fn(c)
          "#{c[:name]} (#{to_s(c[:visibility])}): #{to_s(size(c[:files]))} .b, #{pins_text(c, cs)}"
        end,
        cs
      )
    )
  )
end

@doc """
store: Writes both registries: private names go only into the private one.
"""
def store(cs, swept)
  hidden = reject(public?, cs)
  priv = read_private(private_path)
  write_file(registry_path, render_registry(cs, 0, swept))
  if private_path == ""
    write_stderr(
      unlines(
        [
          "➖ consumers: the private registry is off; #{to_s(size(hidden))} private rows are counted and written nowhere"
        ]
      )
    )
  else
    kept = if priv.nil?
      []
    else
      priv[:recorded]
    end
    holds = if priv.nil?
      []
    else
      priv[:holds]
    end
    mkdir_p(path_dirname(private_path))
    write_file(private_path, render_private(hidden, kept, holds))
  end
end

@doc """
partition: Moves each consumer into the registry it belongs in.
"""
def partition()
  reg = read_registry(read_file(registry_path))
  priv = read_private(private_path)
  others = if priv.nil?
    []
  else
    priv[:consumers]
  end
  store(
    map(with_visibility, concat_lists(reg[:consumers], others)),
    reg[:swept]
  )
end

@doc """
erased: A program without its types, to compare two versions.
"""
def erased(blue, path)
  stdout_of(exec_capture(blue, "erase", path))
end

@doc """
rewrite: Lays a file out anew, and says whether it still means the same.
"""
def rewrite(blue, path)
  before = erased(blue, path)
  written = exec_capture(blue, "fmt", "--write", path)
  after = erased(blue, path)
  {
    path:,
    written: status_of(written) == 0,
    same: before == after and before != ""
  }
end

@doc """
fix: Lays a consumer's files out anew.
"""
def fix(blue, root, name)
  pol = settle(
    concat_lists(entries, private_levels(read_private(private_path))),
    nil
  )
  lv = level_of(pol, name)
  if lv != :enforce
    write_stderr(
      unlines(["fix: #{name} is held at #{to_s(lv)}; its entry says why"])
    )
    exit_with(2)
  end
  dir = path_join(root, name)
  git_in(dir, %w[fetch -q origin])
  ref = ref_of(dir)
  wt = scratch("fix-#{name}")
  rm_rf(wt)
  git_in(dir, %w[worktree prune])
  added = git_in(dir, ["worktree", "add", "-q", "--detach", wt, ref])
  if status_of(added) != 0
    write_stderr(stderr_of(added))
    exit_with(1)
  end
  red = filter(
    fn(f)
      status_of(exec_capture(blue, "fmt", "--check", path_join(wt, f))) != 0
    end,
    filter((f) -> ends_with?(f, ".b"), tracked(wt, "HEAD"))
  )
  done = map((f) -> rewrite(blue, path_join(wt, f)), red)
  bad = filter((r) -> not (r[:written] and r[:same]), done)
  if bad != []
    write_stderr(
      unlines(
        concat_lists(
          [
            "❌ fix: blue erase differs or fmt refused; nothing committed in #{wt}:"
          ],
          map((r) -> "    #{r[:path]}", bad)
        )
      )
    )
    exit_with(1)
  elsif done == []
    write_stderr(unlines(["✅ fix: #{name} is already written at this blue"]))
  else
    git_in(wt, %w[add -A])
    msg = "blue fmt --write at blue #{take_text(blue_rev, 7)}: #{to_s(size(done))} files rewritten; blue erase byte-identical before and after each"
    committed = git_in(wt, ["commit", "-q", "-m", msg])
    if status_of(committed) != 0
      write_stderr(stderr_of(committed))
      exit_with(1)
    end
    write_stderr(
      unlines(
        [
          "✅ fix: #{to_s(size(done))} files in #{wt}, erase byte-identical; move the pin to this blue, run the repository's tests, then push HEAD:main as a fast-forward"
        ]
      )
    )
  end
end

@doc """
usage: Prints how the program is called, and exits.
"""
def usage()
  write_stderr(
    unlines(
      [
        "blue gen/consumers.b derive | partition | sweep [--clone DIR] [--record] | swept | fix REPO",
        "  derive     rewrite both registries from the workspace (BLUE_CONSUMERS_ROOT); each repository's visibility is read from GitHub",
        "  partition  read every row's visibility again and move each row to its registry; private rows go to BLUE_CONSUMERS_PRIVATE",
        "  sweep   every consumer's .b files through this blue's fmt --check and check",
        "  swept   every rule code this blue knows is in the recorded swept set; offline, no clone, no fetch",
        "  fix     blue fmt --write one consumer in a worktree, proved by blue erase"
      ]
    )
  )
  exit_with(64)
end

@doc """
clone_root: The directory `--clone` names, or nil when there is none: a missing
word, or the next flag, is never a directory.

    clone_root(["--clone", "/d", "--record"]) #=> "/d"
    clone_root(["--clone", "--record"]) #=> nil
    clone_root(["--clone"]) #=> nil
    clone_root(["--record"]) #=> nil
"""
def clone_root(args)
  at = position("--clone", args)
  word = if at < 0
    nil
  else
    args[at + 1] rescue nil
  end
  if word.nil? or word == "" or starts_with?(word, "--")
    nil
  else
    word
  end
end

@doc """
main: Runs the command the caller names.
"""
def main()
  verb = argv_get(0, "")
  args = drop(1, argv)
  blue = self_exe
  if verb == "derive"
    write_registry(argv_get(1, workspace))
  elsif verb == "partition"
    partition
  elsif verb == "sweep"
    clone = member?("--clone", args)
    root = clone_root(args)
    if clone and root.nil?
      usage
    end
    sweep(blue, root or workspace, clone, member?("--record", args))
  elsif verb == "swept"
    swept(blue)
  elsif verb == "fix" and size(args) == 1
    fix(blue, workspace, args[0])
  else
    usage
  end
end

@doc """
lock_fixture: A flake lock for the tests.
"""
def lock_fixture()
  json_stringify(
    {
      "root" => "root",
      "nodes" => {
        "root" => {"inputs" => {"blue" => "blue", "substrate" => "substrate"}},
        "blue" => {
          "locked" => {
            "type" => "github",
            "owner" => "pleme-io",
            "repo" => "blue",
            "rev" => "ea7b0251"
          }
        },
        "blue_2" => {
          "locked" => {
            "type" => "github",
            "owner" => "pleme-io",
            "repo" => "blue",
            "rev" => "60e090b1"
          }
        },
        "substrate" => {
          "locked" => {
            "type" => "github",
            "owner" => "pleme-io",
            "repo" => "substrate",
            "rev" => "038b0e5"
          }
        },
        "bluez" => {
          "locked" => {
            "type" => "github",
            "owner" => "pleme-io",
            "repo" => "blue-lsp",
            "rev" => "x"
          }
        }
      }
    }
  )
end

test "a flake.lock's blue nodes are its pins, and the root's own input is the direct one"
  pins = flake_pins(lock_fixture)
  assert map((p) -> p[:node], pins) == %w[blue blue_2]
  assert map((p) -> p[:direct], pins) == [true, false]
  assert flake_pins(nil) == []
  assert flake_inputs(lock_fixture) == %w[blue substrate blue-lsp] or
    sort_keyed((x) -> x, flake_inputs(lock_fixture)) ==
      %w[blue blue-lsp substrate]
end

test "a Cargo.lock pins blue by its git source, and a sibling repository named blue-something is not blue"
  text = unlines(
    [
      "[[package]]",
      "name = \"blue-lang-runtime\"",
      "source = \"git+https://github.com/pleme-io/blue?rev=04c7012#04c70120\"",
      "[[package]]",
      "name = \"blue-lang-pkg\"",
      "source = \"git+https://github.com/pleme-io/blue?rev=04c7012#04c70120\"",
      "[[package]]",
      "name = \"other\"",
      "source = \"git+https://github.com/pleme-io/blue-lsp#ffff\"",
      "[[package]]",
      "name = \"blue-lang-host\"",
      "version = \"0.0.120\"",
      "source = \"registry+https://github.com/rust-lang/crates.io-index\"",
      "[[package]]",
      "name = \"serde\"",
      "version = \"1.0.0\"",
      "source = \"registry+https://github.com/rust-lang/crates.io-index\""
    ]
  )
  assert cargo_pins(text) ==
    [{kind: :cargo, rev: "04c70120"}, {kind: :crate, rev: "0.0.120"}]
  assert cargo_pins(nil) == []
end

test "a workflow that installs blue with blue-setup tracks blue main"
  assert setup_pins(["uses: pleme-io/actions/blue-setup@main"]) ==
    [{kind: :setup, rev: "main"}]
  assert setup_pins(["uses: actions/checkout@v4"]) == []
end

test "each registry entry is judged alone: a bad one is refused and named, its siblings stand"
  good = consumer(
    "arnes",
    ["gen/a.b"],
    [{kind: :flake, node: "blue", rev: "626946a"}],
    []
  )
  s = settle_consumers(
    [
      good,
      consumer("flows", [], [], []),
      consumer("tend", ["x.b"], [{kind: :nix, rev: "a"}], []),
      consumer("blue", ["x.b"], [], []),
      consumer("zukai", ["x.b"], [], []),
      consumer("zukai", ["y.b"], [], [])
    ],
    consumer_refusal
  )
  assert map((c) -> c[:name], s[:consumers]) == ["arnes"]
  assert map((r) -> r[:why], s[:refused]) ==
    [
      "lists no .b file",
      "has a pin of kind nix, not flake, cargo, crate or setup",
      "is blue itself, which its own gates hold",
      "is listed twice"
    ]
end

test "a repository with no pin of its own is carried by the consumer whose flake locks it"
  nix = consumer(
    "nix",
    ["a.b"],
    [{kind: :flake, node: "blue", rev: "ea7b025", direct: true}],
    ["blackmatter-kubernetes"]
  )
  bk = consumer("blackmatter-kubernetes", ["nerai.b"], [], [])
  assert pins_text(bk, [nix, bk]) == "carried by nix"
  assert pins_text(consumer("flows", ["c.b"], [], []), [nix]) ==
    "no pin: whatever blue is on PATH"
end

test "the registry round-trips through its JSON rendering"
  cs = [
    {
      **consumer("tend", ["blue/align.b"], [{kind: :cargo, rev: "abc"}], []),
      visibility: "public"
    },
    {
      **consumer("actions", ["run.b"], [{kind: :setup, rev: "main"}], []),
      visibility: "public"
    }
  ]
  back = read_registry(render_registry(cs, 0, {"codes" => ["B0001"]}))
  assert map((c) -> c[:name], back[:consumers]) == %w[actions tend]
  assert back[:consumers][1][:pins][0][:kind] == :cargo
  assert back[:swept]["codes"] == ["B0001"]
end

test "a file's measurement is its fmt drift and each error code by count; warnings and waived errors do not count"
  out = unlines(
    [
      "{\"code\":\"B0066\",\"severity\":\"error\"}",
      "{\"code\":\"B0066\",\"severity\":\"error\"}",
      "{\"code\":\"B0002\",\"severity\":\"warning\"}",
      "{\"code\":\"B0013\",\"severity\":\"error\",\"waiver\":{\"reason\":\"kept\"}}",
      "typed declarations: 0"
    ]
  )
  assert measure("actions", "run.b", 1, out, true) ==
    [{key: "actions:run.b:fmt", size: 1}, {key: "actions:run.b:B0066", size: 2}]
  assert measure("actions", "run.b", 0, "", true) == []
  assert measure("actions", "run.b", 0, "", false) ==
    [{key: "actions:run.b:reader", size: 1}]
end

test "a new refusal in an enforced consumer is red, recorded debt holds, audit lists it without red, off measures nothing"
  rows = parse(unlines(["refused: hanshi:h.b:B0001 3"]))
  pol = settle(
    [
      level("*", :enforce, "all"),
      level("nupastel", :audit, "migrate first"),
      level("gone", :off, "archived")
    ],
    nil
  )
  r = judge_all(
    pol,
    rows,
    [
      {
        name: "actions",
        reached: true,
        measurements: [{key: "actions:run.b:B0066", size: 6}]
      },
      {
        name: "hanshi",
        reached: true,
        measurements: [{key: "hanshi:h.b:B0001", size: 3}]
      },
      {
        name: "nupastel",
        reached: true,
        measurements: [{key: "nupastel:a.b:B0012", size: 1}]
      },
      {name: "gone", reached: true, measurements: []},
      {name: "kensa", reached: false, measurements: []}
    ]
  )
  assert map((v) -> v[:state], r[:verdicts]) == %i[red green audit off blind]
  assert map((v) -> v[:name], r[:red]) == ["actions"]
  assert r[:orphans] == []
end

test "the report gives each consumer one symbol line and each failure its reason beneath"
  cs = [consumer("actions", ["run.b"], [{kind: :setup, rev: "main"}], [])]
  r = judge_all(
    settle([level("*", :enforce, "all")], nil),
    [],
    [
      {
        name: "actions",
        reached: true,
        measurements: [{key: "actions:run.b:B0066", size: 6}]
      }
    ]
  )
  lines = split(join(report_lines(r, cs, []), line_break), line_break)
  assert lines[0] == "❌ actions (blue-setup @main): red"
  assert lines[1] ==
    "    refused: actions:run.b:B0066 measures 6 and the baseline has no row for it"
end

test "debt that shrank is named for tightening, and a recorded row nothing measures is an orphan"
  rows = parse(
    unlines(["refused: hanshi:h.b:B0001 3", "refused: tend:t.b:fmt 1"])
  )
  r = judge_all(
    settle([level("*", :enforce, "all")], nil),
    rows,
    [
      {
        name: "hanshi",
        reached: true,
        measurements: [{key: "hanshi:h.b:B0001", size: 1}]
      }
    ]
  )
  assert r[:red] == []
  assert map((m) -> m[:key], r[:shrunk]) == ["hanshi:h.b:B0001"]
  assert r[:orphans] == ["tend:t.b:fmt"]
end

@doc """
old_spelling: Writes a file with an old spelling.
"""
def old_spelling(path)
  write_file(path, unlines(["m = {k: 1}", "get(m, :k)"]))
end

test "a consumer whose files are written at this blue and one that is not differ only by a fmt write"
  dir = scratch("probe-#{to_s(now_ns)}")
  mkdir_p(dir)
  path = path_join(dir, "old.b")
  old_spelling(path)
  assert status_of(exec_capture(self_exe, "fmt", "--check", path)) != 0
  r = rewrite(self_exe, path)
  assert r[:written] and r[:same]
  assert status_of(exec_capture(self_exe, "fmt", "--check", path)) == 0
  rm_rf(dir)
end

test "every check code this blue knows was swept clean across the registry"
  reg = read_registry(read_file(registry_path))
  codes = known_codes(self_exe)
  assert size(codes) > 60
  missing = unswept(codes, reg[:swept])
  if missing != []
    write_stderr(unlines([unswept_line(missing)]))
  end
  assert missing == []
end

test "a code this blue knows and the swept record lacks is named with the command that records it"
  missing = unswept(%w[B0001 B0099], {"codes" => ["B0001"]})
  assert missing == ["B0099"]
  assert unswept_line(missing) ==
    "unswept: B0099. Run blue gen/consumers.b sweep --record once every consumer is green at this blue"
  assert unswept(["B0001"], {"codes" => ["B0001"]}) == []
  assert unswept(["B0001"], {}) == ["B0001"]
end

test "--clone with no directory, or with a flag where the directory goes, names no root"
  assert clone_root(%w[--clone --record]).nil?
  assert clone_root(["--clone"]).nil?
  assert clone_root(%w[--record --clone]).nil?
  assert clone_root(["--clone", ""]).nil?
  assert clone_root(["--record"]).nil?
  assert clone_root(%w[--clone /d]) == "/d"
  assert clone_root(%w[--record --clone /d]) == "/d"
end

test "a sweep that measured nothing is blind, never green, and records nothing"
  for_all = [{state: :blind}, {state: :blind}]
  blind = conclude(for_all, 0, false, true)
  assert not blind[:record]
  assert blind[:exit] == 1
  assert contains?(blind[:line], "blind")
  assert not contains?(blind[:line], "green;")
  assert not conclude([], 0, false, true)[:record]
  assert conclude([], 0, false, false)[:exit] == 1
  assert not conclude([{state: :off}], 0, false, true)[:record]
end

test "one blind consumer holds the record back, and a whole measurement writes it"
  some = [{state: :green}, {state: :blind}]
  assert not conclude(some, 0, false, true)[:record]
  assert conclude(some, 0, false, true)[:exit] == 1
  assert conclude(some, 0, false, false)[:exit] == 0
  whole = [{state: :green}, {state: :off}]
  assert conclude(whole, 0, false, true)[:record]
  assert contains?(
    conclude(whole, 0, false, true)[:line],
    "1 green, 0 red, 0 blind"
  )
end

test "a red consumer or a refused entry fails the sweep and writes nothing"
  green = [{state: :green}]
  assert not conclude(green, 1, false, true)[:record]
  assert conclude(green, 1, false, true)[:exit] == 1
  assert not conclude(green, 0, true, true)[:record]
end

test "the committed registry settles with no refused entry"
  reg = read_registry(read_file(registry_path))
  s = settle_consumers(reg[:consumers], public_refusal)
  assert s[:refused] == []
  assert size(s[:consumers]) >= 10
end

test "the committed public registry names only repositories recorded public, and every recorded row names one of them"
  reg = read_registry(read_file(registry_path))
  assert reject(public?, reg[:consumers]) == []
  assert leaked_rows(lines_of(recorded), reg[:consumers]) == []
end

test "a private row is counted in the public registry and named only in the private one"
  cs = [
    {**consumer("tend", ["t.b"], [], []), visibility: "public"},
    {**consumer("hidden", ["h.b"], [], []), visibility: "private"},
    {**consumer("unread", ["u.b"], [], []), visibility: "unknown"}
  ]
  pub = render_registry(cs, 0, {})
  assert not contains?(pub, "hidden")
  assert not contains?(pub, "unread")
  assert json_read(pub)["private"] == {"count" => 2}
  assert map((c) -> c[:name], read_registry(pub)[:consumers]) == ["tend"]
  priv = render_private(
    reject(public?, cs),
    ["refused: hidden:h.b:B0001 1"],
    []
  )
  assert map((c) -> c[:name], read_private_text(priv)[:consumers]) ==
    %w[hidden unread]
end

test "a public registry row not recorded public is refused alone, and its siblings stand"
  s = settle_consumers(
    [
      {**consumer("tend", ["t.b"], [], []), visibility: "public"},
      {**consumer("hidden", ["h.b"], [], []), visibility: "private"},
      consumer("old", ["o.b"], [], [])
    ],
    public_refusal
  )
  assert map((c) -> c[:name], s[:consumers]) == ["tend"]
  assert map((r) -> r[:entry][:name], s[:refused]) == %w[hidden old]
end

@doc """
every?: Whether something holds for every item.
"""
def every?(f, xs)
  not any?((x) -> not f(x), xs)
end

test "yomi reads a consumer file as blue's parser does, and a refusal on both sides agrees"
  src = unlines(["x = f(1, nil)"])
  tree = json_stringify(map(node_tree, yomi::parse(src)))
  assert reads_alike?(0, tree, src)
  assert not reads_alike?(0, "[]", src)
  assert reads_alike?(1, "", "x = (")
  assert not reads_alike?(1, "", src)
  assert node_tree([0, 3, :nil, nil]) == [0, 3, :nil]
  assert node_tree([0, 3, :quote, [1, 2, :nil, nil]]) ==
    [0, 3, :quote, [1, 2, :nil]]
end

test "a verb-graph row file is read, never checked; a program still is", {
  kind: :integration
}
  tesuto::needs_blue(self_exe)
  dir = temp_dir("consumers-data")
  file = path_join(dir, "core.b")
  write_program(file, unlines(["verb(\"core\", \"first\", {kind: :pure})"]))
  graph = measure(
    "m",
    "bidamas/mokuroku/graph/core.b",
    0,
    checked(self_exe, "bidamas/mokuroku/graph/core.b", file),
    true
  )
  assert graph == []
  program = measure(
    "m",
    "gen/core.b",
    0,
    checked(self_exe, "gen/core.b", file),
    true
  )
  assert map((m) -> m[:key], program) == ["m:gen/core.b:B0001"]
end
