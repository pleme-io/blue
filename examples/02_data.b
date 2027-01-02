# Parsing and transforming data
#
# Text becomes records, records become answers. A record is a map with label
# keys; to_int answers nil for a field that is not a number, so a bad row is
# found rather than read as zero. JSON objects parse into [key, value] pairs,
# not maps: read their fields with deeta.
use("deeta", %i[get_int get_str])
use("kazu", [:sum])
use("moji", %i[is_blank lines trim])
use("retsu", %i[first rest size])

@doc """
order_of: One order from a line of text.
"""
def order_of(line)
  fields = split(line, ",")
  {id: fields[0], item: trim(fields[1]), qty: to_int(trim(fields[2]))}
end

# Every order in a CSV text with a header line; blank lines are skipped.
@doc """
orders_of: Every order in a text, without its header.
"""
def orders_of(text)
  rows = filter((l) -> not is_blank(l), rest(lines(text)))
  map(order_of, rows)
end

@doc """
bad_orders: The orders whose quantity is not a number.
"""
def bad_orders(orders)
  filter((o) -> o[:qty].nil?, orders)
end

@doc """
total_qty: How many items the orders ask for together.
"""
def total_qty(orders)
  sum(map((o) -> o[:qty], orders))
end

@doc """
csv: Three orders as text, one with a quantity that is no number.
"""
csv = unlines(["id,item,qty", "a1,apple,3", "a2,pear,x", "a3,apple,4"])

test "text becomes records"
  orders = orders_of(csv)
  assert size(orders) == 3
  assert first(orders) == {id: "a1", item: "apple", qty: 3}
end

test "a field that is not a number is found, not read as zero"
  bad = bad_orders(orders_of(csv))
  assert map((o) -> o[:id], bad) == ["a2"]
end

test "the good rows add up"
  good = filter((o) -> o[:qty] != nil, orders_of(csv))
  assert total_qty(good) == 7
end

test "JSON in and out"
  doc = json_parse("{\"item\": \"apple\", \"qty\": 3}")
  assert get_str(doc, "item", "") == "apple"
  assert get_int(doc, "qty", 0) == 3
  assert get_int(doc, "missing", 0) == 0
  assert json_stringify({item: "apple", qty: 3}) ==
    "{\"item\":\"apple\",\"qty\":3}"
end

test "no rows is an empty list, not nil"
  assert orders_of(unlines(["id,item,qty"])) == []
end
