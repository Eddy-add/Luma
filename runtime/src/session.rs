//! Luma host. The thread owning the Windows compositor is never polled for frames.
use crate::recovery::{self, Instance};
use luma_panels::{call, install, Call, Desktop, Run};
use smooth_core::config::{Config, Lang};
use smooth_platform::{taskbar, util};
use std::time::{Duration, Instant};
use windows::core::{w, Error, Result};
use windows::Win32::Foundation::{E_FAIL, E_INVALIDARG};
use windows::Win32::System::{Console::*, LibraryLoader::*, Ole::*, WinRT::*};
use windows::Win32::UI::{HiDpi::*, WindowsAndMessaging::*};

const USAGE: &str = "Luma  •  Windows 11 x64
  Luma.exe              Открыть панель или настройки запущенной копии
  Luma.exe --try        Рядом с панелью Windows, без перехвата клавиш
  Luma.exe --quit       Закрыть Luma
  Luma.exe --restore    Закрыть Luma и восстановить панель Windows
  Luma.exe --install    Установить для текущего пользователя
  Luma.exe --uninstall  Удалить установленную копию
  Luma.exe --version    Показать версию
  Luma.exe --check      Проверить локализацию и настройки без запуска панели
  Luma.exe --check-layout  Проверить размещение панелей через DirectWrite
  Luma.exe --render home out.png [light] [en|pl]";

fn fail(text: &str) -> Error {
    Error::new(E_FAIL, text)
}

pub fn main() {
    // Limit future dynamic imports to system DLLs. No dependency is loaded from the working directory.
    unsafe {
        let _ = SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32);
    }
    let argv: Vec<String> = std::env::args_os().skip(1).map(|p| p.to_string_lossy().into_owned()).collect();
    let option = argv.first().map_or("", String::as_str);
    let console = matches!(option, "--check-layout" | "--check" | "--version" | "--help" | "--render" | "/?" | "-h");
    if console {
        unsafe {
            let _ = AttachConsole(ATTACH_PARENT_PROCESS);
        }
    }
    if let Err(e) = dispatch(option, argv.get(1..).unwrap_or_default()) {
        if console || matches!(option, "--recovery" | "--strip" | "--luma-statusline") {
            eprintln!("{e}");
        } else {
            install::failed(&e);
        }
        std::process::exit(1);
    }
}

fn dispatch(mode: &str, args: &[String]) -> Result<()> {
    if matches!(mode, "--version" | "--help" | "/?" | "-h" | "--check") {
        match mode {
            "--version" => println!("Luma {}", env!("CARGO_PKG_VERSION")),
            "--check" => {
                let d = Config::default();
                smooth_core::i18n::set_language(Lang::Ru);
                if d.bar.order.contains(&smooth_core::config::Island::Ai)
                    || !d.look.liquid
                    || d.feeds.clipboard_images
                    || d.feeds.clipboard
                    || d.ai.codex
                    || d.ai.t3
                    || d.home.notifications
                    || smooth_core::i18n::tr("Start") != "Пуск"
                    || smooth_core::quickadd::duration("1 ч 30 мин") != Some(5400)
                {
                    return Err(fail("Ошибка проверки Luma"));
                }
                let policy = if cfg!(feature = "manual-https") { "manual-only" } else { "disabled" };
                println!("Luma {} | OK | ru | HTTPS={policy}", env!("CARGO_PKG_VERSION"));
            }
            _ => println!("{USAGE}"),
        }
        return Ok(());
    }
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    smooth_core::i18n::set_language(Lang::Ru);
    match mode {
        "--recovery" => recovery::monitor(args.first().and_then(|v| v.parse().ok()).unwrap_or_default()),
        taskbar::PLACE => {
            taskbar::place(args);
            Ok(())
        }
        "--luma-statusline" => {
            install::claude_line();
            Ok(())
        }
        "--install" => install::install(),
        "--uninstall" => install::uninstall(),
        "--render" => luma_panels::render::run(args),
        "--check-layout" => {
            let n = luma_panels::render::check_layout()?;
            println!("Luma | DirectWrite | {n} checks | OK");
            Ok(())
        }
        "--quit" | "--restore" => {
            if call(Call::Quit).is_some_and(|pid| !recovery::wait_exit(pid)) && mode == "--quit" {
                return Err(fail("Панель не ответила за шесть секунд"));
            }
            if mode == "--restore" {
                taskbar::restore();
            }
            Ok(())
        }
        "" | "--try" if args.is_empty() => start(mode == "--try"),
        _ => Err(Error::new(E_INVALIDARG, USAGE)),
    }
}

struct Restore(bool);
impl Drop for Restore {
    fn drop(&mut self) {
        if self.0 {
            taskbar::give_back(Duration::from_secs(2));
        }
    }
}

fn start(mut trial: bool) -> Result<()> {
    let Some(instance) = Instance::acquire()? else {
        for _ in 0..20 {
            if call(Call::Show).is_some() {
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(75));
        }
        return Err(fail("Другой экземпляр Luma занят"));
    };
    let folder = util::data_dir();
    std::fs::create_dir_all(&folder).map_err(|_| fail("Не удалось открыть папку данных Luma"))?;
    if !trial {
        taskbar::give_back(Duration::from_secs(2));
        if !instance.protected() {
            trial = true;
            unsafe {
                MessageBoxW(None, w!("Не удалось запустить восстановление. Luma откроется рядом с панелью Windows без перехвата клавиш."), w!("Luma"), MB_ICONWARNING);
            }
        }
    }
    let _restore = Restore(!trial);
    // Keep diagnostics free from window titles, clipboard data and the contents of panics.
    std::panic::set_hook(Box::new(|info| {
        let line = info.location().map_or(0, |p| p.line());
        let _ = smooth_core::store::write_atomic(&util::data_dir().join("crash.txt"), format!("Luma {}\nline {line}\n", env!("CARGO_PKG_VERSION")).as_bytes());
    }));
    let screens = std::env::var("LUMA_SCREEN").unwrap_or_default().split(',').filter_map(|s| s.trim().parse::<u32>().ok()).filter_map(|n| 1u32.checked_shl(n)).fold(0, |mask, b| mask | b);
    let run = Run { trial, hands_off: std::env::var_os("LUMA_TEST").is_some(), screens };
    std::panic::catch_unwind(|| host(run)).unwrap_or_else(|_| Err(fail("Ошибка панели. Выполнено восстановление Windows.")))
}

fn host(run: Run) -> Result<()> {
    let _dispatcher = unsafe {
        RoInitialize(RO_INIT_SINGLETHREADED)?;
        OleInitialize(None)?;
        CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA })?
    };
    let mut desktop = Desktop::new(run)?;
    desktop.mount()?;
    let result = pump(&mut desktop);
    desktop.unmount();
    result
}

fn pump(desktop: &mut Desktop) -> Result<()> {
    let hwnd = util::hwnd(desktop.link_host());
    let mut message = MSG::default();
    let mut backlog = false;
    while !desktop.closing() {
        let deadline = desktop.commit();
        let now = Instant::now();
        if !backlog && !deadline.is_some_and(|d| d <= now) {
            let armed = if let Some(d) = deadline {
                let ms = (d.duration_since(now).as_millis() + 1).min(u32::MAX as u128) as u32;
                let id = unsafe { SetTimer(Some(hwnd), 1, ms, None) };
                if id == 0 {
                    return Err(Error::from_thread());
                }
                Some(id)
            } else {
                None
            };
            let read = unsafe { GetMessageW(&mut message, None, 0, 0) }.0;
            if let Some(id) = armed {
                unsafe {
                    let _ = KillTimer(Some(hwnd), id);
                }
            }
            match read {
                0 => return Ok(()),
                -1 => return Err(Error::from_thread()),
                _ => dispatch_message(&message),
            }
        }
        // Bound each pass so sustained mouse traffic cannot starve pending work or rendering.
        let mut count = 0;
        while count < 128 && unsafe { PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() } {
            if message.message == WM_QUIT {
                return Ok(());
            }
            dispatch_message(&message);
            count += 1;
        }
        backlog = desktop.process_events(128) || count == 128;
    }
    Ok(())
}
fn dispatch_message(m: &MSG) {
    unsafe {
        let _ = TranslateMessage(m);
        DispatchMessageW(m);
    }
}
