//! That `fiber_ui.h` and the Rust that implements it agree, which no compiler checks: where they
//! don't, one reads the other's memory wrong. They're compared as text.

use std::{collections::BTreeMap, fs};

/// A type that both have: what it is, and how many pointers away.
type Type = (String, usize);

fn read(path: &str) -> String {
    let text = fs::read_to_string(format!("{}/{path}", env!("CARGO_MANIFEST_DIR"))).unwrap();
    text.lines().map(|line| line.split("//").next().unwrap()).collect::<Vec<_>>().join("\n")
}

/// `fiber_ui.h`, as C has it on this platform.
fn header() -> String {
    let mut skips = vec![];
    let text = read("fiber_ui.h");
    let kept = text.lines().filter(|line| {
        match line.trim() {
            "#ifdef __APPLE__" => skips.push(!cfg!(target_os = "macos")),
            line if line.starts_with("#if") => skips.push(line.contains("__cplusplus")),
            "#else" => skips.last_mut().map(|skip| *skip = !*skip).unwrap(),
            "#endif" => drop(skips.pop()),
            _ => return !line.starts_with('#') && !skips.contains(&true),
        }
        false
    });
    kept.collect::<Vec<_>>().join(" ")
}

fn rust() -> String {
    let files = fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/src/ffi")).unwrap();
    let files = files.map(|file| format!("src/ffi/{}", file.unwrap().file_name().display()));
    let mac = cfg!(target_os = "macos");
    let others = if mac { "src/ffi/buffers.rs" } else { "src/ffi/layer.rs" };
    let files = files.filter(|file| file != others);
    let buffer = (!mac).then(|| "src/buffer.rs".to_owned());
    files.chain(buffer).map(|file| read(&file).replace('\n', " ")).collect()
}

fn words(text: &str) -> impl DoubleEndedIterator<Item = &str> {
    let parts = text.split(|c: char| !c.is_alphanumeric() && c != '_');
    parts.filter(|word| !word.is_empty())
}

fn between<'a>(text: &'a str, start: &str, end: &str) -> Option<&'a str> {
    text.split_once(start)?.1.split_once(end).map(|(inside, _)| inside)
}

fn c_type(text: &str) -> Type {
    if text.contains("(*") {
        return ("fn".into(), 0);
    }
    let name = words(text).find(|word| !["const", "struct"].contains(word)).unwrap();
    let name = match name {
        "char" => "c_char",
        "int" => "c_int",
        "void" => "c_void",
        "float" => "f32",
        "double" => "f64",
        "uint8_t" => "u8",
        "int32_t" => "i32",
        "uint32_t" => "u32",
        "uint64_t" => "u64",
        "size_t" => "usize",
        "FiberUiRole" => "Role",
        name => name,
    };
    (name.into(), text.matches('*').count())
}

fn rust_type(text: &str) -> Type {
    if text.contains("fn(") {
        return ("fn".into(), 0);
    }
    let pointers = ["&", "*", "Box<"].iter().map(|pointer| text.matches(pointer).count()).sum();
    (words(text).next_back().unwrap_or("c_void").into(), pointers)
}

/// Each function's types, starting with what it returns.
fn c_functions(header: &str) -> BTreeMap<String, Vec<Type>> {
    let calls = header.split(';').filter(|part| part.contains(") ") || part.ends_with(')'));
    let calls = calls.filter_map(|part| {
        let (start, name) = ["fiber_ui_", "fiber_index_", "fiber_draw_"]
            .iter()
            .filter_map(|prefix| part.find(prefix).map(|at| (at, &part[at..])))
            .min()?;
        let (name, taken) = name.split_once('(')?;
        // After the braces and the like of what came before.
        let returned = part[..start].rsplit(['}', '{', '"']).next()?;
        let taken = taken.trim_end().strip_suffix(')')?;
        let taken = taken.split(',').filter(|text| *text != "void").map(c_type);
        Some((name.to_owned(), [c_type(returned)].into_iter().chain(taken).collect()))
    });
    calls.collect()
}

fn rust_functions(rust: &str) -> BTreeMap<String, Vec<Type>> {
    let functions = rust.split("extern \"C\" fn fiber_").skip(1).map(|text| {
        let (signature, _) = text.split_once('{').unwrap();
        let (name, rest) = signature.split_once('(').unwrap();
        let (taken, returned) = rest.rsplit_once("->").unwrap_or((rest, ""));
        let taken = taken.split(',').filter_map(|taken| Some(rust_type(taken.split_once(':')?.1)));
        (format!("fiber_{name}"), [rust_type(returned)].into_iter().chain(taken).collect())
    });
    functions.collect()
}

/// Each struct's fields, in order.
fn c_structs(header: &str) -> BTreeMap<String, Vec<(String, Type)>> {
    let structs = header.split("typedef struct").skip(1).filter_map(|text| {
        let (before, rest) = text.split_once('{')?;
        let (fields, rest) = rest.split_once('}')?;
        let name = words(rest).next().filter(|_| !before.contains(';'))?;
        let fields = fields.split(';').filter(|line| !line.trim().is_empty()).flat_map(|line| {
            let mut declared = line.split(',');
            let first = declared.next().unwrap();
            let (base, pointers) = c_type(first);
            let field = |text| words(text).next_back().unwrap().to_owned();
            let others = declared.map(move |text| (text, text.matches('*').count()));
            let all = [(first, pointers)].into_iter().chain(others);
            all.map(move |(text, pointers)| (field(text), (base.clone(), pointers)))
        });
        Some((name.to_owned(), fields.collect()))
    });
    structs.collect()
}

fn rust_structs(rust: &str) -> BTreeMap<String, Vec<(String, Type)>> {
    let structs = rust.split("#[repr(C)]").skip(1).filter_map(|text| {
        let (name, rest) = text.split_once("struct ")?.1.split_once('{')?;
        let fields = rest.split_once('}')?.0.split(',').filter_map(|field| {
            let (name, kind) = field.split_once(':')?;
            Some((words(name).next_back()?.to_owned(), rust_type(kind)))
        });
        Some((name.trim().to_owned(), fields.collect()))
    });
    structs.collect()
}

/// `FIBER_UI_NEW_TAB` as `NewTab`.
fn camel(name: &str) -> String {
    let capital = |word: &str| word[..1].to_owned() + &word[1..].to_lowercase();
    name.split('_').map(capital).collect()
}

#[test]
fn functions_agree() {
    let (header, rust) = (c_functions(&header()), rust_functions(&rust()));
    assert!(header.len() > 80);
    for (name, types) in &header {
        assert_eq!(Some(types), rust.get(name), "{name}");
    }
    assert!(rust.keys().all(|name| header.contains_key(name)), "one isn't in fiber_ui.h");
}

#[test]
fn structs_agree() {
    let (header, rust) = (c_structs(&header()), rust_structs(&rust()));
    assert!(header.len() > 20);
    for (name, fields) in &header {
        assert_eq!(Some(fields), rust.get(name), "{name}");
    }
}

#[test]
fn enums_agree() {
    let header = header();
    let c_enum = |first: &str, prefix: &str, suffix: &str| -> Vec<String> {
        let is_it = |body: &&str| words(body).next() == Some(first);
        let bodies = header.split("enum").filter_map(|text| between(text, "{", "}"));
        let body = bodies.filter(|body| is_it(body)).next().unwrap_or_else(|| panic!("no {first}"));
        let bare = |name: &str| name.strip_prefix(prefix)?.strip_suffix(suffix).map(camel);
        words(body).map(|name| bare(name).unwrap_or_else(|| panic!("{name}"))).collect()
    };
    let rust_enum = |path: &str, name: &str| -> Vec<String> {
        let source = read(path).replace("#[default]", "");
        let body = between(&source, &format!("enum {name} {{"), "}").unwrap();
        words(body).map(str::to_owned).collect()
    };
    for (first, prefix, suffix, path, name) in [
        ("FIBER_UI_TEXT", "FIBER_UI_", "", "src/ffi/events.rs", "Kind"),
        ("FIBER_UI_NEW_TAB_COMMAND", "FIBER_UI_", "_COMMAND", "src/palette/mod.rs", "Command"),
        ("FIBER_UI_SHOW_NOTHING", "FIBER_UI_SHOW_", "", "src/ui.rs", "Front"),
        ("FIBER_UI_ROLE_TEXT", "FIBER_UI_ROLE_", "", "src/accessibility.rs", "Role"),
        ("FIBER_UI_SAME", "FIBER_UI_", "", "src/ffi/mod.rs", "FiberUiFrame"),
        ("FIBER_UI_GENERAL", "FIBER_UI_", "", "src/prompt/mod.rs", "Topic"),
        ("FIBER_UI_DEFAULT_BUTTON", "FIBER_UI_", "_BUTTON", "src/prompt/mod.rs", "Role"),
        ("FIBER_UI_IN_PROGRESS", "FIBER_UI_", "", "src/tabs/downloads.rs", "Status"),
        ("FIBER_UI_AT_ONCE", "FIBER_UI_", "", "src/peek.rs", "How"),
        ("FIBER_UI_CLOSE_WINDOW", "FIBER_UI_", "", "src/notice.rs", "Again"),
    ] {
        assert_eq!(c_enum(first, prefix, suffix), rust_enum(path, name), "{path}'s {name}");
    }
}
