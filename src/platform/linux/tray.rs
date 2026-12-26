//! The icon next to the clock. Desktops without a place for it, like GNOME without AppIndicator, just do not show it.
use crate::platform::Order;
use ksni::{MenuItem, Tray, blocking::{Handle, TrayMethods}, menu::StandardItem};
use smithay_client_toolkit::reexports::calloop::channel::Sender;

pub struct Icon(Sender<Order>);

impl Tray for Icon {
    fn id(&self) -> String {
        "vitral".into()
    }

    fn title(&self) -> String {
        "Vitral".into()
    }

    /// The same one of the menu, installed with the program.
    fn icon_name(&self) -> String {
        "vitral".into()
    }

    fn activate(&mut self, _: i32, _: i32) {
        let _ = self.0.send(Order::Open);
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        let item = |label: &str, order: Order| {
            let activate = Box::new(move |me: &mut Self| me.0.send(order).unwrap_or_default());
            StandardItem { label: label.into(), activate, ..Default::default() }.into()
        };
        vec![item(tr!("Open Vitral"), Order::Open), item(tr!("Turn off the wallpaper"), Order::Quit)]
    }
}

pub fn show(orders: Sender<Order>) -> Option<Handle<Icon>> {
    // At login the wallpaper can start before the panel of the desktop: the icon waits for it.
    let icon = Icon(orders).assume_sni_available(true).spawn();
    icon.inspect_err(|e| eprintln!("vitral: no icon next to the clock: {e}")).ok()
}
