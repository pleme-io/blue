use std::path::{Path, PathBuf};
use std::process::ExitCode;

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1).peekable();
    let mut receipt = None;
    let mut allow = Vec::new();
    loop {
        match args.peek().map(String::as_str) {
            Some("--door-receipt") => {
                args.next();
                receipt = args.next().map(PathBuf::from);
            }
            Some("--allow") => {
                args.next();
                allow.extend(args.next());
            }
            _ => break,
        }
    }
    let hold = if allow.is_empty() {
        None
    } else {
        match blue_lang_runtime::session::granted(&allow) {
            Ok(caps) => {
                let frame = blue_lang_runtime::session::frame_granting(&caps);
                Some(blue_lang_runtime::Hold {
                    grantors: vec![(blue_lang_runtime::Grantor::Flag, frame.clone())],
                    ..blue_lang_runtime::Hold::from(frame)
                })
            }
            Err(e) => {
                eprintln!("blue-component: {e}");
                return ExitCode::from(64);
            }
        }
    };
    let Some(file) = args.next().map(PathBuf::from) else {
        eprintln!("blue-component: name the program to run (argv[1])");
        return ExitCode::from(64);
    };
    let mut rest: Vec<String> = args.collect();
    if rest.first().map(String::as_str) == Some("--") {
        rest.remove(0);
    }
    blue_lang_runtime::sys::set_program_args(rest);
    if let Some(dir) = file.parent().filter(|d| *d != Path::new("")) {
        if let Err(e) = std::env::set_current_dir(dir) {
            eprintln!("blue-component: {}: {e}", dir.display());
            return ExitCode::from(66);
        }
    }
    let text = match std::fs::read_to_string(&file) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("blue-component: {}: {e}", file.display());
            return ExitCode::from(66);
        }
    };
    if let Some(receipt) = &receipt {
        let door = r#"{"constructs":[],"door":"wasi","format":"blue-door","version":1,"why":"the blue-component, the whole pipeline compiled to wasm32-wasip2, under a WASI host"}"#;
        if let Err(e) = std::fs::write(receipt, door) {
            eprintln!("blue-component: {}: {e}", receipt.display());
            return ExitCode::from(73);
        }
    }
    let loader = blue_lang_pkg::load_path::LoadPath::for_entry(&file);
    match blue_lang_runtime::pipeline::run_framed(
        blue_lang_runtime::uses::Entry {
            path: Some(&file),
            text: &text,
        },
        blue_lang_runtime::inputs::Inputs::new(),
        &loader,
        None,
        hold.as_ref(),
    ) {
        Ok(_) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("blue-component: {e}");
            ExitCode::FAILURE
        }
    }
}
