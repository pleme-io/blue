use(
  "mokuroku",
  %i[
    blue_path_roots
    graph_baseline
    graph_findings
    graph_findings_live
    graph_from_tsv
    graph_load
    graph_shrunk
    graph_tables
    graph_verdict
    graph_writes
    import_refusals
    untested_probe
    vocab_tsv
  ]
)

use("retsu", %i[concat_lists first is_empty last size])
use("shisutemu", %i[status_of stderr_of stdout_of])

@doc """
graph_dir_default: The directory that holds the graph of verbs when none is given.
"""
def graph_dir_default()
  mokuroku::graph_home(getenv("BLUE_PATH", ""))
end

@doc """
baseline_name: The file that holds the findings already known.
"""
def baseline_name()
  "graph.baseline"
end

@doc """
flag_value: The word after a flag, or nil.
"""
def flag_value(args, flag)
  at = filter((i) -> args[i] == flag, range(length(args)))
  if is_empty(at) or first(at) + 1 >= length(args)
    nil
  else
    args[first(at) + 1]
  end
end

@doc """
or_else: The value, or another when there is none.
"""
def or_else(v, d)
  if v.nil?
    d
  else
    v
  end
end

@doc """
has_flag: Whether a flag was given.
"""
def has_flag(args, flag)
  member?(flag, args)
end

@doc """
positional: The arguments that are neither flags nor their values.
"""
def positional(args)
  value_flags = %w[--dir --out --tsv --baseline]
  keep = filter(
    fn(i)
      a = args[i]
      not starts_with?(a, "--") and
        (i == 0 or not member?(args[i - 1], value_flags))
    end,
    range(length(args))
  )
  map((i) -> args[i], keep)
end

@doc """
show_refusals: Says each refusal on the error stream.
"""
def show_refusals(refusals)
  map(
    (r) -> write_stderr(unlines(["blue verbs: #{to_s(first(r))}: #{r[1]}"])),
    refusals
  )
  nil
end

@doc """
table_kind: What a table holds, judged by its first line.
"""
def table_kind(text)
  head = first(split(text, line_break))
  cols = split(head, "\t")
  if first(cols) == "region"
    :verbs
  elsif first(cols) == "from"
    :edges
  elsif first(cols) == "verb" and cols[1] == "subject"
    :vocab
  end
end

@doc """
merged_tables: Several tables with the same columns as one.
"""
def merged_tables(texts)
  head = first(split(first(texts), line_break))
  if every?((t) -> first(split(t, line_break)) == head, texts)
    join(
      concat_lists(
        [first(texts)],
        map(
          (t) -> join(drop(1, split(t, line_break)), line_break),
          drop(1, texts)
        )
      ),
      line_break
    )
  end
end

@doc """
of_kind: The texts of one kind of table.
"""
def of_kind(tables, kind)
  map((t) -> t[1], filter((t) -> first(t) == kind, tables))
end

@doc """
single: The tables of one kind as one, or an empty text.
"""
def single(texts)
  if is_empty(texts)
    ""
  else
    merged_tables(texts)
  end
end

@doc """
format_files: Formats some files where they stand.
"""
def format_files(paths)
  r = exec_capture(self_exe, "fmt", "--write", *paths)
  if status_of(r) != 0
    raise(:format, "blue fmt --write: #{stderr_of(r)}#{stdout_of(r)}")
  end
  nil
end

@doc """
carried_fields: What people add to the graph by hand, which an import must keep.
"""
def carried_fields()
  {"space" => [:gloss], "verb" => %i[enabled replaced_by]}
end

@doc """
row_key: The name by which a row is found again.
"""
def row_key(r)
  if r[:word] == "space"
    r[:name]
  else
    "#{r[:space]}::#{r[:verb]}"
  end
end

@doc """
keyed: The rows by their names.
"""
def keyed(rows)
  reduce((acc, r) -> assoc(acc, row_key(r), r), {}, rows)
end

@doc """
prior_rows: The graph as it stands in the directory.
"""
def prior_rows(dir)
  mokuroku::graph_assemble(
    map(
      (p) -> mokuroku::file_graph(path_basename(p), read_file(p)),
      mokuroku::graph_files(dir)
    )
  )
end

@doc """
carry_row: A new row with what people had added to the old one.
"""
def carry_row(r, prior)
  if prior.nil?
    r
  else
    reduce(
      (acc, f) -> assoc(acc, f, get(prior, f)),
      r,
      get(carried_fields, r[:word])
    )
  end
end

@doc """
carried: A new graph with what people had added to the old one.
"""
def carried(g, prior)
  spaces = keyed(prior[:spaces])
  verbs = keyed(prior[:verbs])
  assoc(
    assoc(
      g,
      :spaces,
      map((s) -> carry_row(s, get(spaces, row_key(s))), g[:spaces])
    ),
    :verbs,
    map((v) -> carry_row(v, get(verbs, row_key(v))), g[:verbs])
  )
end

@doc """
write_import: Writes a graph to its files.
"""
def write_import(dir, g)
  mkdir_p(dir)
  written = map(
    fn(w)
      path = path_join(dir, first(w))
      write_file(path, w[1])
      path
    end,
    graph_writes(g)
  )
  format_files(written)
  write_stdout(
    unlines(
      [
        "imported #{to_s(size(g[:verbs]))} verbs, #{to_s(size(g[:edges]))} edges and #{to_s(size(g[:vocab]))} vocab rows into #{to_s(size(written))} files in #{dir}"
      ]
    )
  )
  true
end

@doc """
refuse_import: Says what is wrong and that nothing was written.
"""
def refuse_import(refusals)
  show_refusals(refusals)
  write_stderr(
    unlines(["blue verbs: nothing written: #{to_s(size(refusals))} refusals"])
  )
  false
end

@doc """
do_import: Builds the graph from tables, and writes it when nothing is wrong.
"""
def do_import(args)
  dir = or_else(flag_value(args, "--dir"), graph_dir_default)
  reset = has_flag(args, "--reset")
  files = positional(args)
  if is_empty(files)
    raise(:usage, "usage: blue verbs import [--dir DIR] [--reset] TSV...")
  end
  tables = map((p) -> [table_kind(read_file(p)), read_file(p)], files)
  unknown = filter((i) -> first(tables[i]).nil?, range(length(tables)))
  if not is_empty(unknown)
    show_refusals(
      map(
        fn(i)
          [:tsv_header, "#{files[i]} is no verbs, edges or contracts table"]
        end,
        unknown
      )
    )
    false
  else
    verbs = of_kind(tables, :verbs)
    edges = of_kind(tables, :edges)
    vocab = of_kind(tables, :vocab)
    vocab_text = if is_empty(vocab)
      vocab_tsv(graph_load(dir))
    else
      merged_tables(vocab)
    end
    g = graph_from_tsv(single(verbs), single(edges), vocab_text)
    prior = if reset
      {spaces: [], verbs: [], refusals: []}
    else
      prior_rows(dir)
    end
    refusals = concat_lists(
      map(
        fn(r)
          [
            first(r),
            "#{r[1]}: the rows in #{dir} do not load, so what the tables do not carry cannot be kept; mend them, or pass --reset to drop it"
          ]
        end,
        prior[:refusals]
      ),
      import_refusals(g)
    )
    if not is_empty(refusals)
      refuse_import(refusals)
    elsif reset
      write_import(dir, g)
    else
      write_import(dir, carried(g, prior))
    end
  end
end

@doc """
do_export: Writes the graph out as tables.
"""
def do_export(args)
  dir = or_else(flag_value(args, "--dir"), graph_dir_default)
  out = flag_value(args, "--out")
  if out.nil?
    raise(:usage, "usage: blue verbs export [--dir DIR] --out DIR")
  end
  g = graph_load(dir)
  if not is_empty(g[:refusals])
    show_refusals(g[:refusals])
    false
  else
    mkdir_p(out)
    map(
      fn(t)
        render = last(t)
        write_file(path_join(out, first(t)), render(g))
      end,
      graph_tables
    )
    write_stdout(
      unlines(
        [
          "exported #{to_s(size(g[:verbs]))} verbs, #{to_s(size(g[:edges]))} edges and #{to_s(size(g[:vocab]))} vocab rows to #{out}"
        ]
      )
    )
    true
  end
end

@doc """
finding_line: One finding as a line.
"""
def finding_line(f)
  unlines(["#{f[:kind]}\t#{f[:subject]}"])
end

@doc """
do_findings: Prints what is wrong in some tables.
"""
def do_findings(args)
  tsv = flag_value(args, "--tsv")
  if tsv.nil?
    raise(:usage, "usage: blue verbs findings --tsv DIR")
  end
  g = graph_from_tsv(
    read_file(path_join(tsv, "verbs.tsv")),
    read_file(path_join(tsv, "edges.tsv")),
    read_file(path_join(tsv, "contracts.tsv"))
  )
  if not is_empty(g[:refusals])
    show_refusals(g[:refusals])
    false
  else
    write_stdout(join(map(finding_line, graph_findings(g)), ""))
    true
  end
end

@doc """
do_untested: Prints the verbs that no test uses.
"""
def do_untested(args)
  dir = or_else(flag_value(args, "--dir"), graph_dir_default)
  g = graph_load(dir)
  if not is_empty(g[:refusals])
    show_refusals(g[:refusals])
    false
  else
    write_stdout(
      join(
        map(
          finding_line,
          untested_probe(
            g,
            blue_path_roots(
              "#{getenv("BLUE_PATH", "")}:#{getenv("BLUE_DIST", "")}"
            )
          )
        ),
        ""
      )
    )
    true
  end
end

@doc """
do_check: Holds the graph to the findings already known.
"""
def do_check(args)
  dir = or_else(flag_value(args, "--dir"), graph_dir_default)
  baseline = or_else(
    flag_value(args, "--baseline"),
    path_join(dir, baseline_name)
  )
  g = graph_load(dir)
  if not is_empty(g[:refusals])
    show_refusals(g[:refusals])
    false
  else
    findings = graph_findings_live(g, self_exe)
    if has_flag(args, "--record")
      write_file(baseline, graph_baseline(findings))
      write_stdout(
        unlines(["recorded #{to_s(size(findings))} findings in #{baseline}"])
      )
      true
    else
      text = if path_exists(baseline)
        read_file(baseline)
      else
        ""
      end
      failures = graph_verdict(findings, text)
      shrunk = graph_shrunk(findings, text)
      write_stdout(
        unlines(
          [
            "#{to_s(size(g[:verbs]))} verbs, #{to_s(size(g[:edges]))} edges, #{to_s(size(g[:vocab]))} vocab rows; #{to_s(size(findings))} findings against the baseline"
          ]
        )
      )
      if not is_empty(shrunk)
        write_stdout(
          unlines(
            [
              "the baseline can shrink (blue verbs check --record): #{join(shrunk, ", ")}"
            ]
          )
        )
      end
      if is_empty(failures)
        true
      else
        show_refusals(failures)
        false
      end
    end
  end
end

@doc """
main: Runs one of the commands on the graph of verbs.
"""
def main(args)
  cmd = if is_empty(args)
    ""
  else
    first(args)
  end
  rest_args = drop(1, args)
  if cmd == "import"
    do_import(rest_args)
  elsif cmd == "export"
    do_export(rest_args)
  elsif cmd == "check"
    do_check(rest_args)
  elsif cmd == "findings"
    do_findings(rest_args)
  elsif cmd == "untested"
    do_untested(rest_args)
  else
    raise(:usage, "usage: blue verbs import|export|check|findings|untested ...")
  end
end

main(argv)
