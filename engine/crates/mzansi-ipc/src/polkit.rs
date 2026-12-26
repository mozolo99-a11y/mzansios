//! polkit authorization with D-Bus caller verification.
//!
//! Services never trust a caller-supplied identity. The unique bus name of the
//! caller is taken from the D-Bus message header, resolved to a Unix UID via
//! `org.freedesktop.DBus.GetConnectionUnixUser`, and (for non-root callers)
//! checked against polkit for the specific action id. Any failure to reach
//! polkit denies the request (fail closed).

use std::collections::HashMap;
use std::sync::Arc;

use zbus::blocking::{Connection, Proxy};
use zbus::message::Header;
use zbus::zvariant::{OwnedValue, Value};

/// polkit authority bus name.
pub const AUTHORITY_DEST: &str = "org.freedesktop.PolicyKit1";
/// polkit authority object path.
pub const AUTHORITY_PATH: &str = "/org/freedesktop/PolicyKit1/Authority";
/// polkit authority interface.
pub const AUTHORITY_INTERFACE: &str = "org.freedesktop.PolicyKit1.Authority";

/// Resolve the Unix UID of a D-Bus unique bus name as seen by the bus.
pub fn caller_uid(conn: &Connection, sender: &str) -> Result<u32, String> {
    let proxy = Proxy::new(
        conn,
        "org.freedesktop.DBus",
        "/org/freedesktop/DBus",
        "org.freedesktop.DBus",
    )
    .map_err(|error| format!("cannot create D-Bus daemon proxy: {error}"))?;
    let reply = proxy
        .call_method("GetConnectionUnixUser", &(sender,))
        .map_err(|error| format!("GetConnectionUnixUser failed: {error}"))?;
    reply
        .body()
        .deserialize::<u32>()
        .map_err(|error| format!("GetConnectionUnixUser returned an unexpected body: {error}"))
}

/// Build the polkit `system-bus-name` subject for a unique bus name.
///
/// polkit's subject is a `(kind, details)` struct: the kind must be
/// `system-bus-name` and the details map must contain `name` with the unique
/// bus name of the process being authorized (taken from the D-Bus header).
pub fn system_bus_name_subject(
    sender: &str,
) -> Result<(String, HashMap<String, OwnedValue>), String> {
    let name = OwnedValue::try_from(Value::from(sender.to_owned()))
        .map_err(|error| format!("cannot encode caller name: {error}"))?;
    let mut details = HashMap::new();
    details.insert("name".to_string(), name);
    Ok(("system-bus-name".to_string(), details))
}

/// Check whether `sender` may perform `action_id`.
///
/// * `sender` must be the unique bus name from the incoming message header
///   (never a well-known name supplied by the caller).
/// * Root (UID 0) is authorized without consulting polkit.
/// * Non-root callers are checked with `CheckAuthorization`; when
///   `allow_interaction` is false the call never triggers an authentication
///   dialog and therefore fails closed for actions that need one.
pub fn authorize_action(
    conn: &Connection,
    sender: &str,
    action_id: &str,
    allow_interaction: bool,
) -> Result<bool, String> {
    let uid = caller_uid(conn, sender)?;
    if uid == 0 {
        return Ok(true);
    }
    let authority = Proxy::new(conn, AUTHORITY_DEST, AUTHORITY_PATH, AUTHORITY_INTERFACE)
        .map_err(|error| format!("cannot create polkit authority proxy: {error}"))?;
    let subject = system_bus_name_subject(sender)?;
    let details: HashMap<String, String> = HashMap::new();
    let flags: u32 = u32::from(allow_interaction);
    let cancellation_id = "";
    let reply = authority
        .call_method(
            "CheckAuthorization",
            &(subject, action_id, details, flags, cancellation_id),
        )
        .map_err(|error| format!("polkit CheckAuthorization failed: {error}"))?;
    let (authorized, _challenge, _details): (bool, bool, HashMap<String, String>) = reply
        .body()
        .deserialize()
        .map_err(|error| format!("polkit returned an unexpected body: {error}"))?;
    Ok(authorized)
}

/// Authorizer callback used by services: `(sender_unique_name, action_id)`.
///
/// Services call this only from mutating D-Bus methods with the sender taken
/// from the message header. The default implementation consults polkit on the
/// system bus without user interaction (fail closed); tests inject their own.
pub type Authorizer = Arc<dyn Fn(&str, &str) -> Result<bool, String> + Send + Sync>;

/// Default authorizer: system-bus polkit check, non-interactive (fail closed).
pub fn system_polkit_authorizer() -> Authorizer {
    Arc::new(|sender: &str, action_id: &str| {
        let connection =
            Connection::system().map_err(|error| format!("system bus unavailable: {error}"))?;
        authorize_action(&connection, sender, action_id, false)
    })
}

/// Convenience wrapper for zbus interface methods: authorize the sender taken
/// from the message header. Returns a D-Bus friendly error string on denial or
/// when polkit cannot be reached.
pub fn authorize_header(
    conn: &Connection,
    header: &Header<'_>,
    action_id: &str,
    allow_interaction: bool,
) -> Result<(), zbus::fdo::Error> {
    let sender = header
        .sender()
        .ok_or_else(|| zbus::fdo::Error::Failed("request has no sender".to_string()))?
        .to_string();
    match authorize_action(conn, &sender, action_id, allow_interaction) {
        Ok(true) => Ok(()),
        Ok(false) => Err(zbus::fdo::Error::AccessDenied(format!(
            "polkit denied action {action_id}"
        ))),
        Err(error) => Err(zbus::fdo::Error::AccessDenied(format!(
            "authorization unavailable for {action_id}: {error}"
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_match_the_polkit_contract() {
        assert_eq!(AUTHORITY_DEST, "org.freedesktop.PolicyKit1");
        assert_eq!(AUTHORITY_PATH, "/org/freedesktop/PolicyKit1/Authority");
        assert_eq!(AUTHORITY_INTERFACE, "org.freedesktop.PolicyKit1.Authority");
    }

    #[test]
    fn subject_uses_the_system_bus_name_kind_and_caller_name() {
        let (kind, details) = system_bus_name_subject(":1.42").expect("subject");
        assert_eq!(kind, "system-bus-name");
        let name = details.get("name").expect("name detail");
        let decoded = String::try_from(name.try_clone().expect("clone")).expect("string");
        assert_eq!(decoded, ":1.42");
        let (kind, _) = system_bus_name_subject(":1.43").expect("subject");
        assert_eq!(kind, "system-bus-name");
    }
}
