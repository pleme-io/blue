use("kaaneru/bpf", %i[declare_map map_add packet_int packet_len])

@doc """
SEEN: How many packets of each protocol came.
"""
SEEN = declare_map(:l3_seen, :array, 4, 8, 256)

@doc """
DROP: The answer that stops a packet.
"""
DROP = 0

@doc """
ALLOW: The answer that lets a packet through.
"""
ALLOW = 1

@doc """
l3_filter: Counts packets, and stops pings.
"""
def l3_filter(ctx)
  if packet_len(ctx) < 20
    ALLOW
  else
    proto = packet_int(ctx, 9, 1)
    map_add(SEEN, proto, 1)
    if proto == 1
      DROP
    else
      ALLOW
    end
  end
end
