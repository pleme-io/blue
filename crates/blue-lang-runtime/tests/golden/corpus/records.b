@doc """
pt: A place on a plane.
"""
record pt(x: Int, y: Int)

@doc """
sx: How far right a place lies.
"""
def sx(p: pt) -> Int
  p.x + 1
end

@doc """
origin: The place where both distances are zero.
"""
def origin()
  pt(0, 0)
end
