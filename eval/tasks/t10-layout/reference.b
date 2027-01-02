@doc """
area: The area of a rectangle, or nil when a side is below zero.
"""
def area(w, h)
  if w < 0 or h < 0
    nil
  else
    w * h
  end
end

@doc """
describe: A shape with its area.
"""
def describe(shape)
  "#{shape[:name]}: #{area(shape[:w], shape[:h])}"
end

@doc """
describe_all: Every shape that has an area, as one text.
"""
def describe_all(shapes)
  join(
    map(describe, filter((shape) -> area(shape[:w], shape[:h]) != nil, shapes)),
    "; "
  )
end
