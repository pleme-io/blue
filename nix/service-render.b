use("eigyou/haibi")
use("fairu", [:write_tree])

@doc """
lock: The lock of the project.
"""
lock = json_read(read_file(argv_get(0)))

@doc """
manifest: What the lock says of the project.
"""
manifest = lock["manifest"]

@doc """
name: The service that is asked for.
"""
name = argv_get(1)

@doc """
svc: What is declared of that service.
"""
svc = get(manifest["services"], name)

if svc.nil?
  raise(:no_service, "the lock declares no service #{name}")
end

write_tree(argv_get(2), eigyou::haibi::files(name, manifest["version"], svc))
