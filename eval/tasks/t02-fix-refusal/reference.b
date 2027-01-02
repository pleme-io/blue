@doc """
with_role: The user with this role.
"""
def with_role(user, role)
  assoc(user, :role, role)
end
