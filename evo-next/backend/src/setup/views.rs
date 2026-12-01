use serde::Serialize;

use super::checks::Check;

#[derive(Serialize)]
pub struct StatusView {
    pub required: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChecksView {
    pub checks: Vec<Check>,
    pub can_continue: bool,
}

#[derive(Serialize)]
pub struct CompleteView {
    pub id: i32,
    pub name: String,
    pub roles: Vec<&'static str>,
    pub permissions: Vec<&'static str>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SecurityView {
    pub default_admin_active: bool,
    pub sixserver_admin_password_default: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DisabledView {
    pub default_admin_active: bool,
}
