@moduledoc """
shipped-hosts: the ABI matrix tests exactly what ships. `flake.nix` builds
each non-core host (threshold, heapless, native) through one function,
`shippedHostFor`, and both the shipped package and every test environment
call it, so the two store paths are one. A host built inline beside it
would let a test pass on a binary nobody ships; this check refuses that.

    blue test gen/shipped-hosts.b
"""

use("moji", %i[includes trim])

@doc """
DEFINITION: The line that says how a shipped blue is made.
"""
DEFINITION = "shippedHostFor = host: system: standardWith (hostCoreFor host system) system;"

@doc """
inline_hosts: every line of a flake that builds a host core with the
standard library outside `shippedHostFor`'s own definition.

    inline_hosts(["  shippedHostFor = host: system: standardWith (hostCoreFor host system) system;"]) #=> []
    inline_hosts(["  BLUE_BIN_X = \"${standardWith (hostCoreFor \"heapless\" system) system}/bin/blue\";"]) #=> ["BLUE_BIN_X = \"${standardWith (hostCoreFor \"heapless\" system) system}/bin/blue\";"]
    inline_hosts(["  blue = shippedHostFor \"native\" system;"]) #=> []
"""
def inline_hosts(lines)
  map(
    trim,
    filter(
      (l) -> includes(l, "standardWith (hostCoreFor") and trim(l) != DEFINITION,
      lines
    )
  )
end

@doc """
unshipped: the hosts the flake's package set does not take from
`shippedHostFor`.

    unshipped(["blue-heapless = shippedHostFor \"heapless\" system;"], %w[heapless]) #=> []
    unshipped([], %w[native]) #=> ["native"]
"""
def unshipped(lines, hosts)
  filter(
    fn(h)
      not any?(
        (l) -> includes(l, "blue-#{h} = shippedHostFor \"#{h}\" system;"),
        lines
      )
    end,
    hosts
  )
end

@doc """
flake_lines: The lines of the flake.
"""
def flake_lines()
  split(read_file(path_join(getenv("GEN_ROOT", "."), "flake.nix")), line_break)
end

test "no host is built beside shippedHostFor"
  assert inline_hosts(flake_lines) == []
  assert any?((l) -> trim(l) == DEFINITION, flake_lines)
end

test "every non-core host ships from shippedHostFor"
  assert unshipped(flake_lines, %w[threshold heapless native]) == []
end
