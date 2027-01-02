@doc """
init: The state at the start.
"""
def init()
  0
end

@doc """
frame: A picture with two things that cannot be drawn.
"""
def frame(s, i)
  {
    state: s,
    draw: [
      {op: :circle},
      {op: :clear, colour: [0, 1, 0]},
      {op: :rect, x: 0, y: 0, w: 1, h: 1, colour: [2, 0, 0]}
    ]
  }
end

@doc """
event: The state after a touch, which changes nothing.
"""
def event(s, e)
  s
end
