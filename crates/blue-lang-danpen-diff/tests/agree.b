use("toriyose/danpen")

@doc """
printed: A GraphQL text as blue prints it, or why it was refused.
"""
def printed(text, compact)
  format = if compact
    :compact
  else
    :graphql
  end
  toriyose::danpen::render(toriyose::danpen::parse(text), format)
rescue e
  "!#{e.kind}: #{e.message}"
end

@doc """
shown: Findings as one line each.
"""
def shown(findings)
  map((f) -> "#{f[:rule]}: #{f[:message]}", findings)
end

@doc """
schema_findings: What blue finds wrong in a schema.
"""
def schema_findings(text)
  shown(toriyose::danpen::check(toriyose::danpen::parse(text)))
rescue e
  ["#{e.kind}: #{e.message}"]
end

@doc """
prepared: A schema made ready to check queries.
"""
def prepared(text)
  toriyose::danpen::schema_of(toriyose::danpen::parse(text))
end

@doc """
document_findings: What blue finds wrong in a query under a schema.
"""
def document_findings(text, schema)
  shown(toriyose::danpen::check(toriyose::danpen::parse(text), schema))
rescue e
  ["#{e.kind}: #{e.message}"]
end
