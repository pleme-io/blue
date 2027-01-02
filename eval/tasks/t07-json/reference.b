use("junjo", [:sort])

@doc """
adult?: Whether a person is 18 or older.
"""
def adult?(person)
  age = person["age"]
  age != nil and age >= 18
end

@doc """
adults: The names of the adults, in order.
"""
def adults(text)
  sort(map((p) -> p["name"], filter(adult?, json_read(text))))
end
