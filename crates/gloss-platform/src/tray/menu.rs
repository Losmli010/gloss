//! 托盘族菜单：托盘图标常驻通知区域，右键弹托盘菜单——移植方案的行为差
//! 异项（托盘替代坞菜单），系统（Windows）与系统（Linux）共用同一实现，
//! 替代系统（macOS）的应用菜单；词条表三平台共用。
//!
//! 线程亲和随平台分述：系统（Windows）的托盘库要求装配线程跑消息泵，装
//! 配点在主线程（窗口库（winit）事件循环启动后），托盘窗口消息随主线程
//! 消息循环分发；系统（Linux）走键值网络标准（ksni）纯总线实现，托盘库
//! 自管托盘工作线程，装配线程无线程亲和要求，词条动作回调仍只在用户触发
//! 时上调。菜单词条两个——设置与退出，经回调上交壳侧，由壳送入用户事件
//! 通道；左键行为按移植方案后置，只关掉菜单随左键弹出。图标复用坞图标资
//! 产（品牌同源），解码为原始位图交给托盘。双语词条表住平台中立共享层
//! （common），本模块按装配所需词条取用。托盘宿主缺席时装配返回假（宿主
//! 在场判定见托盘族根模块），应用照常运行。

use std::cell::RefCell;
use std::sync::{Arc, Mutex};

use gloss_core::log::{thread, warn};
use gloss_core::model::Locale;
use gloss_core::ports::MenuController;
use tray_icon::menu::{Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

use crate::common::menu_labels::{MenuLabels, labels};

const SETTINGS_ITEM_ID: &str = "gloss-settings";

const QUIT_ITEM_ID: &str = "gloss-quit";

pub fn install(
    locale: Locale,
    on_open_settings: Box<dyn Fn() + Send>,
    on_quit: Box<dyn Fn() + Send>,
) -> bool {
    if !crate::tray::host_present() {
        warn!(thread = thread::UI, "tray host absent, tray not installed");
        return false;
    }
    let labels = labels(locale);
    let (menu, item_ids) = match context_menu(labels) {
        Ok(installed) => installed,
        Err(err) => {
            warn!(thread = thread::UI, error = %err, "tray menu build failed, tray not installed");
            return false;
        }
    };
    let (icon_width, icon_height, icon_rgba) = match tray_icon_bitmap() {
        Ok(bitmap) => bitmap,
        Err(err) => {
            warn!(thread = thread::UI, error = %err, "tray icon asset did not decode, tray not installed");
            return false;
        }
    };
    let Ok(icon) = Icon::from_rgba(icon_rgba, icon_width, icon_height) else {
        warn!(
            thread = thread::UI,
            "tray icon bitmap rejected, tray not installed"
        );
        return false;
    };
    let Ok(tray) = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false)
        .with_tooltip("Gloss")
        .with_icon(icon)
        .build()
    else {
        warn!(
            thread = thread::UI,
            "tray icon build failed, tray not installed"
        );
        return false;
    };
    TRAY.with(|slot| *slot.borrow_mut() = Some(tray));
    forward_menu_events(item_ids, on_open_settings, on_quit);
    true
}

pub struct SystemMenuController;

impl MenuController for SystemMenuController {
    fn install(
        &self,
        locale: Locale,
        on_open_settings: Box<dyn Fn() + Send>,
        on_quit: Box<dyn Fn() + Send>,
    ) -> bool {
        install(locale, on_open_settings, on_quit)
    }
}

thread_local! {
    static TRAY: RefCell<Option<TrayIcon>> = const { RefCell::new(None) };
}

type ItemIds = (MenuId, MenuId);

fn context_menu(labels: &'static MenuLabels) -> Result<(Menu, ItemIds), String> {
    let settings = MenuItem::with_id(SETTINGS_ITEM_ID, labels.settings, true, None);
    let quit = MenuItem::with_id(QUIT_ITEM_ID, labels.quit, true, None);
    let ids = (settings.id().clone(), quit.id().clone());
    let menu = Menu::with_items(&[&settings, &PredefinedMenuItem::separator(), &quit])
        .map_err(|err| err.to_string())?;
    Ok((menu, ids))
}

struct MenuActions {
    open_settings: Mutex<Box<dyn Fn() + Send>>,
    quit: Mutex<Box<dyn Fn() + Send>>,
}

impl MenuActions {
    fn dispatch(&self, id: &str) {
        let lock = if id == SETTINGS_ITEM_ID {
            self.open_settings.lock()
        } else if id == QUIT_ITEM_ID {
            self.quit.lock()
        } else {
            return;
        };
        match lock {
            Ok(action) => action(),
            Err(_) => warn!(
                thread = thread::UI,
                id, "menu callback mutex poisoned, menu click dropped"
            ),
        }
    }
}

fn forward_menu_events(
    item_ids: ItemIds,
    on_open_settings: Box<dyn Fn() + Send>,
    on_quit: Box<dyn Fn() + Send>,
) {
    let (settings_id, quit_id) = item_ids;
    let actions = Arc::new(MenuActions {
        open_settings: Mutex::new(on_open_settings),
        quit: Mutex::new(on_quit),
    });
    MenuEvent::set_event_handler(Some(Arc::new(move |event: MenuEvent| {
        if event.id == settings_id || event.id == quit_id {
            actions.dispatch(event.id.as_ref());
        }
    })));
}

type Bitmap = (u32, u32, Vec<u8>);

fn tray_icon_bitmap() -> Result<Bitmap, String> {
    let decoded = image::load_from_memory(TRAY_ICON_PNG).map_err(|err| err.to_string())?;
    let rgba = decoded.to_rgba8();
    let (width, height) = rgba.dimensions();
    Ok((width, height, rgba.into_raw()))
}

static TRAY_ICON_PNG: &[u8] = include_bytes!("../../../../assets/icons/gloss-dock-icon.png");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tray_icon_asset_decodes_into_the_brand_bitmap() {
        let (width, height, rgba) = tray_icon_bitmap().expect("the embedded brand png must decode");
        assert_eq!(
            (width, height),
            (256, 256),
            "the brand asset is the 256px dock icon"
        );
        assert_eq!(
            rgba.len(),
            width as usize * height as usize * 4,
            "the tray bitmap must be full RGBA coverage"
        );
    }
}
