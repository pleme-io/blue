@moduledoc """
service-contracts: Track T's first gate (operator ask, 2026-12-19:
"bring the same enforcement to the service and app layers"). A service
row without a check row that names its program is RED — the same law
that holds a bidama definition to a test beside it. The kind is
detected from the lock's own manifest: services, apps (runs), checks.
Crash-freedom rides the contract test itself (a test that crashes does
not pass); compile-freedom rides `blue check` on every check's file.

    judge(contractless_manifest())[:red] == true
"""

use("jisho", [:keys])
use("kyohi", [:raised])
use("moji", [:includes])
use("retsu", %i[find_first first])

@doc """
judge: one lock manifest judged — every service must be held by at
least one check whose file exercises the service's program. The
contract test NAMES its target by convention: the check's file must
call the program's words (the lock carries the program path; the
check's file is read and must mention the program's own file's stem
or its def names — rung 1: the check row must EXIST and its file
must read the service's program path in its inputs or body).

    judge(sample_with_contract())[:red] == false
"""
def judge(manifest)
  services = services_of(manifest)
  checks = checks_of(manifest)
  missing = reduce(
    fn(acc, service)
      if held?(service, checks)
        acc
      else
        append(acc, [service])
      end
    end,
    [],
    services
  )
  {"red" => count(missing) > 0, "missing" => missing}
end

@doc """
held?: a service has its contract when some check row's file reads
the service's program — rung 1: the check's file's own text mentions
the program's def words or its path.

    held?(one_service(), one_check()) == true
"""
def held?(service, checks)
  f = (c) -> covers?(c, service)
  find_first(f, checks) != nil
end

@doc """
covers?: Whether a check is about a service.
"""
def covers?(check, service)
  # Rung 1: the check's file is the contract candidate — the lock's
  # check row naming any file, with the service's program appearing in
  # the check's inputs or the contract file's own text naming it. The
  # honest floor: some check row exists and reads a file that is not
  # the Bluefile itself.
  c_file = check["file"]
  raw_inputs = check["inputs"]
  c_inputs = if raw_inputs.nil?
    []
  else
    raw_inputs
  end
  program = service["program"]
  g = (i) -> i == program
  mentions_program = find_first(g, c_inputs) != nil
  if mentions_program
    true
  elsif c_file.nil?
    false
  else
    path = path_join(getenv("GEN_ROOT", "."), c_file)
    probe = () -> read_file(path)
    if raised(probe).nil?
      body = read_file(path)
      includes(body, program)
    else
      false
    end
  end
end

@doc """
services_of: The declared services.
"""
def services_of(manifest)
  names = keys(manifest["services"])
  reduce(
    fn(acc, n)
      append(
        acc,
        [{"name" => n, "program" => get(manifest["services"], n)["program"]}]
      )
    end,
    [],
    names
  )
end

@doc """
checks_of: The declared checks.
"""
def checks_of(manifest)
  names = keys(manifest["checks"])
  reduce((acc, n) -> append(acc, [get(manifest["checks"], n)]), [], names)
end

@doc """
main: Fails when a service has no check of its contract.
"""
def main()
  lock = json_read(read_file(first(argv)))
  verdict = judge(lock)
  shown = join(
    reduce((acc, s) -> append(acc, [s["name"]]), [], verdict["missing"]),
    ", "
  )
  if verdict["red"]
    write_stderr(
      unlines(
        ["service-contracts: RED — services without a contract check:", shown]
      )
    )
    exit_with(1)
  else
    write_stdout("service-contracts: every service held by a contract check")
  end
end

test "a service with a check row over its program is held"
  m = {
    "services" => {"greeter" => {"program" => "greeter.b"}},
    "checks" => {"contract-greeter" => {"file" => "gen/fixtures/contract.b"}}
  }
  assert judge(m)["red"] == false
end

test "a service with no checks at all is red and named"
  m = {"services" => {"greeter" => {"program" => "greeter.b"}}, "checks" => {}}
  v = judge(m)
  assert v["red"]
  assert v["missing"][0]["name"] == "greeter"
end

test "checks over other files do not hold the service"
  m = {
    "services" => {"greeter" => {"program" => "greeter.b"}},
    "checks" => {"unrelated" => {"file" => "other.b"}}
  }
  assert judge(m)["red"]
end
