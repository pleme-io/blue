use("fixture", [:double])

test "a post-merge row sees the project's package"
  assert double(3) == 6
end
