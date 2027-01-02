@doc """
init: The state at the start.
"""
def init()
  0
end

@doc """
frame: A square, then a clear, then another square.
"""
def frame(s, i)
  {
    state: s,
    draw: [
      {op: :rect, x: 0, y: 0, w: 10, h: 10, colour: [1, 0, 0]},
      {op: :clear, colour: [0, 0, 1]},
      {op: :rect, x: 0, y: 0, w: 20, h: 20, colour: [0, 1, 0]}
    ]
  }
end

@doc """
event: The state after a touch, which changes nothing.
"""
def event(s, e)
  s
end
