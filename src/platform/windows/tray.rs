//! The icon next to the clock. Its events arrive with the messages the engine already handles.
use crate::platform::Order;
use tray_icon::{
    Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent,
    menu::{Menu, MenuEvent, MenuItem},
};

/// It lasts as long as what this returns.
pub fn show() -> Option<TrayIcon> {
    build().inspect_err(|e| eprintln!("vitral: no icon next to the clock: {e}")).ok()
}

fn build() -> super::Res<TrayIcon> {
    let menu = Menu::with_items(&[
        &MenuItem::with_id("open", tr!("Open Vitral"), true, None),
        &MenuItem::with_id("quit", tr!("Turn off the wallpaper"), true, None),
    ])?;
    let svg = include_bytes!("../../../panel/vitral.svg");
    let image = crate::asset::render_svg(svg, &Default::default())?;
    let [w, h] = image.canvas.map(|v| v as u32);
    let icon = Icon::from_rgba(image.data, w, h)?;
    Ok(TrayIconBuilder::new().with_tooltip("Vitral").with_icon(icon).with_menu(Box::new(menu)).with_menu_on_left_click(false).build()?)
}

/// What the person asked for since the last time.
pub fn orders() -> impl Iterator<Item = Order> {
    let left = |e| matches!(e, TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. });
    let clicks = TrayIconEvent::receiver().try_iter().filter_map(move |e| left(e).then_some(Order::Open));
    clicks.chain(MenuEvent::receiver().try_iter().map(|e| if e.id == "quit" { Order::Quit } else { Order::Open }))
}
