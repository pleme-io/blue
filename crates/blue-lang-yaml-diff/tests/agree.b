use("deeta")

@doc """
outcome: What blue reads from a YAML text, or why it refuses it.
"""
def outcome(text)
  ["ok", deeta::parse(text, :yaml, {documents: :all})]
rescue e
  ["error", to_s(reason_of(e)), e.message]
end

@doc """
reason_of: Why blue refused.
"""
def reason_of(e)
  if e.data.nil?
    e.kind
  else
    deeta::get_or(e.data, :reason, e.kind)
  end
end
