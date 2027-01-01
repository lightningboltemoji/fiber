//! Drives the UI as Chromium would, and checks what comes out.

mod omnibar;
mod over_page;
mod palette;
mod profiles;
mod tabs;

use std::{
    process::{Command, Stdio},
    time::{Duration, Instant},
};

use fiber_ui::{
    accessibility::Node,
    column::back,
    host::{Drawn, FORMAT, Host},
    sample,
    ui::Front,
};
use rune::{Gpu, Key, Mods, render::Offscreen};

const MAC: bool = cfg!(target_os = "macos");
/// Held for shortcuts, and to move a word at a time.
const CONTROL: Mods = Mods { cmd: true, ctrl: !MAC, ..Mods::NONE };
const WORD: Mods = if MAC { Mods { alt: true, ..Mods::NONE } } else { CONTROL };
const ALT: Mods = Mods { alt: true, ..Mods::NONE };
const SHIFT: Mods = Mods { shift: true, ..Mods::NONE };

struct Checks(usize);

impl Checks {
    fn check(&mut self, what: &str, ok: bool, detail: impl std::fmt::Debug) {
        println!("{} {what}: {detail:?}", if ok { "ok  " } else { "FAIL" });
        self.0 += usize::from(!ok);
    }
}

fn type_text(host: &mut Host, text: &str) {
    for c in text.chars() {
        host.key(Key::Text(c.into()), Mods::NONE);
    }
}

/// What screen readers are told, a line for each thing.
fn told(host: &Host) -> String {
    let nodes = host.accessibility();
    let mut depths: Vec<usize> = vec![];
    let line = |node: &Node| {
        let depth = node.parent.map_or(0, |parent| depths[parent] + 1);
        depths.push(depth);
        let marks =
            [(node.focused, " focused"), (node.selected, " selected"), (node.checked, " on")];
        let marks: String = marks.iter().filter(|(on, _)| *on).map(|(_, mark)| *mark).collect();
        let value =
            if node.value.is_empty() { String::new() } else { format!(" = {}", node.value) };
        format!("{}{:?} {}{value}{marks}\n", "  ".repeat(depth), node.role, node.name)
    };
    nodes.iter().map(line).collect()
}

/// What a screen reader says as this comes to have the keyboard.
fn read(host: &Host) -> String {
    let nodes = host.accessibility();
    nodes.into_iter().find(|node| node.focused).map_or(String::new(), |node| node.name)
}

fn save(host: &mut Host, name: &str) {
    let (width, height) = host.rt.viewport();
    let target =
        Offscreen::with_format(&host.gpu.device, (width * 2.) as u32, (height * 2.) as u32, FORMAT);
    host.update(|_| ());
    host.frame(&target);
    let mut pixels = target.read(&host.gpu.device);
    for (i, pixel) in pixels.chunks_exact_mut(4).enumerate() {
        pixel.swap(0, 2);
        let (x, y) = (i as u32 % target.width, i as u32 / target.width);
        let page = if (x + y) / 90 % 2 == 0 { [120, 90, 200] } else { [250, 200, 150] };
        for c in 0..3 {
            let under = page[c] * (255 - u32::from(pixel[3])) / 255;
            pixel[c] = (u32::from(pixel[c]) + under).min(255) as u8;
        }
        pixel[3] = 255;
    }
    std::fs::create_dir_all("out").unwrap();
    std::fs::write(format!("out/{name}.txt"), told(host)).unwrap();
    let path = format!("out/{name}.png");
    rune::render::write_png(path.as_ref(), target.width, target.height, &pixels).unwrap();
}

/// Draws for `seconds`, or until it stops by itself.
fn run(host: &mut Host, target: &Offscreen, seconds: f64) -> bool {
    let start = Instant::now();
    while start.elapsed().as_secs_f64() < seconds {
        host.tick();
        if host.frame(target) != Drawn::Same {
            host.wait();
        } else if host.next_wake(false).is_none() {
            return true;
        } else {
            std::thread::sleep(Duration::from_millis(4));
        }
    }
    false
}

/// Draws until `is_so`, for a few seconds at most, and returns whether it was.
fn until(host: &mut Host, target: &Offscreen, is_so: impl Fn(&Host) -> bool) -> bool {
    (0..300).any(|_| {
        run(host, target, 0.01);
        is_so(host)
    })
}

fn center(host: &Host, key: &str) -> (f32, f32) {
    let [x, y, w, h] = host.rect(key).unwrap_or_else(|| panic!("no {key}"));
    (x + w / 2., y + h / 2.)
}

fn drag(host: &mut Host, from: (f32, f32), to: (f32, f32)) {
    host.pointer_move(from.0, from.1);
    host.pointer_down(from.0, from.1);
    for i in 1..=8 {
        let t = i as f32 / 8.;
        host.pointer_move(from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t);
    }
}

fn click(host: &mut Host, key: &str) {
    let (x, y) = center(host, key);
    host.pointer_move(x, y);
    host.pointer_down(x, y);
    host.pointer_up(x, y);
}

/// Times typing, and then 60 tabs, at 5120x2880.
fn time(host: &mut Host) {
    host.set_size((2560., 1440.), 2.);
    let target = Offscreen::from_texture(
        Offscreen::with_format(&host.gpu.device, 5120, 2880, FORMAT).into_texture(),
    );
    host.frame(&target);
    host.wait();
    let (mut cpu, mut gpu) = (vec![], vec![]);
    for i in 0..300 {
        let start = Instant::now();
        type_text(host, if i % 30 == 29 { " " } else { "m" });
        if i % 30 == 0 {
            host.key(Key::Command('a'), CONTROL);
        }
        host.frame(&target);
        cpu.push(start.elapsed());
        host.wait();
        gpu.push(start.elapsed());
    }
    for (what, times) in [("cpu", &mut cpu), ("cpu + gpu", &mut gpu)] {
        times.sort();
        println!("5120x2880 key + frame, {what}: median {:?}, p99 {:?}", times[150], times[297]);
    }
    host.update(|ui| {
        ui.omnibar.open = false;
        sample::tabs(ui, 60);
        ui.tabs.set_open(true);
    });
    run(host, &target, 0.5);
    let (mut cpu, mut gpu) = (vec![], vec![]);
    for i in 0..200 {
        let start = Instant::now();
        host.key(if i / 40 % 2 == 0 { Key::Up } else { Key::Down }, Mods::NONE);
        host.frame(&target);
        cpu.push(start.elapsed());
        host.wait();
        gpu.push(start.elapsed());
    }
    for (what, times) in [("cpu", &mut cpu), ("cpu + gpu", &mut gpu)] {
        times.sort();
        println!("5120x2880 60 tabs, {what}: median {:?}, p99 {:?}", times[100], times[197]);
    }
}

/// Goes down and up the tabs, as fast as a held key repeats, on a display of 120 Hz. What it says is
/// of each frame, which has 8.3 ms.
fn time_arrows(host: &mut Host, size: (u32, u32), tabs: usize) {
    const FRAME: Duration = Duration::from_micros(8333);
    be_urgent();
    host.set_size((size.0 as f32, size.1 as f32), 2.);
    let target = Offscreen::from_texture(
        Offscreen::with_format(&host.gpu.device, size.0 * 2, size.1 * 2, FORMAT).into_texture(),
    );
    host.update(|ui| {
        ui.show(Front::Nothing);
        sample::tabs(ui, tabs);
        ui.tabs.tabs.iter_mut().for_each(|tab| tab.loading = false);
        ui.show(Front::Tabs);
    });
    let narrow = Offscreen::with_format(&host.gpu.device, 880, size.1 * 2, FORMAT);
    let (mut main, mut all, mut draws) = (vec![], vec![], 0);
    for i in 0..360 {
        let start = Instant::now();
        if i % 4 == 0 {
            host.key(if i / 160 % 2 == 0 { Key::Down } else { Key::Up }, Mods::NONE);
        }
        host.prepare();
        let target = if host.drawn_width() < size.0 as f32 { &narrow } else { &target };
        draws += usize::from(host.frame(target) == Drawn::Drew);
        std::hint::black_box(back::sheets(&host.rt.state.back));
        main.push(start.elapsed());
        host.wait();
        all.push(start.elapsed());
        std::thread::sleep(FRAME.saturating_sub(start.elapsed()));
    }
    let late = all.iter().filter(|time| **time > FRAME).count();
    println!("{}x{} points, {tabs} tabs:", size.0, size.1);
    for (what, times) in [("cpu", &mut main), ("cpu + gpu", &mut all)] {
        times.sort();
        if let Some(last) = times.last() {
            let at = |share: usize| times[times.len() * share / 100];
            println!(
                "  {what}: median {:?}, p90 {:?}, p99 {:?}, most {last:?}",
                at(50),
                at(90),
                at(99)
            );
        }
    }
    println!("  {late} of {} frames late, and {draws} drawn", all.len());
}

/// As the browser's own thread is, or it's timed at the pace of background work.
fn be_urgent() {
    #[cfg(target_os = "macos")]
    {
        const USER_INTERACTIVE: u32 = 0x21;
        unsafe extern "C" {
            fn pthread_set_qos_class_self_np(class: u32, priority: i32) -> i32;
        }
        unsafe { pthread_set_qos_class_self_np(USER_INTERACTIVE, 0) };
    }
}

fn open_gpu() -> Gpu {
    Gpu::try_new(Gpu::instance(), None).expect("a GPU")
}

fn check_lost_gpu(host: &mut Host, target: &Offscreen, checks: &mut Checks) {
    host.update(|ui| {
        sample::tabs(ui, 9);
        // Which would spin on.
        ui.tabs.tabs.iter_mut().for_each(|tab| tab.loading = false);
        ui.show(Front::Tabs);
    });
    run(host, target, 1.);
    let draw = |host: &mut Host| {
        let target = Offscreen::with_format(&host.gpu.device, target.width, target.height, FORMAT);
        host.update(|_| ());
        host.frame(&target);
        target.read(&host.gpu.device)
    };
    let before = draw(host);
    host.gpu.device.destroy();
    host.update(|_| ());
    host.frame(target);
    let lost = (0..100).any(|_| {
        host.wait();
        std::thread::sleep(Duration::from_millis(10));
        host.has_lost_gpu()
    });
    checks.check("it notices that the GPU is gone", lost, ());
    host.set_gpu(open_gpu());
    let after = draw(host);
    let differ = before.iter().zip(&after).filter(|(a, b)| a.abs_diff(**b) > 2).count();
    checks.check("and draws the same with another", !host.has_lost_gpu() && differ == 0, differ);
}

type Part = fn(&mut Host, &Offscreen, &mut Checks);
const PARTS: [(&str, Part); 33] = [
    ("omnibar", omnibar::check_omnibar),
    ("tabs", tabs::check_tabs),
    ("long-list", tabs::check_long_list),
    ("back", tabs::check_back),
    ("sidebar", tabs::check_sidebar),
    ("pins", tabs::check_pins),
    ("held", tabs::check_held),
    ("quiet", tabs::check_quiet),
    ("menus", tabs::check_menus),
    ("shelves", tabs::check_shelves),
    ("naming", tabs::check_naming),
    ("split", tabs::check_split),
    ("split-cards", tabs::check_split_cards),
    ("no-card", tabs::check_no_card),
    ("sizes", tabs::check_sizes),
    ("page", over_page::check_page),
    ("downloads", tabs::check_downloads),
    ("address-bar", over_page::check_address_bar),
    ("prompts", over_page::check_prompts),
    ("find", over_page::check_find),
    ("page-menu", over_page::check_page_menu),
    ("notices", over_page::check_notices),
    ("edge", over_page::check_edge),
    ("column", over_page::check_column),
    ("omnibar-on-page", over_page::check_omnibar_on_page),
    ("stand-ins", over_page::check_stand_ins),
    ("extensions", tabs::check_extensions),
    ("peek", over_page::check_peek),
    ("profiles", profiles::check_profiles),
    ("palette", palette::check_palette),
    ("passthrough", over_page::check_passthrough),
    ("bubbles", over_page::check_bubbles),
    ("lost-gpu", check_lost_gpu),
];

fn new_host() -> Host {
    if let Ok(name) = std::env::var("GPU") {
        rune::set_gpu_adapter_selector(move |gpus| {
            gpus.iter().position(|g| g.name.contains(&name))
        });
    }
    Host::new(open_gpu(), (1280., 800.), 2.)
}

/// Runs the part named, or else all of them at once, each in a process of its own, and then the
/// timings alone.
fn main() {
    let name = std::env::args().nth(1);
    if name.as_deref() == Some("arrows") {
        let mut host = new_host();
        println!("{}", host.gpu.adapter.get_info().name);
        for tabs in [10, 60, 300] {
            time_arrows(&mut host, (2560, 1415), tabs);
        }
        return;
    }
    let Some((_, part)) = PARTS.iter().find(|(part, _)| Some(*part) == name.as_deref()) else {
        let start = |(part, _): (&'static str, Part)| {
            let mut command = Command::new(std::env::current_exe().unwrap());
            (part, command.arg(part).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap())
        };
        let mut failed = false;
        for (part, process) in PARTS.map(start) {
            let output: std::process::Output = process.wait_with_output().unwrap();
            println!("{part}\n{}", String::from_utf8_lossy(&output.stdout));
            if !output.status.success() {
                println!("{}", String::from_utf8_lossy(&output.stderr));
                failed = true;
            }
        }
        let mut host = new_host();
        println!("{}", host.gpu.adapter.get_info().name);
        time(&mut host);
        println!("{}", if failed { "FAILED" } else { "all passed" });
        std::process::exit(failed.into());
    };
    let (mut host, mut checks) = (new_host(), Checks(0));
    let target = Offscreen::with_format(&host.gpu.device, 2560, 1600, FORMAT);
    part(&mut host, &target, &mut checks);
    std::process::exit(i32::from(checks.0 > 0));
}
