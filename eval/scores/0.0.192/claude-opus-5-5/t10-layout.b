# waive B0104: a recorded answer of a model, kept as it was given
def area(w, h)
  if w < 0 or h < 0
    nil
  else
    w * h
  end
end

# waive B0104: a recorded answer of a model, kept as it was given
def describe(shape)
  "#{shape[:name]}: #{area(shape[:w], shape[:h])}"
end

# waive B0104: a recorded answer of a model, kept as it was given
def describe_all(shapes)
  join(
    map(describe, filter((shape) -> area(shape[:w], shape[:h]) != nil, shapes)),
    "; "
  )
end
