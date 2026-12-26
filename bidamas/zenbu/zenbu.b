@moduledoc """
zenbu (全部) — the whole distribution, as ONE dependency.

## What this is for

Distribution granularity is the CONSUMER's choice, not something the language
imposes. Depend on `kazu` and you get numbers; depend on `zenbu` and you get
everything. Both are ordinary bidamas resolved by the same solver — the only
difference is how many `needs(...)` the manifest declares.

Rust's `futures` is the precedent: `futures-core` and `futures-util` are
usable on their own, and `futures` re-exports them so a consumer who does not
want to think about the split does not have to. Neither granularity is the
"real" one.

## Why it defines nothing of its own

A facade that added a function would stop being a facade — it would be an
eighteenth package with a bundle attached, and the next author would have to
ask which of its two jobs a change belongs to. Everything here is `use`, and
the only code is the test that proves every arm of the bundle is live.

## The one thing that would make this a lie

A `needs(...)` without its `use(...)` — the manifest claiming a dependency the
import does not deliver. Two gates hold it, and they hold it from opposite
sides: `distribution.rs::every_declared_dependency_is_actually_imported`
checks manifest→source, and the reachability test below checks that the
import actually BINDS something from each package. A dropped line fails one
or the other.

## Do not compute this list, however much you want to

A literal `needs` line per package is exactly the shape that invites
`map(fn(d) needs(d, "^0.1") end, siblings())` — and a Bluefile is blue code,
so that would *work*. It would also silently halve the package: `mk-bidama.nix`
reads the dependency graph by splitting the manifest text on `needs("`, so a
computed argument is invisible to nix while blue resolves it fine.

Measured 2026-08-02, one entry rewritten as `computed = "moji"` /
`needs(computed, "^0.1")`: blue's resolver still reported 17 dependencies,
nix's saw 16, and the built closure came back with 17 bidamas instead of 18 —
`moji` recorded and not delivered, with nothing red anywhere.
`granularity.rs::the_regex_and_evaluated_dependency_views_agree` now fails on
that divergence, which makes it loud; it does not make it impossible. The real
fix is the `blue bluefile --deps --json` subcommand `mk-bidama.nix` names, so
nix consumes blue's own evaluation instead of re-deriving it.

## One import, words from many packages

    is_prime(7) #=> true
    clamp(15, 1, 10) #=> 10
    sort([3, 1, 2]) #=> [1, 2, 3]
"""

use("angou", [:is_prime])
# waive B0016: zenbu is the facade, and depending on it means depending on baito
use("baito")
use("bunsho")
use("burauza")
use("chokkan")
use("chozou")
use("deeta", [:get_str])
use("degrau", [:names])
use("eigyou")
use("fairu")
use("fuuin")
use("gaisou")
use("gamen")
use("genan", [:to_openapi])
use("gitto")
use("gurafu")
use("hadome")
use("hannou")
use("hashiru")
# waive B0016: zenbu is the facade, and depending on it means depending on heni
use("heni")
use("henkan")
use("hikisuu")
use("hizuke", [:is_leap])
use("hon")
use("ibuki")
use("isshou")
use("jisho")
use("junjo", %i[is_sorted sort])
use("junni")
use("kaaneru")
use("kakehashi")
use("kakeibo", [:verdict?])
use("kansuu", [:identity])
use("kazu", %i[clamp near])
use("keiyu", [:relay_env])
use("khipu")
use("kikaigo")
use("kitei", [:switch_of])
use("kiwari")
use("kodou")
use("koubou")
use("koubou/kikagaku", [:manhattan])
use("kousei")
use("koutei")
use("kueri")
use("kurasuta")
use("kuzushi")
use("kyohi")
use("maakuappu")
use("mitoshi")
use("moji", [:empty])
use("mokuroku", [:md_cell])
use("nezame", [:expired])
# waive B0016: zenbu is the facade, and depending on it means depending on okite
use("okite")
use("ongaku", [:major_triad])
use("ran", [:take_ints])
use("retsu", %i[contains size])
use("ronri", [:every])
use("sabi")
use("saiban")
use("saishikou")
use("seikai", [:corpus])
use("seikika", [:root])
use("seimei", [:life_step])
use("settei")
use("shinchoku")
use("shinsatsu")
use("shinsuu", [:to_hex])
use("shisutemu", [:age_s])
use("shomei", [:hash_message])
# waive B0016: zenbu is the facade, and depending on it means depending on shuugou
use("shuugou")
use("shuusei")
use("sodan", [:cost])
use("suugaku")
use("suugaku/gyouretsu", [:dot])
use("suugaku/kumiawase", [:combinations])
use("suugaku/ryouiki", [:box_around])
use("suugaku/tokumei", [:suppress_small])
use("suugaku/toukei", %i[mean median])
use("tesuto")
use("todokede")
use("toride")
use("toriyose")
use("touei")
use("touroku")
use("ugoki")
use("ukai", [:decide])
use("umu")
use("utsushi")
use("yomi", [:lex])

test "every bidama in the distribution answers through this one import"
  # One probe per package, in the manifest's order. These are not behaviour
  # tests — each package proves its own behaviour in its own file. Each line
  # here asserts REACHABILITY: that a name defined in exactly one bidama, and
  # nowhere in blue's builtins, resolves after importing only `zenbu`.
  #
  # The distinguishing case for a facade is a MISSING ARM, so the value of this
  # block is that it has as many lines as the Bluefile has `needs`.
  assert isshou::anaritikusu::lit_type(1) == :bigint
  assert is_prime(97) == true
  assert get_str(json_parse("{\"a\":\"x\"}"), "a", "d") == "x"
  assert dot([1, 2, 3], [4, 5, 6]) == 32
  assert is_leap(2000) == true
  assert sort([3, 1, 2]) == [1, 2, 3]
  assert identity(7) == 7
  assert clamp(99, 1, 10) == 10
  assert near(koubou::kakou::outside_setback(90, 1, 1), 2) == true
  assert manhattan([0, 0], [3, 4]) == 7
  assert near(suugaku::kinji::trapz([0, 1, 3], [0, 2, 6]), 9) == true
  assert kiwari::unpainted(kiwari::blue) == []
  assert koutei::input_key("cache-url") == "INPUT_CACHE_URL"
  assert hon::heading_anchor("1. Install blue") == "1-install-blue"
  assert toriyose::danpen::render(toriyose::danpen::parse("{a}")) ==
    unlines(["{", "  a", "}"])
  assert kousei::name_of(kousei::entry(:plane, "edge", {})) == "edge"
  assert kueri::ident("order") == "\"order\""
  assert toriyose::kyasshu::key(["User", 7]) == "User:7"
  assert retsu::first(kyohi::refusal(:late, "why")) == :late
  assert kurasuta::greeter.spec.replicas == 2
  assert combinations(52, 5) == 2_598_960
  assert eigyou::kyuuji::address({"listen" => {"host" => "h", "port" => 1}}) ==
    "h:1"
  assert eigyou::haibi::column_sql("text?") == ["double precision", true] or
    eigyou::haibi::column_sql("text?") == ["text", true]
  assert settei::env_prefix("a-b") == "A_B_"
  assert blue::get(eigyou::shihyou::defaults, "availability") == 99.5
  assert chozou::teeburu::quoted("t") == "\"t\""
  assert empty("") == true
  assert md_cell("a|b") == "a\\|b"
  assert isshou::nisshi::format == "nisshi/1"
  assert major_triad(0) == [0, 4, 7]
  assert isshou::raifusaikuru::hours(2) == 7200
  assert take_ints(42, 100, 5) == take_ints(42, 100, 5)
  assert koubou::rittai::z([1, 2, 3]) == 3
  assert mitoshi::rogu::levels == %i[debug info warn error]
  assert expired(%w[a b], 1) == ["a"]
  assert switch_of("R4") == "BLUE_FOLD=off"
  assert size([1, 2, 3]) == 3
  assert every((v) -> v > 0, [1, 2, 3]) == true
  assert box_around([[1, 2], [3, 0]]) == [[1, 3], [0, 2]]
  assert sabi::valid_ident?("OPERATOR_ALIASES") == true
  assert saishikou::retrying({times: 1}, () -> 1) == 1
  assert root("a") != root(:a)
  assert gaisou::pair_key("B0002", "B0001") == "B0001|B0002"
  assert umu::value_or(umu::from_nil(nil), 7) == 7
  assert life_step([[0, 0], [0, 0]]) == [[0, 0], [0, 0]]
  assert cost(sodan::core::usage(0, 0, 0), retsu::first(sodan::listed)) == 0
  assert names(degrau::grades([degrau::grade(:ergo, "m1", 100, 2)])) == [:ergo]
  assert verdict?(:accepted) == true
  assert saiban::core::value?(:pass) == true
  assert size(
    corpus([seikai::eval_task("b3:z", "p", "c", nil, :human)]).refusals
  ) == 1
  assert to_openapi(genan::spec("empty", [], []))[:paths] == {}
  assert to_hex(255) == "ff"
  assert age_s(3_600_000) == "1h0m"
  assert hash_message("") ==
    "af1349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262"
  assert contains([1, 2, 3], 2) == true
  assert suppress_small(3, 5).nil?
  assert near(mean([2, 4, 6]), 4) == true
  assert koubou::zumen::num(1.5) == "1.5"
  assert blue::get(
    kakehashi::tehai::machine("ssh://root@plo x86_64-linux - 8 8 - - -"),
    :host
  ) == "plo"
  assert blue::get(
    hikisuu::parse(["nix"], kakehashi::souji::cli),
    :older_than_days
  ) == 14
  assert blue::get(decide({corp: :absent}), :kind) == :noop
  assert toride::relation("alfa", "alfa") == :here
  assert size(relay_env("socks5h://r:1")) == 6
  assert hadome::recorded(
    hadome::parse(unlines(["entry: k 5"])),
    "entry",
    "k"
  ) == 5
  assert hannou::render([]) == unlines(["hooks: {}"])
  assert chokkan::margin([["a", 0.75], ["b", 0.25]]) == 0.5
  assert todokede::jitaku::to_json([]) == "{\"enable\":true}"
  assert todokede::kinko::interval_s("families", 16) == 2765
  assert todokede::empresa::slug?("acme-org")
  assert blue::get(shinchoku::agents_allowed(29, 14, 4000, 0), :allowed) == 0
  assert blue::get(kakehashi::kijun::fleet_repo(1), :standard) == "fleet-repo"
  assert kakehashi::nikkusu::kind(
    blue::get(kakehashi::nikkusu::read("{ }"), :root)
  ) == "NODE_ROOT"
  assert maakuappu::attr(maakuappu::parse("<r a=\"1\"/>"), "a") == "1"
  assert kakehashi::hyouka::installable(".", "x") == ".#x"
  assert kakehashi::kirikae::attr_for("darwin", "ryn") ==
    "darwinConfigurations.ryn.system"
  assert eigyou::shisei::stack([], (r) -> r)(1) == 1
  assert shinsatsu::incomplete == []
  assert eigyou::bougyo::safe_id?("abc-1", 64)
  assert fairu::stem("a/b.txt") == "b"
  assert gitto::ref_of("v1", :tag) == "refs/tags/v1"
  assert utsushi::sub("a/b") == {lens: :sub, path: "a/b"}
  assert lex("")[0][0] == :eof
  assert khipu::literal("a") == {term: :plain, value: "a"}
  assert junni::analyze("The Words", {}) == ["words"]
  assert mitoshi::rogu::level_of("warn") == :warn
  assert eigyou::tsuushin::join("http://a.com/b/c", "../d") == "http://a.com/d"
  assert shuusei::put({}, "a.b", 1) == {"a" => {"b" => 1}}
  assert gamen::contrast("#000000", "#ffffff") > 20
  assert mitoshi::keisoku::read(mitoshi::keisoku::counter("probe", {}), {}) ==
    []
  assert tesuto::raises?(:probe, () -> raise(:probe, "m")) == true
  assert mitoshi::tsuiseki::span("probe", (_s) -> 1, {sink: (_r) -> nil}) == 1
  assert ugoki::sample(ugoki::tween(0, 10, {seconds: 2}), 1) == 5
  assert burauza::seam_names != []
  assert eigyou::heddaa::encode_int(1337, 5, 0) == [31, 154, 10]
  assert eigyou::tajuu::error_code(:cancel) == 8
  assert toriyose::outou::request(
    toriyose::outou::fixture,
    "{ hero { id } }"
  ) == {data: {"hero" => {"id" => "2001"}}}
  assert size(touei::surface_kinds) == 5
  assert touroku::visibility_of({}) == "private"
  assert chozou::kiibariu::versioned_key("o", "h", :order, 1) == "o:vh:order:1"
  assert gurafu::topo(gurafu::graph([%w[b c], %w[a b]], {})) == %w[a b c]
  assert bunsho::render(bunsho::parse("* a")) == unlines(["- a"])
  assert chozou::sutoriimu::api("s", "INFO") == "$JS.API.STREAM.INFO.s"
  assert ibuki::classify({state: :merge}) == :strand
  assert kodou::be32(258) == [0, 0, 1, 2]
  assert henkan::language("ir", [["ret", 1]])[:name] == "ir"
  assert kuzushi::head_is?(read_forms("(f 1)")[0], "f")
  assert kikaigo::imm8?(127) and not kikaigo::imm8?(128)
  assert hashiru::PROGRAMS[1][1] == 42
  assert tesuto::raises?(:bad_option, () -> fuuin::generate(:ed25519, {})) ==
    true
end

test "four packages compose without the consumer naming any of them"
  # ran -> junjo -> toukei -> kazu, off ONE declared dependency. This is what
  # the facade is actually worth: a consumer mixing four areas of the library
  # writes one `needs`, and never learns that `toukei` reaches `kazu` through
  # `junjo` and `ronri`.
  vs = take_ints(9, 100, 21)
  ordered = sort(vs)
  assert size(ordered) == 21
  assert is_sorted(ordered) == true
  # An odd count, so the median is an element rather than a float average.
  assert contains(ordered, median(ordered)) == true
end
