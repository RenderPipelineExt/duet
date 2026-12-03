use zbus::{
    blocking::{Connection, fdo::ObjectManagerProxy},
    zvariant::OwnedObjectPath,
};

use crate::{
    controller::Controller,
    device::Transport,
    error::{Error, Result},
};

pub fn power_off(controller: &Controller) -> Result<()> {
    if controller.transport() != Transport::Bluetooth {
        return Err(Error::NotBluetooth);
    }
    let mac = controller.mac().ok_or(Error::UnknownAddress)?;

    disconnect_bluetooth(mac)
}

pub fn disconnect_bluetooth(mac: &str) -> Result<()> {
    let connection = Connection::system()?;
    let path = find_bluez_device(&connection, mac)?;

    connection.call_method(
        Some("org.bluez"),
        path.as_str(),
        Some("org.bluez.Device1"),
        "Disconnect",
        &(),
    )?;

    Ok(())
}

fn find_bluez_device(connection: &Connection, mac: &str) -> Result<OwnedObjectPath> {
    let manager = ObjectManagerProxy::builder(connection)
        .destination("org.bluez")?
        .path("/")?
        .build()?;

    manager
        .get_managed_objects()?
        .into_iter()
        .find_map(|(path, interfaces)| {
            let address = interfaces.get("org.bluez.Device1")?.get("Address")?;
            let address: &str = address.downcast_ref().ok()?;
            address.eq_ignore_ascii_case(mac).then_some(path)
        })
        .ok_or_else(|| Error::BluezDeviceMissing(mac.to_owned()))
}
