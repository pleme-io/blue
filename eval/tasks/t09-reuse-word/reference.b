use("kazu", [:sum])

@doc """
invoice_total: What an invoice comes to.
"""
def invoice_total(lines)
  sum(map((l) -> l[:price] * l[:qty], lines))
end
