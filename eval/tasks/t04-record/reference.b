@doc """
item: A thing in stock, with its price and how many there are.
"""
record item(name: Str, price: Int, qty: Int)

@doc """
total: What the items cost together.
"""
def total(items)
  reduce((n, i) -> n + i.price * i.qty, 0, items)
end

@doc """
restock: An item with more in stock.
"""
def restock(i, n)
  item(**i, qty: i.qty + n)
end
