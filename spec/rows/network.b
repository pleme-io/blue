# The network: NATS, HTTP, PostgreSQL and RESP over TCP. Each row is host(). A row runs with no
# peer, so it states what blue promises without one: a refused connection
# raises naming the primitive, a handle of the wrong kind is refused, and an
# https URL with no server to answer names the primitive too. The exchanges
# themselves run against a real nats-server and a TCP listener in
# crates/blue-lang-runtime/tests/net.rs; live https (rustls, Mozilla roots)
# is proven by the tls-smoke program and the televisao freshness vigy.

row(
  "network.nats_connect.refused",
  "nats_connect(\"nats://127.0.0.1:1\", 10000)",
  fails(:eval, "nats_connect"),
  covers("builtin:nats_connect"),
  host(),
  flaky("G23", "component")
)

row(
  "network.nats_publish.not_a_connection",
  "nats_publish(\"bus\", \"home.light\", \"on\")",
  fails(:eval, "expected a NATS connection"),
  covers("builtin:nats_publish"),
  host()
)

row(
  "network.nats_request.not_a_connection",
  "nats_request(nil, \"svc.echo\", \"hi\", 100)",
  fails(:eval, "expected a NATS connection"),
  covers("builtin:nats_request"),
  host()
)

row(
  "network.nats_subscribe.not_a_connection",
  "nats_subscribe(1, \"home.>\")",
  fails(:eval, "expected a NATS connection"),
  covers("builtin:nats_subscribe"),
  host()
)

row(
  "network.nats_next_message.not_a_subscription",
  "nats_next_message(\"sub\", 0)",
  fails(:eval, "expected a subscription"),
  covers("builtin:nats_next_message"),
  host()
)

row(
  "network.nats_unsubscribe.not_a_subscription",
  "nats_unsubscribe([])",
  fails(:eval, "expected a subscription"),
  covers("builtin:nats_unsubscribe"),
  host()
)

row(
  "network.nats_close.not_a_connection",
  "nats_close(:bus)",
  fails(:eval, "expected a NATS connection"),
  covers("builtin:nats_close"),
  host()
)

row(
  "network.http_request.https_unreachable_refused",
  "http_request(\"GET\", \"https://127.0.0.1:1/\", nil, nil, 10000)",
  fails(:eval, "http_request"),
  covers("builtin:http_request"),
  host(),
  flaky("G24", "component")
)

row(
  "network.http_request.https_bad_name_refused",
  "http_request(\"GET\", \"https://not a name/\", nil, nil, 500)",
  fails(:eval, "http_request"),
  covers("builtin:http_request"),
  host()
)

row(
  "network.http_pipe.refused_upstream_is_an_error",
  "http_pipe(\"GET\", \"http://127.0.0.1:1/\", nil, nil, 10000)",
  fails(:eval, "http_pipe"),
  covers("builtin:http_pipe"),
  host(),
  flaky("G24", "component")
)

row(
  "network.http_pipe.bad_name_refused",
  "http_pipe(\"GET\", \"http://not a name/\", nil, nil, 500)",
  fails(:eval, "http_pipe"),
  covers("builtin:http_pipe"),
  host()
)

row(
  "network.tcp_connect_ms.refused_is_an_answer",
  "take(2, tcp_connect_ms(\"127.0.0.1\", 1, 500))",
  value("[:error, :refused]"),
  covers("builtin:tcp_connect_ms"),
  host()
)

row(
  "network.tcp_connect_ms.bad_port",
  "tcp_connect_ms(\"127.0.0.1\", 0, 500)",
  fails(:eval, "port must be 1..=65535"),
  host()
)

row(
  "network.udp.a_datagram_arrives_whole_with_its_sender",
  join_lines(
    [
      "a = udp_open(\"127.0.0.1:0\")",
      "b = udp_open(\"127.0.0.1:0\")",
      "none = udp_read(b)",
      "sent = udp_send(a, \"hi\", net_ends(b).here)",
      "net_wait([[b, :read]])",
      "seen = udp_read(b, :peek)",
      "got = udp_read(b)",
      "same = got[1] == net_ends(a).here",
      "tcp_close(a)",
      "tcp_close(b)",
      "[none, sent, bytes_text(got[0]), same, seen == got, net_ends(a).there]"
    ]
  ),
  value("[nil, true, \"hi\", true, true, nil]"),
  covers(
    "builtin:udp_open",
    "builtin:udp_send",
    "builtin:udp_read",
    "builtin:net_ends"
  ),
  host()
)

row(
  "network.udp_open.no_address",
  "udp_open(\"nowhere\")",
  fails(:eval, "invalid socket address"),
  covers("builtin:udp_open"),
  host()
)

row(
  "network.tcp_close.one_side",
  join_lines(
    [
      "l = tcp_listen(\"127.0.0.1:0\")",
      "c = tcp_connect(net_ends(l).here, 1000)",
      "net_wait([[l, :read]])",
      "s = tcp_accept(l)",
      "tcp_close(c, :write)",
      "net_wait([[s, :read]])",
      "ended = tcp_read(s, 8)",
      "tcp_write(s, \"ok\")",
      "net_wait([[c, :read]])",
      "[ended, bytes_text(tcp_read(c, 8)), net_ends(c).there == net_ends(s).here]"
    ]
  ),
  value("[nil, \"ok\", true]"),
  covers("builtin:tcp_close", "builtin:net_ends"),
  host()
)

row(
  "network.unix.round_trip_at_a_path",
  join_lines(
    [
      "at = concat(\"unix:\", path_join(temp_dir(\"blue-spec-unix\"), \"door\"))",
      "l = tcp_listen(at)",
      "c = tcp_connect(at, 1000)",
      "net_wait([[l, :read]])",
      "s = tcp_accept(l)",
      "tcp_write(c, \"hi\")",
      "tcp_close(c, :write)",
      "net_wait([[s, :read]])",
      "got = bytes_text(tcp_read(s, 8))",
      "[got, tcp_read(s, 8), net_ends(l).here == at, net_ends(c) == {here: \"unix:\", there: at}, net_ends(s).here == at]"
    ]
  ),
  value("[\"hi\", nil, true, true, true]"),
  covers("builtin:tcp_listen", "builtin:tcp_connect", "builtin:net_ends"),
  host()
)

row(
  "network.unix.no_listener_and_no_port",
  join_lines(
    [
      "at = concat(\"unix:\", path_join(temp_dir(\"blue-spec-unix-none\"), \"door\"))",
      "none = (tcp_connect(at, 100) rescue :refused)",
      "l = tcp_listen(at)",
      "[none, (tcp_port(l) rescue :no_port), (tcp_listen(at) rescue :taken)]"
    ]
  ),
  value("[:refused, :no_port, :taken]"),
  covers("builtin:tcp_port"),
  host()
)

row(
  "network.tcp_listen.port_and_no_waiting_connection",
  join_lines(
    ["l = tcp_listen(\"127.0.0.1:0\")", "[tcp_port(l) > 0, tcp_accept(l)]"]
  ),
  value("[true, nil]"),
  covers("builtin:tcp_listen", "builtin:tcp_port", "builtin:tcp_accept"),
  host()
)

row(
  "network.tcp.round_trip_through_net_wait",
  join_lines(
    [
      "l = tcp_listen(\"127.0.0.1:0\")",
      "c = tcp_connect(concat(\"127.0.0.1:\", tcp_port(l)), 1000)",
      "net_wait([[l, :read]], 1000)",
      "s = tcp_accept(l)",
      "sent = tcp_write(c, \"hi\")",
      "ready = net_wait([[s, :read]], 1000)",
      "got = bytes_text(tcp_read(s, 16))",
      "tcp_close(c)",
      "tcp_close(c)",
      "[sent, last(first(ready)), got, tcp_read(c, 16)]"
    ]
  ),
  value("[2, :read, \"hi\", nil]"),
  covers(
    "builtin:tcp_connect",
    "builtin:tcp_write",
    "builtin:tcp_read",
    "builtin:tcp_close",
    "builtin:net_wait"
  ),
  host()
)

row(
  "network.net_wait.nothing_ready_is_empty",
  join_lines(["l = tcp_listen(\"127.0.0.1:0\")", "net_wait([[l, :read]], 0)"]),
  value("[]"),
  host()
)

row(
  "network.net_wait.not_a_handle",
  "net_wait([[1, :read]], 0)",
  fails(:eval, "not a handle net_wait can wait on"),
  host()
)

row(
  "network.http_listen.bad_address",
  "http_listen(\"no-port-here\")",
  fails(:eval, "cannot listen"),
  covers("builtin:http_listen"),
  host()
)

row(
  "network.http_listen.bad_max_request",
  "http_listen(\"127.0.0.1:0\", {max_request: 0})",
  fails(:eval, "max_request 0 is not positive"),
  covers("builtin:http_listen"),
  host()
)

row(
  "network.http_listen.options_are_a_record",
  "http_listen(\"127.0.0.1:0\", 5)",
  fails(:eval, "options are a record"),
  covers("builtin:http_listen"),
  host()
)

row(
  "network.http_listener_port.not_a_listener",
  "http_listener_port(:x)",
  fails(:eval, "expected a listener"),
  covers("builtin:http_listener_port"),
  host()
)

row(
  "network.http_next_request.not_a_listener",
  "http_next_request(:x, 0)",
  fails(:eval, "expected a listener"),
  covers("builtin:http_next_request"),
  host()
)

row(
  "network.http_respond.not_a_request",
  "http_respond(:x, 200, nil, nil)",
  fails(:eval, "expected a request"),
  covers("builtin:http_respond"),
  host()
)

row(
  "network.pg_connect.not_postgres",
  "pg_connect(\"mysql://u@h/d\")",
  fails(:eval, "the scheme is postgres://"),
  covers("builtin:pg_connect"),
  host()
)

row(
  "network.pg_query.not_a_connection",
  "pg_query(:db, \"SELECT 1\", [])",
  fails(:eval, "expected a Postgres connection"),
  covers("builtin:pg_query"),
  host()
)

row(
  "network.pg_execute.not_a_connection",
  "pg_execute(:db, \"SELECT 1\")",
  fails(:eval, "expected a Postgres connection"),
  covers("builtin:pg_execute"),
  host()
)

row(
  "network.pg_close.not_a_connection",
  "pg_close(:db)",
  fails(:eval, "expected a Postgres connection"),
  covers("builtin:pg_close"),
  host()
)

row(
  "network.resp_connect.tls_unreachable",
  "resp_connect(\"127.0.0.1\", 1, nil, true)",
  fails(:eval, "resp_connect"),
  covers("builtin:resp_connect"),
  host(),
  flaky("G24", "component")
)

row(
  "network.resp_connect.plaintext_only_on_loopback",
  "resp_connect(\"10.0.0.1\", 6379, nil, false)",
  fails(:eval, "only for 127.0.0.1"),
  host()
)

row(
  "network.resp_command.not_a_connection",
  "resp_command(:cache, [\"PING\"])",
  fails(:eval, "expected a RESP connection"),
  covers("builtin:resp_command"),
  host()
)

row(
  "network.resp_pipeline.not_a_connection",
  "resp_pipeline(:cache, [[\"PING\"]])",
  fails(:eval, "expected a RESP connection"),
  covers("builtin:resp_pipeline"),
  host()
)

row(
  "network.resp_next.not_a_connection",
  "resp_next(:cache, 0)",
  fails(:eval, "expected a RESP connection"),
  covers("builtin:resp_next"),
  host()
)

row(
  "network.resp_close.not_a_connection",
  "resp_close(:cache)",
  fails(:eval, "expected a RESP connection"),
  covers("builtin:resp_close"),
  host()
)

row(
  "network.nats_inbox.not_a_connection",
  "nats_inbox(\"bus\")",
  fails(:eval, "expected a NATS connection"),
  covers("builtin:nats_inbox"),
  host()
)

row(
  "network.usb_control_in.absent_device_refused",
  "usb_control_in(65534, 65535, 161, 0, 0, 0, 10, 100)",
  fails(:eval, "no USB device fffe:ffff"),
  covers("builtin:usb_control_in"),
  host(),
  pending("G22", "component")
)

row(
  "network.serial_open.not_a_serial_device_refused",
  "serial_open(\"/dev/null\")",
  fails(:eval, "not a serial device"),
  covers("builtin:serial_open"),
  host(),
  pending("G22", "component")
)

row(
  "network.http_batch.empty",
  "http_batch([])",
  value("[]"),
  covers("builtin:http_batch"),
  host()
)

row(
  "network.http_batch.https_refused",
  "http_batch([[\"GET\", \"https://127.0.0.1:1/\", nil, nil, 10000]])",
  fails(:eval, "http_batch"),
  host(),
  flaky("G24", "component")
)
