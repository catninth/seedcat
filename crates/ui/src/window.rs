use std::cell::RefCell;
use std::ffi::c_void;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use accesskit::{ActionHandler, ActionRequest, ActivationHandler, TreeUpdate};
use accesskit_windows::{Adapter, QueuedEvents};
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Direct2D::Common::D2D_SIZE_U;
use windows::Win32::Graphics::Direct2D::{D2D1_HWND_RENDER_TARGET_PROPERTIES, D2D1_RENDER_TARGET_PROPERTIES, ID2D1HwndRenderTarget};
use windows::Win32::Graphics::Dwm::{DWMWA_CAPTION_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute};
use windows::Win32::Graphics::Gdi::{BeginPaint, EndPaint, GetMonitorInfoW, InvalidateRect, MONITOR_DEFAULTTOPRIMARY, MONITORINFO, MonitorFromPoint, PAINTSTRUCT, ScreenToClient};
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::HiDpi::{AdjustWindowRectExForDpi, GetDpiForWindow, GetSystemMetricsForDpi};
use windows::Win32::UI::Input::Ime::{CFS_POINT, COMPOSITIONFORM, ImmGetContext, ImmReleaseContext, ImmSetCompositionWindow};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent, VIRTUAL_KEY, VK_APPS, VK_BACK, VK_CONTROL, VK_DELETE, VK_DOWN, VK_END, VK_ESCAPE, VK_F10, VK_HOME, VK_INSERT,
    VK_LEFT, VK_MENU, VK_NEXT, VK_PRIOR, VK_RETURN, VK_RIGHT, VK_SHIFT, VK_SPACE, VK_TAB, VK_UP,
};
use windows::Win32::UI::Shell::{
    DragAcceptFiles, DragFinish, DragQueryFileW, HDROP, NIF_ICON, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW, Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PCWSTR, Result, w};

use crate::context::{Context, WindowCommand};
use crate::geometry::{Point, Size};
use crate::input::{Key, KeyCode};
use crate::node::{Cursor, MouseButton, Node, Press};
use crate::painter::{Canvas, Graphics};
use crate::theme::{Theme, Tint};
use crate::ui::{FieldCommand, Frame, Ui};

const TASKS_WAITING: u32 = WM_APP + 1;
const TRAY_EVENT: u32 = WM_APP + 2;
const TIMER: usize = 1;
const TIMER_STEP: u32 = 530;
const APP_ICON: PCWSTR = PCWSTR(std::ptr::without_provenance(1));
const WHEEL_STEP: f32 = 100.0;
const RECEIVER_WAIT: Duration = Duration::from_millis(100);
const RECEIVER_TRIES: u32 = 100;
const FIELD_MENU: [(FieldCommand, &str); 4] =
    [(FieldCommand::Cut, "Kivágás"), (FieldCommand::Copy, "Másolás"), (FieldCommand::Paste, "Beillesztés"), (FieldCommand::SelectAll, "Az összes kijelölése")];

pub trait Delegate: Sized + 'static {
    fn view(&self, frame: &Frame) -> Node<Self>;
    fn theme(&self, system_is_dark: bool) -> Theme;
    fn close(&mut self, context: &mut Context);
    fn tray(&mut self, context: &mut Context, choice: usize);
    fn dropped(&mut self, context: &mut Context, files: Vec<PathBuf>);
    fn received(&mut self, context: &mut Context, text: String);
    fn session_ends(&mut self);
}

pub struct Options {
    pub title: &'static str,
    pub class: String,
    pub size: Size,
    pub smallest: Size,
    pub shown: bool,
    pub tray_menu: &'static [&'static str],
}

type Task<S> = Box<dyn FnOnce(&mut S, &mut Context) + Send>;

struct Mailbox<S> {
    tasks: Mutex<Vec<Task<S>>>,
    requests: Mutex<Vec<ActionRequest>>,
    window: AtomicIsize,
}

pub struct Sender<S>(Arc<Mailbox<S>>);

impl<S> Clone for Sender<S> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

impl<S> Default for Sender<S> {
    fn default() -> Self {
        Self(Arc::new(Mailbox { tasks: Mutex::default(), requests: Mutex::default(), window: AtomicIsize::new(0) }))
    }
}

impl<S> Sender<S> {
    pub fn send(&self, task: impl FnOnce(&mut S, &mut Context) + Send + 'static) {
        self.0.tasks.lock().unwrap_or_else(PoisonError::into_inner).push(Box::new(task));
        self.wake();
    }

    fn wake(&self) {
        if let Some(window) = self.window() {
            let _ = unsafe { PostMessageW(Some(window), TASKS_WAITING, WPARAM(0), LPARAM(0)) };
        }
    }

    pub fn window(&self) -> Option<HWND> {
        let window = self.0.window.load(Ordering::Acquire);
        (window != 0).then_some(HWND(window as *mut c_void))
    }
}

struct Requests<S>(Sender<S>);

impl<S> ActionHandler for Requests<S> {
    fn do_action(&mut self, request: ActionRequest) {
        self.0.0.requests.lock().unwrap_or_else(PoisonError::into_inner).push(request);
        self.0.wake();
    }
}

struct FirstTree(Option<TreeUpdate>);

impl ActivationHandler for FirstTree {
    fn request_initial_tree(&mut self) -> Option<TreeUpdate> {
        self.0.take()
    }
}

struct Window<S: Delegate> {
    handle: HWND,
    title: &'static str,
    ui: Ui<S>,
    state: S,
    target: Option<ID2D1HwndRenderTarget>,
    theme: Theme,
    scale: f32,
    tracked: bool,
    swallows: bool,
    surrogate: Option<u16>,
}

struct Shell<S: Delegate> {
    window: RefCell<Window<S>>,
    adapter: RefCell<Adapter>,
    sender: Sender<S>,
    options: Options,
    smallest: Size,
    taskbar_created: u32,
}

pub fn deliver(class: &str, text: &str) -> bool {
    let class = HSTRING::from(class);
    for _ in 0..RECEIVER_TRIES {
        if let Ok(window) = unsafe { FindWindowW(&class, None) } {
            let data = COPYDATASTRUCT { dwData: 1, cbData: text.len() as u32, lpData: text.as_ptr().cast_mut().cast() };
            unsafe {
                let mut process = 0;
                GetWindowThreadProcessId(window, Some(&mut process));
                let _ = AllowSetForegroundWindow(process);
                SendMessageW(window, WM_COPYDATA, None, Some(LPARAM(&raw const data as isize)));
            }
            return true;
        }
        std::thread::sleep(RECEIVER_WAIT);
    }
    false
}

fn system_is_dark() -> bool {
    let (mut light, mut size) = (1_u32, 4);
    let path = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");
    let _ = unsafe { RegGetValueW(HKEY_CURRENT_USER, path, w!("AppsUseLightTheme"), RRF_RT_REG_DWORD, None, Some((&raw mut light).cast()), Some(&mut size)) };
    light == 0
}

fn is_down(key: VIRTUAL_KEY) -> bool {
    unsafe { GetKeyState(key.0.into()) < 0 }
}

fn key(code: u16) -> Option<Key> {
    let code = match VIRTUAL_KEY(code) {
        VK_UP => KeyCode::Up,
        VK_DOWN => KeyCode::Down,
        VK_LEFT => KeyCode::Left,
        VK_RIGHT => KeyCode::Right,
        VK_HOME => KeyCode::Home,
        VK_END => KeyCode::End,
        VK_PRIOR => KeyCode::PageUp,
        VK_NEXT => KeyCode::PageDown,
        VK_RETURN => KeyCode::Enter,
        VK_SPACE => KeyCode::Space,
        VK_ESCAPE => KeyCode::Escape,
        VK_TAB => KeyCode::Tab,
        VK_DELETE => KeyCode::Delete,
        VK_BACK => KeyCode::Backspace,
        VK_INSERT => KeyCode::Insert,
        VK_APPS => KeyCode::Menu,
        VK_F10 => KeyCode::F10,
        VIRTUAL_KEY(letter @ 0x41..=0x5a) => KeyCode::Letter(letter as u8 as char),
        _ => return None,
    };
    Some(Key { code, shift: is_down(VK_SHIFT), control: is_down(VK_CONTROL), alt: is_down(VK_MENU) })
}

pub fn run<S: Delegate>(options: Options, sender: Sender<S>, state: S) -> Result<()> {
    unsafe {
        let instance: HINSTANCE = GetModuleHandleW(None)?.into();
        let class = HSTRING::from(&options.class);
        let icon = LoadIconW(Some(instance), APP_ICON).unwrap_or_default();
        let description = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            style: CS_DBLCLKS,
            lpfnWndProc: Some(procedure::<S>),
            hInstance: instance,
            hIcon: icon,
            lpszClassName: PCWSTR(class.as_ptr()),
            ..Default::default()
        };
        if RegisterClassExW(&description) == 0 {
            return Err(windows::core::Error::from_thread());
        }
        let title = HSTRING::from(options.title);
        let handle = CreateWindowExW(WINDOW_EX_STYLE::default(), &class, &title, WS_OVERLAPPEDWINDOW, CW_USEDEFAULT, CW_USEDEFAULT, 800, 600, None, None, Some(instance), None)?;
        let scale = GetDpiForWindow(handle) as f32 / 96.0;
        center(handle, options.size, scale)?;
        let graphics = Rc::new(Graphics::new()?);
        let mut ui = Ui::new(graphics, client_size(handle, scale), S::view);
        if !options.shown {
            ui.sleep();
        }
        let theme = state.theme(system_is_dark());
        ui.darken(&state, theme.dark);
        ui.rebuild(&state);
        let window = Window { handle, title: options.title, ui, state, target: None, theme, scale, tracked: false, swallows: false, surrogate: None };
        window.color_caption();
        let adapter = Adapter::new(accesskit_windows::HWND(handle.0), false, Requests(sender.clone()));
        let shell = Box::new(Shell {
            window: RefCell::new(window),
            adapter: RefCell::new(adapter),
            sender: sender.clone(),
            smallest: frame_size(options.smallest, scale),
            taskbar_created: RegisterWindowMessageW(w!("TaskbarCreated")),
            options,
        });
        SetWindowLongPtrW(handle, GWLP_USERDATA, &raw const *shell as isize);
        DragAcceptFiles(handle, true);
        shell.add_tray_icon();
        SetTimer(Some(handle), TIMER, TIMER_STEP, None);
        sender.0.window.store(handle.0 as isize, Ordering::Release);
        sender.wake();
        if shell.options.shown {
            let _ = ShowWindow(handle, SW_SHOW);
        }
        let mut message = MSG::default();
        while GetMessageW(&mut message, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
        sender.0.window.store(0, Ordering::Release);
        Ok(())
    }
}

unsafe fn center(handle: HWND, size: Size, scale: f32) -> Result<()> {
    unsafe {
        let mut monitor = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY), &mut monitor);
        let work = monitor.rcWork;
        let outer = frame_size(size, scale);
        let (width, height) = ((outer.width as i32).min(work.right - work.left), (outer.height as i32).min(work.bottom - work.top));
        let (x, y) = (work.left + (work.right - work.left - width) / 2, work.top + (work.bottom - work.top - height) / 2);
        SetWindowPos(handle, None, x, y, width, height, SWP_NOZORDER | SWP_NOACTIVATE)
    }
}

fn frame_size(size: Size, scale: f32) -> Size {
    let mut rect = RECT { left: 0, top: 0, right: (size.width * scale) as i32, bottom: (size.height * scale) as i32 };
    let _ = unsafe { AdjustWindowRectExForDpi(&mut rect, WS_OVERLAPPEDWINDOW, false, WINDOW_EX_STYLE::default(), (scale * 96.0) as u32) };
    Size { width: (rect.right - rect.left) as f32, height: (rect.bottom - rect.top) as f32 }
}

fn client_pixels(handle: HWND) -> D2D_SIZE_U {
    let mut rect = RECT::default();
    let _ = unsafe { GetClientRect(handle, &mut rect) };
    D2D_SIZE_U { width: rect.right.max(1) as u32, height: rect.bottom.max(1) as u32 }
}

fn client_size(handle: HWND, scale: f32) -> Size {
    let pixels = client_pixels(handle);
    Size { width: pixels.width as f32 / scale, height: pixels.height as f32 / scale }
}

impl<S: Delegate> Window<S> {
    fn color_caption(&self) {
        let dark = i32::from(self.theme.dark);
        let color = self.theme.color(Tint::Background);
        let part = |value: f32, shift: u32| ((value * 255.0).round() as u32) << shift;
        let caption = COLORREF(part(color.red, 0) | part(color.green, 8) | part(color.blue, 16));
        unsafe {
            let _ = DwmSetWindowAttribute(self.handle, DWMWA_USE_IMMERSIVE_DARK_MODE, (&raw const dark).cast(), 4);
            let _ = DwmSetWindowAttribute(self.handle, DWMWA_CAPTION_COLOR, (&raw const caption).cast(), 4);
        }
    }

    fn redraw(&self) {
        let _ = unsafe { InvalidateRect(Some(self.handle), None, false) };
    }

    fn follow_theme(&mut self) {
        let theme = self.state.theme(system_is_dark());
        if theme != self.theme {
            self.theme = theme;
            self.color_caption();
            self.ui.darken(&self.state, theme.dark);
        }
    }

    fn paint(&mut self) {
        let mut paint = PAINTSTRUCT::default();
        unsafe {
            BeginPaint(self.handle, &mut paint);
            if self.draw().is_err() {
                self.target = None;
                self.redraw();
            }
            let _ = EndPaint(self.handle, &paint);
        }
    }

    unsafe fn draw(&mut self) -> Result<()> {
        unsafe {
            let target = match &self.target {
                Some(target) => target.clone(),
                None => {
                    let dpi = self.scale * 96.0;
                    let properties = D2D1_RENDER_TARGET_PROPERTIES { dpiX: dpi, dpiY: dpi, ..Default::default() };
                    let place = D2D1_HWND_RENDER_TARGET_PROPERTIES { hwnd: self.handle, pixelSize: client_pixels(self.handle), ..Default::default() };
                    self.target.insert(self.ui.graphics.factory.CreateHwndRenderTarget(&properties, &place)?).clone()
                }
            };
            let canvas = Canvas::new(&self.ui.graphics, &target, self.theme)?;
            target.BeginDraw();
            canvas.clear(Tint::Surface);
            self.ui.paint(&canvas);
            target.EndDraw(None, None)
        }
    }

    fn point(&self, position: LPARAM) -> Point {
        Point { x: f32::from(position.0 as i16) / self.scale, y: f32::from((position.0 >> 16) as i16) / self.scale }
    }

    fn press(&mut self, button: MouseButton, position: LPARAM, double: bool) {
        let press = Press { button, shift: is_down(VK_SHIFT), control: is_down(VK_CONTROL) };
        let point = self.point(position);
        self.ui.press(&mut self.state, point, press, double);
        if self.ui.is_held() {
            unsafe { SetCapture(self.handle) };
        }
    }

    fn moved(&mut self, point: Option<Point>) {
        if point.is_some() && !self.tracked {
            let mut track = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: self.handle, dwHoverTime: 0 };
            self.tracked = unsafe { TrackMouseEvent(&mut track) }.is_ok();
        }
        if self.ui.pointer(&mut self.state, point) {
            self.redraw();
        }
    }

    fn turned(&mut self, amount: WPARAM, position: LPARAM, sideways: bool) {
        let mut point = POINT { x: i32::from(position.0 as i16), y: i32::from((position.0 >> 16) as i16) };
        let _ = unsafe { ScreenToClient(self.handle, &mut point) };
        let step = f32::from((amount.0 >> 16) as i16) / WHEEL_DELTA as f32 * WHEEL_STEP;
        let (x, y) = if sideways { (step, 0.0) } else if is_down(VK_SHIFT) { (-step, 0.0) } else { (0.0, -step) };
        self.ui.wheel(&self.state, Point { x: point.x as f32 / self.scale, y: point.y as f32 / self.scale }, x, y);
    }

    fn pressed(&mut self, code: u16) -> bool {
        let Some(key) = key(code) else {
            self.swallows = false;
            return false;
        };
        let before = self.ui.focus;
        let handled = self.ui.key(&mut self.state, &key);
        self.swallows = handled && self.ui.focus != before;
        handled
    }

    fn typed(&mut self, unit: u16) {
        let units: Vec<u16> = self.surrogate.take().into_iter().chain([unit]).collect();
        if (0xd800..0xdc00).contains(&unit) {
            self.surrogate = Some(unit);
            return;
        }
        if let Some(Ok(letter)) = char::decode_utf16(units).next()
            && !self.swallows
        {
            self.ui.character(&mut self.state, letter);
        }
    }

    fn resized(&mut self) {
        if let Some(target) = &self.target
            && unsafe { target.Resize(&client_pixels(self.handle)) }.is_err()
        {
            self.target = None;
        }
        self.ui.resize(&self.state, client_size(self.handle, self.scale));
    }

    fn place_composition(&self) {
        let Some(caret) = self.ui.caret() else { return };
        unsafe {
            let context = ImmGetContext(self.handle);
            let position = POINT { x: (caret.x * self.scale) as i32, y: (caret.y * self.scale) as i32 };
            let _ = ImmSetCompositionWindow(context, &COMPOSITIONFORM { dwStyle: CFS_POINT, ptCurrentPos: position, ..Default::default() });
            let _ = ImmReleaseContext(self.handle, context);
        }
    }
}

unsafe fn dropped_files(drop: HDROP) -> Vec<PathBuf> {
    unsafe {
        let count = DragQueryFileW(drop, u32::MAX, None);
        let files = (0..count).map(|index| {
            let mut path = vec![0; DragQueryFileW(drop, index, None) as usize + 1];
            let length = DragQueryFileW(drop, index, Some(&mut path)) as usize;
            PathBuf::from(String::from_utf16_lossy(&path[..length]))
        });
        let files = files.collect();
        DragFinish(drop);
        files
    }
}

impl<S: Delegate> Shell<S> {
    fn with<R>(&self, action: impl FnOnce(&mut Window<S>) -> R) -> Option<R> {
        let result = action(&mut *self.window.try_borrow_mut().ok()?);
        self.settle();
        Some(result)
    }

    fn change<R>(&self, action: impl FnOnce(&mut Window<S>) -> R) -> Option<R> {
        let result = self.with(|window| {
            let result = action(window);
            window.follow_theme();
            window.redraw();
            result
        });
        self.describe();
        result
    }

    fn describe(&self) {
        let events: Option<QueuedEvents> = {
            let Ok(window) = self.window.try_borrow() else { return };
            let Ok(mut adapter) = self.adapter.try_borrow_mut() else { return };
            adapter.update_if_active(|| window.ui.access_tree(window.title, window.scale))
        };
        if let Some(events) = events {
            events.raise();
        }
    }

    fn settle(&self) {
        let (handle, commands) = {
            let Ok(mut window) = self.window.try_borrow_mut() else { return };
            (window.handle, std::mem::take(&mut window.ui.commands))
        };
        for command in commands {
            unsafe {
                match command {
                    WindowCommand::Show => {
                        let _ = ShowWindow(handle, if IsIconic(handle).as_bool() { SW_RESTORE } else { SW_SHOW });
                        let _ = SetForegroundWindow(handle);
                    }
                    WindowCommand::Hide => {
                        let _ = ShowWindow(handle, SW_HIDE);
                    }
                    WindowCommand::Close => {
                        let _ = DestroyWindow(handle);
                    }
                    WindowCommand::FieldMenu => self.show_field_menu(handle),
                }
            }
        }
    }

    unsafe fn choose(&self, handle: HWND, entries: &[(usize, &str, bool)]) -> Option<usize> {
        unsafe {
            let menu = CreatePopupMenu().ok()?;
            for (id, label, enabled) in entries {
                let kind = if label.is_empty() { MF_SEPARATOR } else if *enabled { MF_STRING } else { MF_STRING | MF_GRAYED };
                let _ = AppendMenuW(menu, kind, id + 1, &HSTRING::from(*label));
            }
            let mut point = POINT::default();
            let _ = GetCursorPos(&mut point);
            let _ = SetForegroundWindow(handle);
            let choice = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON, point.x, point.y, None, handle, None);
            let _ = DestroyMenu(menu);
            (choice.0 as usize).checked_sub(1)
        }
    }

    unsafe fn show_field_menu(&self, handle: HWND) {
        let Some(Some(changeable)) = self.window.try_borrow().ok().map(|window| window.ui.can_change_field()) else { return };
        let entries: Vec<_> =
            FIELD_MENU.iter().enumerate().map(|(index, (command, label))| (index, *label, changeable || matches!(command, FieldCommand::Copy | FieldCommand::SelectAll))).collect();
        if let Some(choice) = unsafe { self.choose(handle, &entries) } {
            self.change(|window| window.ui.command(&mut window.state, FIELD_MENU[choice].0));
        }
    }

    fn tray_event(&self, handle: HWND, event: u32) {
        let choice = match event {
            WM_LBUTTONUP => Some(0),
            WM_RBUTTONUP => {
                let entries: Vec<_> = self.options.tray_menu.iter().enumerate().map(|(index, label)| (index, *label, true)).collect();
                unsafe { self.choose(handle, &entries) }
            }
            _ => None,
        };
        if let Some(choice) = choice {
            self.act(|state, context| state.tray(context, choice));
        }
    }

    fn tray_icon(&self) -> NOTIFYICONDATAW {
        let handle = self.sender.window().or_else(|| self.window.try_borrow().ok().map(|window| window.handle)).unwrap_or_default();
        NOTIFYICONDATAW { cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd: handle, uID: 1, ..Default::default() }
    }

    fn add_tray_icon(&self) {
        unsafe {
            let scale = GetDpiForWindow(self.tray_icon().hWnd);
            let size = GetSystemMetricsForDpi(SM_CXSMICON, scale);
            let instance = GetModuleHandleW(None).ok().map(Into::into);
            let icon = LoadImageW(instance, APP_ICON, IMAGE_ICON, size, size, LR_DEFAULTCOLOR).map(|image| HICON(image.0)).unwrap_or_default();
            let mut data = NOTIFYICONDATAW { uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP | NIF_SHOWTIP, uCallbackMessage: TRAY_EVENT, hIcon: icon, ..self.tray_icon() };
            for (place, unit) in data.szTip.iter_mut().zip(self.options.title.encode_utf16()) {
                *place = unit;
            }
            let _ = Shell_NotifyIconW(NIM_ADD, &data);
        }
    }

    fn act(&self, action: impl FnOnce(&mut S, &mut Context)) {
        self.change(|window| window.ui.act(&mut window.state, action));
    }

    fn take_tasks(&self) {
        if self.window.try_borrow_mut().is_err() {
            return;
        }
        let tasks = std::mem::take(&mut *self.sender.0.tasks.lock().unwrap_or_else(PoisonError::into_inner));
        let requests = std::mem::take(&mut *self.sender.0.requests.lock().unwrap_or_else(PoisonError::into_inner));
        if !tasks.is_empty() {
            self.act(|state, context| tasks.into_iter().for_each(|task| task(state, context)));
        }
        for request in requests {
            self.change(|window| window.ui.access_action(&mut window.state, request));
        }
    }

    fn focus_changed(&self, focused: bool) {
        let events = self.adapter.try_borrow_mut().ok().and_then(|mut adapter| adapter.update_window_focus_state(focused));
        if let Some(events) = events {
            events.raise();
        }
    }

    unsafe fn message(&self, handle: HWND, message: u32, first: WPARAM, second: LPARAM) -> Option<LRESULT> {
        const DONE: Option<LRESULT> = Some(LRESULT(0));
        match message {
            WM_PAINT => self.window.try_borrow_mut().ok().map(|mut window| {
                window.paint();
                LRESULT(0)
            }),
            WM_ERASEBKGND => Some(LRESULT(1)),
            WM_SIZE if first.0 as u32 != SIZE_MINIMIZED => {
                self.change(Window::resized);
                DONE
            }
            WM_SHOWWINDOW => {
                self.with(|window| {
                    if first.0 != 0 {
                        window.ui.wake(&window.state);
                    } else {
                        window.ui.sleep();
                        window.target = None;
                    }
                });
                None
            }
            WM_DPICHANGED => {
                let place = unsafe { *(second.0 as *const RECT) };
                self.with(|window| {
                    window.scale = (first.0 & 0xffff) as f32 / 96.0;
                    window.target = None;
                });
                let _ = unsafe { SetWindowPos(handle, None, place.left, place.top, place.right - place.left, place.bottom - place.top, SWP_NOZORDER | SWP_NOACTIVATE) };
                self.change(Window::resized);
                DONE
            }
            WM_GETMINMAXINFO => {
                let limits = unsafe { &mut *(second.0 as *mut MINMAXINFO) };
                limits.ptMinTrackSize = POINT { x: self.smallest.width as i32, y: self.smallest.height as i32 };
                DONE
            }
            WM_SETTINGCHANGE => {
                self.change(|_| ());
                None
            }
            WM_TIMER => {
                self.with(|window| {
                    if window.ui.tick() {
                        window.redraw();
                    }
                });
                DONE
            }
            WM_MOUSEMOVE => {
                self.with(|window| window.moved(Some(window.point(second))));
                DONE
            }
            WM_MOUSELEAVE => {
                self.with(|window| {
                    window.tracked = false;
                    window.moved(None);
                });
                DONE
            }
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                self.change(|window| window.press(MouseButton::Left, second, message == WM_LBUTTONDBLCLK));
                DONE
            }
            WM_RBUTTONDOWN => {
                self.change(|window| window.press(MouseButton::Right, second, false));
                DONE
            }
            WM_LBUTTONUP => {
                self.change(|window| {
                    let point = window.point(second);
                    window.ui.release(&mut window.state, point);
                });
                let _ = unsafe { ReleaseCapture() };
                DONE
            }
            WM_CAPTURECHANGED => {
                self.with(|window| window.ui.lose_grip());
                DONE
            }
            WM_MOUSEWHEEL | WM_MOUSEHWHEEL => {
                self.change(|window| window.turned(first, second, message == WM_MOUSEHWHEEL));
                DONE
            }
            WM_SETCURSOR if second.0 as u32 & 0xffff == HTCLIENT => {
                let cursor = match self.window.try_borrow().ok()?.ui.cursor() {
                    Cursor::Arrow => IDC_ARROW,
                    Cursor::Hand => IDC_HAND,
                    Cursor::Text => IDC_IBEAM,
                    Cursor::ResizeHorizontal => IDC_SIZEWE,
                    Cursor::ResizeVertical => IDC_SIZENS,
                };
                unsafe { SetCursor(LoadCursorW(None, cursor).ok()) };
                Some(LRESULT(1))
            }
            WM_KEYDOWN => {
                self.change(|window| window.pressed(first.0 as u16));
                DONE
            }
            WM_SYSKEYDOWN if first.0 as u16 == VK_F10.0 => {
                self.change(|window| window.pressed(first.0 as u16));
                DONE
            }
            WM_CHAR => {
                self.change(|window| window.typed(first.0 as u16));
                DONE
            }
            WM_IME_STARTCOMPOSITION => {
                self.with(|window| window.place_composition());
                None
            }
            WM_SETFOCUS | WM_KILLFOCUS => {
                self.focus_changed(message == WM_SETFOCUS);
                DONE
            }
            WM_GETOBJECT => {
                let tree = self.window.try_borrow().ok().map(|window| window.ui.access_tree(window.title, window.scale));
                let result = self.adapter.try_borrow_mut().ok()?.handle_wm_getobject(accesskit_windows::WPARAM(first.0), accesskit_windows::LPARAM(second.0), &mut FirstTree(tree));
                result.map(|result| LRESULT(Into::<accesskit_windows::LRESULT>::into(result).0))
            }
            WM_DROPFILES => {
                let files = unsafe { dropped_files(HDROP(first.0 as *mut c_void)) };
                self.act(|state, context| state.dropped(context, files));
                DONE
            }
            WM_COPYDATA => {
                let data = unsafe { &*(second.0 as *const COPYDATASTRUCT) };
                if data.dwData != 1 || data.lpData.is_null() {
                    return DONE;
                }
                let text = String::from_utf8_lossy(unsafe { std::slice::from_raw_parts(data.lpData.cast::<u8>(), data.cbData as usize) }).into_owned();
                self.act(|state, context| state.received(context, text));
                Some(LRESULT(1))
            }
            WM_CLOSE => {
                self.act(|state, context| state.close(context));
                DONE
            }
            WM_QUERYENDSESSION => Some(LRESULT(1)),
            WM_ENDSESSION => {
                if first.0 != 0 {
                    self.with(|window| window.state.session_ends());
                }
                DONE
            }
            WM_DESTROY => {
                unsafe {
                    let _ = Shell_NotifyIconW(NIM_DELETE, &self.tray_icon());
                    PostQuitMessage(0);
                }
                DONE
            }
            TASKS_WAITING => {
                self.take_tasks();
                DONE
            }
            TRAY_EVENT => {
                self.tray_event(handle, second.0 as u32 & 0xffff);
                DONE
            }
            created if created == self.taskbar_created => {
                self.add_tray_icon();
                DONE
            }
            _ => None,
        }
    }
}

unsafe extern "system" fn procedure<S: Delegate>(handle: HWND, message: u32, first: WPARAM, second: LPARAM) -> LRESULT {
    unsafe {
        let shell = GetWindowLongPtrW(handle, GWLP_USERDATA) as *const Shell<S>;
        let answer = shell.as_ref().and_then(|shell| shell.message(handle, message, first, second));
        answer.unwrap_or_else(|| DefWindowProcW(handle, message, first, second))
    }
}
