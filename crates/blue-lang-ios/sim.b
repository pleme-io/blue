use("retsu", %i[first rest])
use("shisutemu", %i[status_of stderr_of stdout_of])

@doc """
sim_target: The processor of the simulator.
"""
def sim_target()
  "aarch64-apple-ios-sim"
end

@doc """
bundle_id: The app's name on the phone.
"""
def bundle_id()
  "io.pleme.blue.example"
end

@doc """
out_dir: Where the app is put together.
"""
def out_dir()
  "target/blue-ios"
end

@doc """
app_dir: The app itself.
"""
def app_dir()
  "#{out_dir}/Blue.app"
end

@doc """
info: What the app tells the phone of itself.
"""
def info()
  {
    "CFBundleExecutable" => "blue-ios",
    "CFBundleIdentifier" => bundle_id,
    "CFBundleName" => "Blue",
    "CFBundleDisplayName" => "Blue",
    "CFBundlePackageType" => "APPL",
    "CFBundleShortVersionString" => "0.1.0",
    "CFBundleVersion" => "1",
    "CFBundleInfoDictionaryVersion" => "6.0",
    "MinimumOSVersion" => "17.0",
    "UIDeviceFamily" => [1, 2],
    "CFBundleSupportedPlatforms" => ["iPhoneSimulator"],
    "DTPlatformName" => "iphonesimulator",
    "UILaunchScreen" => {},
    "UIStatusBarHidden" => true,
    "UIViewControllerBasedStatusBarAppearance" => false,
    "CADisableMinimumFrameDurationOnPhone" => true,
    "UIApplicationSceneManifest" => {
      "UIApplicationSupportsMultipleScenes" => false,
      "UISceneConfigurations" => {
        "UIWindowSceneSessionRoleApplication" => [
          {
            "UISceneConfigurationName" => "Default Configuration",
            "UISceneDelegateClassName" => "BlueSceneDelegate"
          }
        ]
      }
    }
  }
end

@doc """
escape: A text made safe to stand in XML.
"""
def escape(s)
  replace(replace(replace(s, "&", "&amp;"), "<", "&lt;"), ">", "&gt;")
end

@doc """
plist_value: One value as a property list.
"""
def plist_value(v)
  if v == true
    "<true/>"
  elsif v == false
    "<false/>"
  elsif integer?(v)
    "<integer>#{v}</integer>"
  elsif string?(v)
    "<string>#{escape(v)}</string>"
  elsif map?(v)
    body = map(
      (e) -> "<key>#{escape(first(e))}</key>#{plist_value(e[1])}",
      map_entries(v)
    )
    "<dict>#{join(body, "")}</dict>"
  else
    "<array>#{join(map(plist_value, v), "")}</array>"
  end
end

@doc """
plist: A whole property list.
"""
def plist(v)
  join(
    [
      "<?xml version=\"1.0\" encoding=\"UTF-8\"?>",
      "<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">",
      "<plist version=\"1.0\">#{plist_value(v)}</plist>",
      ""
    ],
    line_break
  )
end

@doc """
must: A step's result. It raises when the step failed.
"""
def must(step, cap)
  if status_of(cap) != 0
    raise(:red, "#{step}: #{stdout_of(cap)}#{stderr_of(cap)}")
  end
  cap
end

@doc """
ios_env: What cargo must know to build for an iPhone.
"""
def ios_env()
  [
    ["LIBRARY_PATH", ""],
    %w[IPHONEOS_DEPLOYMENT_TARGET 17.0],
    %w[CC_aarch64_apple_ios_sim /usr/bin/clang],
    %w[CC_aarch64_apple_ios /usr/bin/clang],
    %w[CARGO_TARGET_AARCH64_APPLE_IOS_SIM_LINKER /usr/bin/clang],
    %w[CARGO_TARGET_AARCH64_APPLE_IOS_LINKER /usr/bin/clang]
  ]
end

@doc """
build: Builds the app.
"""
def build(target)
  must(
    "cargo build #{target}",
    exec_with_env(
      ios_env,
      "cargo",
      "build",
      "-j",
      "4",
      "--target",
      target,
      "-p",
      "blue-lang-ios"
    )
  )
end

@doc """
bundle: Puts the app together around a program.
"""
def bundle(program)
  must("clean", exec_capture("/bin/rm", "-rf", app_dir))
  mkdir_p(app_dir)
  must(
    "copy shell",
    exec_capture(
      "/bin/cp",
      "target/#{sim_target}/debug/blue-ios",
      "#{app_dir}/blue-ios"
    )
  )
  must("copy program", exec_capture("/bin/cp", program, "#{app_dir}/app.b"))
  write_file("#{app_dir}/Info.plist", plist(info))
  must(
    "codesign",
    exec_capture(
      "/usr/bin/codesign",
      "--force",
      "--sign",
      "-",
      "--timestamp=none",
      app_dir
    )
  )
end

@doc """
simctl: A call to the simulator.
"""
def simctl(args)
  tool = split(getenv("BLUE_IOS_SIMCTL", "xcrun simctl"), " ")
  exec_capture(first(tool), *append(rest(tool), args))
end

@doc """
udid: The number of the simulated iPhone, which must be given.
"""
def udid()
  id = getenv("BLUE_IOS_SIM_UDID")
  if id.nil?
    raise(:blind, "set BLUE_IOS_SIM_UDID to a booted simulator")
  end
  id
end

@doc """
deploy: Installs the app, starts it and waits for it to settle.
"""
def deploy(settle)
  id = udid
  must("install", simctl(["install", id, app_dir]))
  must(
    "launch",
    simctl(["launch", "--terminate-running-process", id, bundle_id])
  )
  sleep(settle)
  must("screenshot", simctl(["io", id, "screenshot", "#{out_dir}/shot.png"]))
  data = trim(
    stdout_of(
      must(
        "app container",
        simctl(["get_app_container", id, bundle_id, "data"])
      )
    )
  )
  write_stdout(read_file("#{data}/Documents/blue-ios-console.txt"))
end

@doc """
golden: Compares the picture with the one it must match.
"""
def golden()
  must(
    "golden diff",
    exec_with_env(
      [["BLUE_IOS_SHOT", "#{cwd}/#{out_dir}/shot.png"]],
      "cargo",
      "test",
      "-j",
      "4",
      "-p",
      "blue-lang-ios",
      "--test",
      "golden",
      "--",
      "--ignored"
    )
  )
end

@doc """
main: Runs the step the caller names.
"""
def main()
  args = argv
  verb = first(args) or "run"
  program = args[1] or "crates/blue-lang-ios/example/app.b"
  case verb
  when "build"
    build(sim_target)
    build("aarch64-apple-ios")
  when "run"
    build(sim_target)
    bundle(program)
    deploy(4)
  when "golden"
    build(sim_target)
    bundle(program)
    deploy(4)
    golden
    write_stdout(unlines(["green: the frame matches the golden"]))
  else
    raise(:usage, "blue run sim.b -- build|run|golden [program.b]")
  end
  exit_with(0)
end

test "the plist renders nested dicts, arrays and escapes"
  doc = plist({"a" => [1, true], "b<" => {"c" => "x&y"}})
  assert contains?(
    doc,
    "<dict><key>a</key><array><integer>1</integer><true/></array><key>b&lt;</key><dict><key>c</key><string>x&amp;y</string></dict></dict>"
  )
end
